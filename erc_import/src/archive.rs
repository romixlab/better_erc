//! Archives that board files come in, unpacked in memory and never on disk: zip, tar with gzip, tar, gzip.
//!
//! An archive is not trusted. Its own sizes are not believed: every limit counts the bytes that come out. A name with
//! `..`, an absolute one or a link is left out, so a member can only ever be one of the archive's own files.

use erc_model::MemFiles;
use std::fmt;
use std::io::{self, Cursor, Read};
use std::ops::ControlFlow;

/// The largest archive read, bytes
pub const ARCHIVE_BYTES_MAX: usize = 256 << 20;
/// The largest file in one, bytes
pub const MEMBER_BYTES_MAX: u64 = 512 << 20;
/// All files of one together, bytes
pub const UNPACKED_BYTES_MAX: u64 = 1 << 30;
/// The most members, directories included
pub const MEMBERS_MAX: usize = 50_000;

/// What an archive is by its first bytes
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Zip,
    Gzip,
    Tar,
}

impl Kind {
    pub fn of(bytes: &[u8]) -> Option<Kind> {
        if bytes.starts_with(b"PK\x03\x04") {
            Some(Kind::Zip)
        } else if bytes.starts_with(&[0x1f, 0x8b]) {
            Some(Kind::Gzip)
        } else if bytes.get(257..262) == Some(b"ustar") {
            Some(Kind::Tar)
        } else {
            None
        }
    }
}

/// Why an archive is not read
#[derive(Debug)]
pub enum ArchiveError {
    /// Its first bytes are those of no archive known here
    Unknown,
    /// It has more members than [`MEMBERS_MAX`]
    Members,
    /// A file, or all of them, would be larger than this many bytes
    TooLarge(u64),
    Zip(zip::result::ZipError),
    Io(io::Error),
}

impl fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArchiveError::Unknown => write!(f, "not a zip, gzip or tar archive"),
            ArchiveError::Members => write!(f, "an archive of more than {MEMBERS_MAX} files"),
            ArchiveError::TooLarge(max) => write!(f, "unpacks to more than {} MB", max >> 20),
            ArchiveError::Zip(e) => write!(f, "the zip archive cannot be read: {e}"),
            ArchiveError::Io(e) => write!(f, "the archive cannot be read: {e}"),
        }
    }
}

impl std::error::Error for ArchiveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ArchiveError::Zip(e) => Some(e),
            ArchiveError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for ArchiveError {
    fn from(e: io::Error) -> ArchiveError {
        ArchiveError::Io(e)
    }
}

impl From<zip::result::ZipError> for ArchiveError {
    fn from(e: zip::result::ZipError) -> ArchiveError {
        ArchiveError::Zip(e)
    }
}

/// A tar archive is told by its first header, bytes
const TAR_HEADER_BYTES: u64 = 512;

/// How much more may be unpacked
struct Room {
    bytes: u64,
}

impl Room {
    fn new() -> Room {
        Room {
            bytes: UNPACKED_BYTES_MAX,
        }
    }

    /// The contents of a member, whatever size it says it has
    fn read(&mut self, from: impl Read) -> Result<Vec<u8>, ArchiveError> {
        let max = self.bytes.min(MEMBER_BYTES_MAX);
        let mut out = Vec::new();
        from.take(max + 1).read_to_end(&mut out)?;
        let size = out.len() as u64;
        if size > max {
            return Err(ArchiveError::TooLarge(max));
        }
        self.bytes -= size;
        Ok(out)
    }
}

/// The name of a member as a path in the archive, `/` separated; `None` for one that points out of it
fn inside(name: &str) -> Option<String> {
    let name = name.replace('\\', "/");
    let absolute = name.starts_with('/') || name.as_bytes().get(1) == Some(&b':');
    let parts: Vec<&str> = name
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    let leaves = absolute || parts.is_empty() || parts.contains(&"..");
    (!leaves).then(|| parts.join("/"))
}

/// The files of an archive. Gzip around something that is no tar gives one file, `name`.
pub fn unpack(name: &str, bytes: &[u8]) -> Result<MemFiles, ArchiveError> {
    let mut room = Room::new();
    let mut out = MemFiles::default();
    walk(name, bytes, &mut |path, contents| {
        out.0.insert(path, room.read(contents)?);
        Ok(ControlFlow::Continue(()))
    })?;
    Ok(out)
}

/// The path of the first file of an archive that `is_it` accepts by its path and its first bytes, without unpacking
/// what comes after it
pub fn find(
    name: &str,
    bytes: &[u8],
    head_bytes_max: u64,
    is_it: impl Fn(&str, &[u8]) -> bool,
) -> Result<Option<String>, ArchiveError> {
    let mut found = None;
    walk(name, bytes, &mut |path, contents| {
        let mut head = Vec::new();
        contents.take(head_bytes_max).read_to_end(&mut head)?;
        if is_it(&path, &head) {
            found = Some(path);
            return Ok(ControlFlow::Break(()));
        }
        Ok(ControlFlow::Continue(()))
    })?;
    Ok(found)
}

