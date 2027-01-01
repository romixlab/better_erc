//! The files of a job by their place in it: in an archive unpacked in memory, or in a directory. A file may be
//! compressed with `compress` (`features.Z`).
//!
//! A job names its own files, so a name is never believed: one with a separator or `..` is no name, and a path is made
//! only of fixed words and names that passed.

use super::lzw;
use crate::{archive, text};
use erc_model::{Files, ReadError};
use std::cell::Cell;
use std::fmt;

/// The longest name of a step, a layer or a symbol, bytes. The format allows 64.
const NAME_BYTES_MAX: usize = 255;

/// Why a file of a job is not read
#[derive(Debug)]
pub(super) enum JobError {
    Read(ReadError),
    Compressed(lzw::LzwError),
    /// All files read so far are larger than this many bytes together
    Full(u64),
}

impl fmt::Display for JobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JobError::Read(e) => write!(f, "{e}"),
            JobError::Compressed(e) => write!(f, "{e}"),
            JobError::Full(max) => write!(f, "the files of the job are over {} MB", max >> 20),
        }
    }
}

impl std::error::Error for JobError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            JobError::Read(e) => Some(e),
            JobError::Compressed(e) => Some(e),
            JobError::Full(_) => None,
        }
    }
}

/// The files of a job
pub(super) struct Job<'f> {
    files: &'f dyn Files,
    /// The directory of the job among the files, empty or with `/` at its end
    root: &'f str,
    /// How many bytes may still be read
    room: Cell<u64>,
}

/// Whether a file names a step, a layer or a symbol that can be a directory of the job
fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= NAME_BYTES_MAX
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':', '\0'])
}

impl<'f> Job<'f> {
    pub fn new(files: &'f dyn Files, root: &'f str) -> Job<'f> {
        Job {
            files,
            root,
            room: Cell::new(archive::UNPACKED_BYTES_MAX),
        }
    }

    /// The text of the file at a path given by its parts; `None` when the job has none. The names in a matrix are in
    /// capitals in version 7 and the directories never are, so both are tried.
    pub fn text(&self, path: &[&str]) -> Result<Option<String>, JobError> {
        if !path.iter().all(|name| is_name(name)) {
            return Ok(None);
        }
        let joined = path.join("/");
        let lower = joined.to_lowercase();
        let as_named = (joined != lower).then_some(joined);
        for path in [Some(lower), as_named].into_iter().flatten() {
            for end in ["", ".Z", ".z"] {
                let path = format!("{}{path}{end}", self.root);
                match self.bytes(&path, !end.is_empty()) {
                    Err(JobError::Read(ReadError::Missing)) => {}
                    read => return read.map(|bytes| Some(text::decode(&bytes))),
                }
            }
        }
        Ok(None)
    }

    /// Whether the job has a file at a path, without reading it
    pub fn has(&self, path: &[&str]) -> bool {
        let joined = path.join("/");
        path.iter().all(|name| is_name(name))
            && [joined.to_lowercase(), joined].iter().any(|path| {
                ["", ".Z", ".z"].iter().any(|end| {
                    let path = format!("{}{path}{end}", self.root);
                    self.files.head(&path, 1).is_some()
                })
            })
    }

    fn bytes(&self, path: &str, is_compressed: bool) -> Result<Vec<u8>, JobError> {
        let room = self.room.get();
        let bytes_max = usize::try_from(room.min(archive::MEMBER_BYTES_MAX)).unwrap_or(usize::MAX);
        let full = JobError::Full(archive::UNPACKED_BYTES_MAX);
        let bytes = match self.files.read_at_most(path, bytes_max) {
            Ok(bytes) if is_compressed => match lzw::unpack(&bytes, bytes_max) {
                Ok(bytes) => bytes,
                Err(lzw::LzwError::TooLarge(_)) if room < archive::MEMBER_BYTES_MAX => {
                    return Err(full);
                }
                Err(e) => return Err(JobError::Compressed(e)),
            },
            Ok(bytes) => bytes,
            Err(ReadError::TooLarge(_)) if room < archive::MEMBER_BYTES_MAX => return Err(full),
            Err(e) => return Err(JobError::Read(e)),
        };
        self.room.set(room.saturating_sub(bytes.len() as u64));
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::MemFiles;

    #[test]
    fn a_file_by_either_case_and_compressed() {
        let files = MemFiles::default()
            .with("job/steps/pcb/profile", "plain")
            .with("job/steps/Odd/profile", "odd")
            .with(
                "job/steps/pcb/eda/data.Z",
                lzw::tests::pack(b"compressed", 16),
            );
        let job = Job::new(&files, "job/");
        let text = |path: &[&str]| job.text(path).unwrap();
        assert_eq!(text(&["steps", "PCB", "profile"]).as_deref(), Some("plain"));
        assert_eq!(text(&["steps", "Odd", "profile"]).as_deref(), Some("odd"));
        assert_eq!(
            text(&["steps", "pcb", "eda", "data"]).as_deref(),
            Some("compressed")
        );
        assert_eq!(text(&["steps", "pcb", "stephdr"]), None);
        assert!(job.has(&["steps", "PCB", "eda", "data"]));
        assert!(!job.has(&["steps", "pcb", "stephdr"]) && !job.has(&["..", "job"]));
    }

    #[test]
    fn a_name_cannot_lead_out_of_the_job() {
        let files = MemFiles::default()
            .with("secret", "no")
            .with("steps/../secret", "no");
        let job = Job::new(&files, "");
        for name in ["..", ".", "", "../secret", "a/b", "C:", "a\\b", "a\0"] {
            assert_eq!(job.text(&["steps", name]).unwrap(), None, "{name}");
        }
        assert_eq!(job.text(&["steps", "..", "secret"]).unwrap(), None);
    }

    #[test]
    fn a_broken_file_is_an_error() {
        let files = MemFiles::default().with("matrix/matrix.Z", "no such thing");
        let error = Job::new(&files, "")
            .text(&["matrix", "matrix"])
            .unwrap_err();
        assert!(matches!(
            error,
            JobError::Compressed(lzw::LzwError::NotCompressed)
        ));
    }
}
