//! `berc circuit part`: the inside of a chip as text (TOOL-32).

use better_erc::parts::db::{ProjectParts, builtin_circuits, entries_of};
use circuit_model::{Library, text};
use std::io::Write;

/// Exit codes of `berc circuit part`, under its --help
pub(super) const AFTER_HELP: &str = "Exit codes: 0 done, 2 no such part, or a part without a circuit.\n\n\
Examples:\n  berc circuit part AOZ1375DI\n  berc circuit part TXS0102DCUR\n  berc circuit part --list";

#[derive(clap::Args)]
pub(in crate::cli) struct PartArgs {
    /// The part number or the name of the entry
    #[arg(required_unless_present = "list")]
    name: Option<String>,
    /// List the parts with a circuit
    #[arg(long, conflicts_with = "name")]
    list: bool,
}

pub(super) fn show(args: &PartArgs) -> Result<bool, String> {
    let shown = match &args.name {
        Some(name) => text_of(name)?,
        None => builtin_circuits().join("\n") + "\n",
    };
    // A closed pipe is not an error worth a message
    let _ = std::io::stdout().lock().write_all(shown.as_bytes());
    Ok(true)
}

fn text_of(name: &str) -> Result<String, String> {
    let found = entries_of(&ProjectParts::new(), &[name]).pop().flatten();
    let entry = found.ok_or_else(|| {
        format!("no part file has an entry for {name}: `berc circuit part --list` names the parts with a circuit")
    })?;
    let circuit = entry.data.circuit.ok_or_else(|| {
        format!(
            "{} has no circuit: [part.circuit] in {} would hold it",
            entry.entry, entry.file
        )
    })?;
    let nested = circuit.nested().values().cloned();
    let library = Library {
        circuits: std::iter::once(circuit.drawn().clone())
            .chain(nested)
            .collect(),
    };
    Ok(text::write(&library))
}
