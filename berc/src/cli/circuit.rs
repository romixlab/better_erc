//! `berc circuit`: schematics of any source as one representation, shown as text and written to a file.

mod part;

use super::{error, remark};
use better_erc::model::{Files, ReadError};
use circuit_model::{Library, text};
use clap::{Subcommand, ValueHint};
use exact_units::Bytes;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Exit codes of `berc circuit`, under the --help of its commands
const AFTER_HELP: &str = "The source is known by its contents: a circuit file, a KiCad schematic, a SPICE netlist \
(.lib, .cir, .sp, .mod) or the text form (.toml). What a source holds and the circuit does not is named on stderr, with \
file and line.\n\nExit codes: 0 done, 1 done, but the circuit file is damaged and something is missing, 2 usage, read \
or write error.\n\nExamples:\n  berc circuit show models/loadswitch.lib\n  \
berc circuit convert loadswitch.kicad_sch loadswitch.circuit\n  berc circuit show loadswitch.circuit --edit 0\n  berc circuit show loadswitch.kicad_sch --no-drawing";

/// The largest file read
const FILE_MAX: Bytes<u32> = Bytes::new(1 << 30);

#[derive(Subcommand)]
pub(super) enum CircuitCommand {
    /// Print a circuit in the text form
    #[command(after_help = AFTER_HELP)]
    Show {
        #[command(flatten)]
        source: SourceArgs,
        /// A circuit file as it was after this edit; 0 is the file as it was made
        #[arg(long, value_name = "N")]
        edit: Option<i64>,
        /// Leave out how it is drawn: symbols, places, wires, labels, texts and sheets
        #[arg(long)]
        no_drawing: bool,
    },
    /// Print the circuit inside a part, as its built-in part file holds it
    #[command(after_help = part::AFTER_HELP)]
    Part(part::PartArgs),
    /// Write a circuit as a circuit file (.circuit) or in the text form (.toml)
    ///
    /// A circuit file that is there gets the changes as one more edit, and what it was stays readable. Any other file
    /// that is there is only replaced with --force.
    #[command(after_help = AFTER_HELP)]
    Convert {
        #[command(flatten)]
        source: SourceArgs,
        /// The file to write: .circuit or .toml
        #[arg(value_hint = ValueHint::FilePath)]
        to: PathBuf,
        /// Replace a file that is there; a circuit file loses its earlier edits
        #[arg(long)]
        force: bool,
    },
}

#[derive(clap::Args)]
pub(super) struct SourceArgs {
    /// The circuit file, KiCad schematic, SPICE netlist or text form
    #[arg(value_hint = ValueHint::FilePath)]
    file: PathBuf,
    /// Read included files and sheets anywhere in this folder, not only beside FILE and below
    #[arg(long, value_name = "DIR", value_hint = ValueHint::DirPath)]
    folder: Option<PathBuf>,
}

/// A library with what its source could not say
struct Read {
    library: Library,
    notes: Vec<String>,
    /// What a damaged file has lost
    losses: Vec<String>,
}

pub(super) fn circuit(command: &CircuitCommand) -> ExitCode {
    let done = match command {
        CircuitCommand::Show {
            source,
            edit,
            no_drawing,
        } => show(source, *edit, !no_drawing),
        CircuitCommand::Part(args) => part::show(args),
        CircuitCommand::Convert { source, to, force } => convert(source, to, *force),
    };
    match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            error(&e);
            ExitCode::from(2)
        }
    }
}

/// A circuit file as text, for git; `None` when the bytes are none
pub(super) fn textconv(bytes: &[u8]) -> Option<String> {
    circuit_tape::is_tape(bytes).then(|| match circuit_tape::open(bytes) {
        Ok(o) => {
            let losses: String = o.losses.iter().map(|l| format!("# berc: {l}\n")).collect();
            losses + &text::write(&o.library)
        }
        Err(e) => format!("# berc: the circuit file does not read: {e}\n"),
    })
}

fn show(source: &SourceArgs, edit: Option<i64>, drawing: bool) -> Result<bool, String> {
    let mut read = read(source, edit)?;
    tell(&read);
    if !drawing {
        read.library.undraw();
    }
    // A closed pipe is not an error worth a message
    let _ = std::io::stdout()
        .lock()
        .write_all(text::write(&read.library).as_bytes());
    Ok(read.losses.is_empty())
}

fn convert(source: &SourceArgs, to: &Path, force: bool) -> Result<bool, String> {
    let is_tape = match to.extension().and_then(|e| e.to_str()) {
        Some("circuit") => true,
        Some("toml") => false,
        _ => {
            return Err(format!(
                "{}: write a .circuit or a .toml file",
                to.display()
            ));
        }
    };
    let read = read(source, None)?;
    let there = to
        .try_exists()
        .map_err(|e| format!("can't read {}: {e}", to.display()))?;
    let fail = |e: circuit_tape::Error| format!("{}: {e}", to.display());
    let bytes = match (is_tape, there && !force) {
        (true, false) => circuit_tape::create(&read.library).map_err(fail)?,
        (true, true) => circuit_tape::update(&bytes_of(to)?, &read.library).map_err(fail)?,
        (false, false) => text::write(&read.library).into_bytes(),
        (false, true) => return Err(format!("{} is there: --force replaces it", to.display())),
    };
    tell(&read);
    write(to, &bytes).map_err(|e| format!("can't write {}: {e}", to.display()))?;
    Ok(read.losses.is_empty())
}

