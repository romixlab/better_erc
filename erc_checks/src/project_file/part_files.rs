//! The project's own part database files, `parts/*.toml` beside the project file (CFG-5), and the bounded read every
//! file a project names goes through. Circuit files that the entries name (VIEW-15) lie beside them.

use super::FILE_SIZE_BYTES_MAX;
use std::collections::BTreeMap;
use std::fmt::Display;
use std::io::Read;
use std::path::Path;

/// The directory of the part files in the project directory
pub const DIR: &str = "parts";

/// The most part files a project has
pub const FILES_MAX: usize = 256;

/// The text of a file, at most 4 MiB
///
/// # Errors
///
/// A file that cannot be read, is not UTF-8 or is too large; the message starts with `key` and the path.
pub(crate) fn read_text(key: &str, path: &Path) -> Result<String, String> {
    let why = |e: &dyn Display| format!("{key}: {}: {e}", path.display());
    let file = std::fs::File::open(path).map_err(|e| why(&e))?;
    let mut text = String::new();
    file.take(FILE_SIZE_BYTES_MAX + 1)
        .read_to_string(&mut text)
        .map_err(|e| why(&e))?;
    if text.len() as u64 > FILE_SIZE_BYTES_MAX {
        return Err(why(&"larger than 4 MiB"));
    }
    Ok(text)
}

/// The text form of a circuit file, at most 4 MiB: what reads the entries needs no other format
fn read_circuit(path: &Path) -> Result<String, String> {
    let why = |e: &dyn Display| format!("{DIR}: {}: {e}", path.display());
    let file = std::fs::File::open(path).map_err(|e| why(&e))?;
    let mut bytes = Vec::new();
    file.take(FILE_SIZE_BYTES_MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| why(&e))?;
    if bytes.len() as u64 > FILE_SIZE_BYTES_MAX {
        return Err(why(&"larger than 4 MiB"));
    }
    let opened = circuit_tape::open(&bytes).map_err(|e| why(&e))?;
    if let Some(loss) = opened.losses.first() {
        return Err(why(&format!("the file is damaged: {loss}")));
    }
    Ok(circuit_model::text::write(&opened.library))
}

/// What a file of the directory is to a project
enum Kind {
    /// A part file, or a circuit in the text form
    Text,
    /// A circuit file
    Circuit,
}

/// What a visible file of the directory is; a parts snapshot, which `[parts] lock` may keep there, is neither
fn kind(name: &str) -> Option<Kind> {
    if name.starts_with('.') || name.ends_with(".lock.toml") {
        None
    } else if name.ends_with(".toml") {
        Some(Kind::Text)
    } else {
        name.ends_with(".circuit").then_some(Kind::Circuit)
    }
}

/// The part and circuit files in `parts/` of the project directory `dir`, text by file name; none without that directory. Only
/// files directly in it are read, so no name leads out of the project directory.
///
/// # Errors
///
/// More than [`FILES_MAX`] files, one [`read_text`] refuses, or a circuit file that does not read.
pub(crate) fn read(dir: &Path) -> Result<BTreeMap<String, String>, String> {
    let parts = dir.join(DIR);
    let mut out = BTreeMap::new();
    if !parts.is_dir() {
        return Ok(out);
    }
    let why = |e: &dyn Display| format!("{DIR}: {}: {e}", parts.display());
    for entry in std::fs::read_dir(&parts).map_err(|e| why(&e))? {
        let path = entry.map_err(|e| why(&e))?.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(kind) = kind(name).filter(|_| path.is_file()) else {
            continue;
        };
        if out.len() == FILES_MAX {
            return Err(why(&format!("more than {FILES_MAX} part files")));
        }
        let text = match kind {
            Kind::Text => read_text(DIR, &path)?,
            Kind::Circuit => read_circuit(&path)?,
        };
        out.insert(name.to_owned(), text);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_circuit_file_is_read_in_its_text_form() {
        let dir = std::env::temp_dir().join(format!("berc-part-files-{}", std::process::id()));
        let parts = dir.join(DIR);
        std::fs::create_dir_all(&parts).unwrap();
        let text = "[[part]]\nname = \"EX1\"\n[[part.circuit.resistor]]\nbetween = [\"A\", \"B\"]\nohms = 10.0\n";
        let library = circuit_model::text::read(text).unwrap().library;
        let tape = circuit_tape::create(&library).unwrap();
        std::fs::write(parts.join("ex1.circuit"), tape).unwrap();
        let read_back = read(&dir).map(|files| {
            let text = &files["ex1.circuit"];
            circuit_model::text::read(text).unwrap().library
        });
        std::fs::write(parts.join("ex1.circuit"), b"no circuit").unwrap();
        let broken = read(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(read_back, Ok(library));
        assert!(broken.unwrap_err().contains("ex1.circuit"));
    }
}