/// What is done with a file of an archive, by its path and its contents, and whether to go on
type Visit<'v> = dyn FnMut(String, &mut dyn Read) -> Result<ControlFlow<()>, ArchiveError> + 'v;

fn walk(name: &str, bytes: &[u8], visit: &mut Visit) -> Result<(), ArchiveError> {
    match Kind::of(bytes).ok_or(ArchiveError::Unknown)? {
        Kind::Zip => walk_zip(bytes, visit),
        Kind::Tar => walk_tar(bytes, visit),
        Kind::Gzip => {
            let unzipped = || flate2::read::MultiGzDecoder::new(bytes);
            let mut head = Vec::new();
            unzipped().take(TAR_HEADER_BYTES).read_to_end(&mut head)?;
            if Kind::of(&head) == Some(Kind::Tar) {
                // Skipping a member unpacks it too, so the whole stream has an end
                walk_tar(unzipped().take(UNPACKED_BYTES_MAX), visit)
            } else {
                visit(name.to_owned(), &mut unzipped()).map(|_| ())
            }
        }
    }
}

fn walk_zip(bytes: &[u8], visit: &mut Visit) -> Result<(), ArchiveError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    if archive.len() > MEMBERS_MAX {
        return Err(ArchiveError::Members);
    }
    for i in 0..archive.len() {
        let mut member = archive.by_index(i)?;
        if member.is_file()
            && let Some(path) = inside(&member.name()?)
            && visit(path, &mut member)?.is_break()
        {
            break;
        }
    }
    Ok(())
}

fn walk_tar(from: impl Read, visit: &mut Visit) -> Result<(), ArchiveError> {
    let mut archive = tar::Archive::new(from);
    for (i, member) in archive.entries()?.enumerate() {
        if i >= MEMBERS_MAX {
            return Err(ArchiveError::Members);
        }
        let mut member = member?;
        let path = inside(&String::from_utf8_lossy(&member.path_bytes()));
        if member.header().entry_type().is_file()
            && let Some(path) = path
            && visit(path, &mut member)?.is_break()
        {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::Files;
    use std::io::Write;

    fn zipped(members: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, contents) in members {
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file(*name, options).unwrap();
            zip.write_all(contents).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn names_stay_inside() {
        assert_eq!(
            inside("job/matrix/matrix").as_deref(),
            Some("job/matrix/matrix")
        );
        assert_eq!(
            inside("./job//steps\\pcb").as_deref(),
            Some("job/steps/pcb")
        );
        for out in ["../x", "/etc/passwd", "a/../../x", "C:\\x", "", "./"] {
            assert_eq!(inside(out), None, "{out}");
        }
    }

    #[test]
    fn a_zip_in_memory() {
        let bytes = zipped(&[("matrix/matrix", b"STEP"), ("../out", b"no")]);
        let files = unpack("job.zip", &bytes).unwrap();
        assert_eq!(files.list(), ["matrix/matrix"]);
        assert_eq!(files.read("matrix/matrix").unwrap(), b"STEP");
        let found = find("job.zip", &bytes, 2, |_, head| head == b"ST").unwrap();
        assert_eq!(found.as_deref(), Some("matrix/matrix"));
        assert_eq!(find("job.zip", &bytes, 2, |_, _| false).unwrap(), None);
    }

    #[test]
    fn a_tar_with_gzip() {
        let mut tar = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_ustar();
        header.set_size(4);
        header.set_cksum();
        tar.append_data(&mut header, "job/matrix/matrix", &b"STEP"[..])
            .unwrap();
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&tar.into_inner().unwrap()).unwrap();
        let files = unpack("job.tgz", &gz.finish().unwrap()).unwrap();
        assert_eq!(files.read("job/matrix/matrix").unwrap(), b"STEP");
    }

    // A member is cut off at what is left, not at the size it says
    #[test]
    fn the_limit_counts_what_comes_out() {
        let mut room = Room { bytes: 10 };
        assert!(matches!(
            room.read(io::repeat(0)),
            Err(ArchiveError::TooLarge(10))
        ));
        assert_eq!(room.read(&b"four"[..]).unwrap(), b"four");
        assert!(matches!(
            room.read(&b"seventh"[..]),
            Err(ArchiveError::TooLarge(6))
        ));
    }

    #[test]
    fn broken_archives() {
        let whole = zipped(&[("matrix/matrix", b"STEP")]);
        for cut in 0..whole.len() {
            let _ = unpack("job.zip", &whole[..cut]);
        }
        assert!(matches!(unpack("x", b"hello"), Err(ArchiveError::Unknown)));
    }
}