/// Writes beside the file and renames, so that a crash leaves the old file or the new one
fn write(to: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut name = to.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}.tmp", std::process::id()));
    let beside = to.with_file_name(name);
    let written = std::fs::File::create_new(&beside).and_then(|mut f| {
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&beside, to)
    });
    if written.is_err() {
        let _ = std::fs::remove_file(&beside);
    }
    written
}

fn tell(read: &Read) {
    read.losses.iter().for_each(|l| remark("lost", l));
    read.notes.iter().for_each(|n| remark("note", n));
}

fn bytes_of(path: &Path) -> Result<Vec<u8>, String> {
    let folder = Folder::new(path, None)?;
    folder
        .read_at_most(&folder.main, FILE_MAX.get() as usize)
        .map_err(|e| format!("can't read {}: {e}", path.display()))
}

fn read(source: &SourceArgs, edit: Option<i64>) -> Result<Read, String> {
    let shown = source.file.display().to_string();
    let folder = Folder::new(&source.file, source.folder.as_deref())?;
    let main = folder.main.as_str();
    let bytes = folder
        .read_at_most(main, FILE_MAX.get() as usize)
        .map_err(|e| format!("can't read {shown}: {e}"))?;
    let is_kicad =
        bytes.trim_ascii_start().starts_with(b"(kicad_sch") || main.ends_with(".kicad_pro");
    let read = if circuit_tape::is_tape(&bytes) {
        return read_tape(&bytes, edit).map_err(|e| format!("{shown}: {e}"));
    } else if edit.is_some() {
        Err("--edit is for a circuit file".to_owned())
    } else if is_kicad {
        read_kicad(&folder)
    } else if main.ends_with(".toml") {
        read_text(bytes, &shown)
    } else {
        // Its errors name the file and the line
        return read_spice(&folder);
    };
    read.map_err(|e| format!("{shown}: {e}"))
}

fn read_tape(bytes: &[u8], edit: Option<i64>) -> Result<Read, circuit_tape::Error> {
    let o = match edit {
        Some(n) => circuit_tape::open_at(bytes, n),
        None => circuit_tape::open(bytes),
    }?;
    Ok(Read {
        library: o.library,
        notes: o.notes,
        losses: o.losses,
    })
}

fn read_kicad(folder: &Folder) -> Result<Read, String> {
    let i = circuit_kicad::import(folder, &folder.main).map_err(|e| e.to_string())?;
    Ok(Read {
        library: i.library,
        notes: i.notes.iter().map(ToString::to_string).collect(),
        losses: Vec::new(),
    })
}

fn read_text(bytes: Vec<u8>, shown: &str) -> Result<Read, String> {
    let text = String::from_utf8(bytes).map_err(|e| e.to_string())?;
    let r = text::read(&text).map_err(|e| e.to_string())?;
    Ok(Read {
        library: r.library,
        notes: r.notes.iter().map(|n| format!("{shown}: {n}")).collect(),
        losses: Vec::new(),
    })
}

fn read_spice(folder: &Folder) -> Result<Read, String> {
    let files = |path: &str, size_max: Bytes<u32>| {
        folder
            .read_at_most(path, size_max.get() as usize)
            .map_err(|e| e.to_string())
    };
    let i = circuit_spice::import(&folder.main, &files).map_err(|e| e.to_string())?;
    Ok(Read {
        library: i.library,
        notes: i.notes.iter().map(ToString::to_string).collect(),
        losses: Vec::new(),
    })
}

/// The files of a folder and below it: a path that leaves it, also through a link, is not there
struct Folder {
    root: PathBuf,
    /// The file asked for, from the root with `/`
    main: String,
}

impl Folder {
    fn new(file: &Path, root: Option<&Path>) -> Result<Folder, String> {
        let fail = |p: &Path, e: std::io::Error| format!("can't read {}: {e}", p.display());
        let file_whole = file.canonicalize().map_err(|e| fail(file, e))?;
        let root = match root {
            Some(r) => r.canonicalize().map_err(|e| fail(r, e))?,
            None => file_whole.parent().unwrap_or(Path::new("/")).to_owned(),
        };
        let below = file_whole
            .strip_prefix(&root)
            .map_err(|_e| format!("{} is not in {}", file.display(), root.display()))?;
        let parts: Vec<_> = below.iter().map(|p| p.to_string_lossy()).collect();
        Ok(Folder {
            main: parts.join("/"),
            root,
        })
    }
}

impl Files for Folder {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.read_at_most(path, FILE_MAX.get() as usize).ok()
    }

    fn read_at_most(&self, path: &str, bytes_max: usize) -> Result<Vec<u8>, ReadError> {
        let whole = self
            .root
            .join(path)
            .canonicalize()
            .ok()
            .ok_or(ReadError::Missing)?;
        if !whole.starts_with(&self.root) {
            return Err(ReadError::Missing);
        }
        better_erc::model::DirFiles(self.root.clone())
            .read_at_most(&whole.to_string_lossy(), bytes_max)
    }

    fn list(&self) -> Vec<String> {
        better_erc::model::DirFiles(self.root.clone()).list()
    }
}
