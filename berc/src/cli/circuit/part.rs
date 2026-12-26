//! `berc circuit part`: the inside of a chip as text (TOOL-32).

use crate::cli::remark;
use better_erc::checks::Config;
use better_erc::model::part_circuit::PartCircuit;
use better_erc::parts::db::{CircuitEntry, ProjectParts, circuits_of, entries_of};
use circuit_model::{Library, text};
use clap_complete::engine::{ArgValueCandidates, CompletionCandidate};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Exit codes of `berc circuit part`, under its --help
pub(super) const AFTER_HELP: &str = "Exit codes: 0 done, 2 no such part, or a part without a circuit.\n\n\
Examples:\n  berc circuit part AOZ1375DI\n  berc circuit part TXS0102DCUR\n  berc circuit part --list\n  \
berc circuit part --project hw/board --list";

#[derive(clap::Args)]
pub(in crate::cli) struct PartArgs {
    /// The part number or the name of the entry
    #[arg(required_unless_present = "list", add = ArgValueCandidates::new(names))]
    name: Option<String>,
    /// List the parts with a circuit
    #[arg(long, conflicts_with = "name")]
    list: bool,
    /// Read the part files of this design too: its directory, or a file in it. An entry there replaces the built-in one
    /// of its name.
    #[arg(long, value_name = "PATH", value_hint = clap::ValueHint::AnyPath)]
    project: Option<PathBuf>,
}

pub(super) fn show(args: &PartArgs) -> Result<bool, String> {
    let project = match &args.project {
        Some(path) => part_files(path)?,
        None => ProjectParts::new(),
    };
    let (circuits, mistakes) = circuits_of(&project);
    // An entry with a mistake is left out, so a part of it would be missing without a word
    mistakes
        .iter()
        .for_each(|m| remark("not read", &m.to_string()));
    let shown = match &args.name {
        Some(name) => text_of(&project, &circuits, name)?,
        None => {
            let names = circuits.iter().map(|c| format!("{}\n", c.name));
            names.collect()
        }
    };
    // A closed pipe is not an error worth a message
    let _ = std::io::stdout().lock().write_all(shown.as_bytes());
    Ok(true)
}

/// The part files of the design at `path`
fn part_files(path: &Path) -> Result<ProjectParts, String> {
    let kind = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let dir = match path.parent() {
        _ if kind.is_dir() => path,
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let mut config = Config::default();
    config.read_part_files(dir)?;
    Ok(config.part_files)
}

/// The circuit of a part number, or of the entry of that name, as text
fn text_of(
    project: &ProjectParts,
    circuits: &[CircuitEntry],
    name: &str,
) -> Result<String, String> {
    let Some(entry) = entries_of(project, &[name]).pop().flatten() else {
        let named = circuits.iter().find(|c| c.name == name);
        let named = named.ok_or_else(|| {
            format!("no single entry of a part file fits {name}: `berc circuit part --list` names the parts with a circuit")
        })?;
        return Ok(written(&named.circuit));
    };
    let circuit = entry.data.circuit.ok_or_else(|| {
        format!(
            "{} has no circuit: [part.circuit] in {} would hold it",
            entry.entry, entry.file
        )
    })?;
    Ok(written(&circuit))
}

fn written(circuit: &PartCircuit) -> String {
    let nested = circuit.nested().values().cloned();
    let library = Library {
        circuits: std::iter::once(circuit.drawn().clone())
            .chain(nested)
            .collect(),
    };
    text::write(&library)
}

/// The parts with a circuit for the shell, each with its part file; those of the design too that `--project` names
fn names() -> Vec<CompletionCandidate> {
    let args: Vec<String> = std::env::args().collect();
    let project = named_project(&args).and_then(|path| part_files(Path::new(path)).ok());
    let (circuits, _) = circuits_of(&project.unwrap_or_default());
    circuits
        .into_iter()
        .map(|c| CompletionCandidate::new(c.name).help(Some(c.file.into())))
        .collect()
}

/// The value of `--project` on a command line
fn named_project(args: &[String]) -> Option<&str> {
    let joined = args.iter().find_map(|a| a.strip_prefix("--project="));
    let mut after = args.iter().skip_while(|a| *a != "--project").skip(1);
    joined.or_else(|| after.next().map(String::as_str))
}
