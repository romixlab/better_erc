//! IPC-2581 (DPMX): the whole board in one XML file, as Altium, Allegro, Xpedition and KiCad write it, on its own or in
//! a zip archive.
//!
//! The revisions A, B and C and the drafts before A are read by one reader: they differ in where elements stand and
//! not in what these mean. The file draws each layer on its own; [`board`] makes pads, vias and zones of that, and
//! [`crate::board_parts::board`] the parts, pins and nets. What the file does not give is not in
//! [`erc_model::Layout::states`]. `erc_import/tests/exchange.rs` compares the result with the same board read from
//! KiCad.

mod board;
mod features;
mod grid;
mod layers;
mod pads;
mod parts;
mod plane;
mod ring;
mod shape;
mod xml;

use crate::archive::{self, ArchiveError, Kind};
use crate::notes::Notes;
use crate::{board_parts, file_name, text};
use erc_model::layout::{BoardData, Layout};
use erc_model::{
    Confidence, Design, ImportError, ImportOptions, Imported, Importer, Provenance,
    ReadError as FileError, Source,
};
use layers::Layers;
use plane::unit;
use shape::{Piece, Shapes};
use std::fmt;
use xml::{Document, Node, XmlError};

/// The IPC-2581 importer
pub struct Ipc2581Importer;

/// The root element stands in the first bytes, after the XML declaration and comments
const HEAD_BYTES_MAX: usize = 4_096;
/// The largest document that is read
const DOCUMENT_BYTES_MAX: usize = 512 << 20;

/// The mark of the root element
const ROOT: &[u8] = b"<IPC-2581";

/// Why a file is not read
#[derive(Debug)]
enum ReadError {
    File(FileError),
    Archive(ArchiveError),
    Xml(XmlError),
    /// No member of the archive is such a document
    NoMember,
    /// This attribute names no unit of length
    Unit(String),
    /// Shapes name each other deeper than this
    ShapeDepth(usize),
    /// The shapes have more corners than this together
    Corners(usize),
    /// Neither the features of a board nor a stackup
    NoBoard,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::File(e) => e.fmt(f),
            ReadError::Archive(e) => e.fmt(f),
            ReadError::Xml(e) => e.fmt(f),
            ReadError::NoMember => write!(f, "no IPC-2581 document in the archive"),
            ReadError::Unit(unit) => write!(
                f,
                "IPC-2581 with lengths in `{unit}`, not in MILLIMETER, MICRON or INCH"
            ),
            ReadError::ShapeDepth(max) => {
                write!(
                    f,
                    "IPC-2581 with shapes inside each other deeper than {max}"
                )
            }
            ReadError::Corners(max) => {
                write!(f, "IPC-2581 whose shapes have more than {max} corners")
            }
            ReadError::NoBoard => {
                write!(
                    f,
                    "IPC-2581 without a board: it has no features, no parts and no stackup"
                )
            }
        }
    }
}

impl std::error::Error for ReadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ReadError::File(e) => Some(e),
            ReadError::Archive(e) => Some(e),
            ReadError::Xml(e) => Some(e),
            _ => None,
        }
    }
}

impl From<XmlError> for ReadError {
    fn from(e: XmlError) -> ReadError {
        ReadError::Xml(e)
    }
}

impl From<ArchiveError> for ReadError {
    fn from(e: ArchiveError) -> ReadError {
        ReadError::Archive(e)
    }
}

/// Whether a file begins as an IPC-2581 document
fn is_document(head: &[u8]) -> bool {
    let head = &head[..head.len().min(HEAD_BYTES_MAX)];
    head.windows(ROOT.len()).any(|w| w == ROOT)
}

/// Whether the source is such a document, or an archive of one
fn is_ipc2581(src: &Source) -> bool {
    let Some(head) = src.files.head(&src.main, HEAD_BYTES_MAX) else {
        return false;
    };
    if Kind::of(&head) != Some(Kind::Zip) {
        return is_document(&head);
    }
    let Ok(bytes) = src
        .files
        .read_at_most(&src.main, archive::ARCHIVE_BYTES_MAX)
    else {
        return false;
    };
    matches!(member(&src.main, &bytes), Ok(Some(_)))
}

/// The path of the document in an archive
fn member(name: &str, bytes: &[u8]) -> Result<Option<String>, ArchiveError> {
    archive::find(name, bytes, HEAD_BYTES_MAX as u64, |_, head| {
        is_document(head)
    })
}

/// The text of the document, out of its archive when it is in one
fn document(src: &Source) -> Result<String, ReadError> {
    let bytes = src
        .files
        .read_at_most(&src.main, DOCUMENT_BYTES_MAX)
        .map_err(ReadError::File)?;
    if Kind::of(&bytes) != Some(Kind::Zip) {
        return Ok(text::decode(&bytes));
    }
    let path = member(&src.main, &bytes)?.ok_or(ReadError::NoMember)?;
    let mut files = archive::unpack(&src.main, &bytes)?;
    let bytes = files.0.remove(&path).ok_or(ReadError::NoMember)?;
    Ok(text::decode(&bytes))
}

/// The board of a document: its name and its layout
struct Read {
    name: Option<String>,
    layout: Layout,
}

/// Whether KiCad wrote the document. It lists the layers it leaves out because they are empty, and makes up names for
/// parts and pads that have none.
fn is_by_kicad(root: Node<'_>) -> bool {
    root.all("HistoryRecord")
        .flat_map(|h| {
            let packages = h
                .all("FileRevision")
                .filter_map(|r| r.child("SoftwarePackage")?.attr("name"));
            packages.chain(h.attr("software"))
        })
        .any(|name| name.to_ascii_lowercase().contains("kicad"))
}

/// What a step has that is a board
const BOARD_PARTS: [&str; 4] = ["LayerFeature", "Component", "PadStack", "Profile"];

/// The `Step` to read: that which the contents name, else the first with something on it. A panel repeats the step of
/// its board, which is the one to read.
fn step<'d>(root: Node<'d>, data: Node<'d>, file: &str, notes: &mut Notes) -> Option<Node<'d>> {
    let nested = data.all("StepList").flat_map(|l| l.all("Step"));
    let steps: Vec<Node<'d>> = data
        .all("Step")
        .chain(nested)
        .filter(|s| BOARD_PARTS.iter().any(|n| s.child(n).is_some()))
        .collect();
    let (panels, boards): (Vec<Node<'d>>, Vec<Node<'d>>) =
        steps.iter().partition(|s| s.child("StepRepeat").is_some());
    let wanted = root
        .child("Content")
        .and_then(|c| c.child("StepRef")?.attr("name"));
    let named = boards
        .iter()
        .find(|s| wanted.is_some() && s.attr("name") == wanted);
    let found = *named.or(boards.first()).or(panels.first())?;
    let name = found.attr("name").unwrap_or("Step");
    if steps.len() > 1 {
        let text = "the file has several steps (boards or panels); only this one is read";
        notes.ignored(file, name, text);
    }
    if boards.is_empty() {
        let text = "the boards that a panel repeats are not read";
        notes.ignored(file, name, text);
    }
    Some(found)
}

/// The edge of the board and its cutouts
fn profile<'d>(step: Node<'d>, shapes: &Shapes<'d>, unit: f64) -> Vec<Piece> {
    let Some(profile) = step.child("Profile") else {
        return Vec::new();
    };
    let edges = profile.all("Polygon").chain(profile.all("Cutout"));
    edges
        .filter_map(|e| shapes.edge(e, unit, 0.0))
        .flatten()
        .collect()
}

fn read(text: &str, file: &str, source: &Provenance, notes: &mut Notes) -> Result<Read, ReadError> {
    let document = Document::parse(text)?;
    let root = document.root();
    let ecad = root.child("Ecad").ok_or(ReadError::NoBoard)?;
    let header = ecad.child("CadHeader");
    let stated = header.and_then(|h| h.attr("units")).unwrap_or_default();
    let unit = unit(stated).ok_or_else(|| ReadError::Unit(stated.to_owned()))?;
    let data = ecad.child("CadData").ok_or(ReadError::NoBoard)?;
    let layers = Layers::read(data, header, unit, file, notes);
    let Some(step) = step(root, data, file, notes) else {
        return stackup_alone(&layers, file);
    };
    let shapes = Shapes::read(root.child("Content"), unit);
    let names = features::Names::read(step);
    let is_kicad = is_by_kicad(root);
    let parts = parts::Reader {
        root,
        shapes: &shapes,
        layers: &layers,
        names: &names,
        unit,
        file,
        is_kicad,
    }
    .read(step, notes)?;
    let features = features::Reader {
        shapes: &shapes,
        layers: &layers,
        names: &names,
        unit,
        file,
    }
    .read(step, notes)?;
    let source = board::Source {
        layers: &layers,
        features: &features,
        parts: &parts,
        profile: profile(step, &shapes, unit),
        file,
        provenance: source,
        is_kicad,
    };
    Ok(Read {
        name: step.attr("name").map(str::to_owned),
        layout: board::layout(source, notes),
    })
}

/// A file for the maker of the stackup has the layers and nothing on them
fn stackup_alone(layers: &Layers<'_>, file: &str) -> Result<Read, ReadError> {
    if layers.stackup.is_empty() {
        return Err(ReadError::NoBoard);
    }
    Ok(Read {
        name: None,
        layout: Layout {
            file: file.to_owned(),
            states: layers
                .has_sheets()
                .then_some(BoardData::Stackup)
                .into_iter()
                .collect(),
            thickness: layers.thickness,
            layers: layers.table(),
            stackup: layers.stackup.clone(),
            ..Layout::default()
        },
    })
}

impl Importer for Ipc2581Importer {
    fn name(&self) -> &'static str {
        "ipc2581"
    }

    fn sniff(&self, src: &Source) -> Confidence {
        let lower = src.main.to_ascii_lowercase();
        let named = [".xml", ".cvg", ".ipc", ".zip"]
            .iter()
            .any(|e| lower.ends_with(e));
        if named && is_ipc2581(src) {
            Confidence::Yes
        } else {
            Confidence::No
        }
    }

    fn is_board_only(&self) -> bool {
        true
    }

    fn import(&self, src: &Source, _opts: &ImportOptions) -> Result<Imported, ImportError> {
        let file = src.main.as_str();
        let source = Provenance::Board { file: file.into() };
        let mut notes = Notes::default();
        let found = document(src).and_then(|text| read(&text, file, &source, &mut notes));
        let found = match found {
            Ok(found) => found,
            Err(ReadError::File(FileError::Missing)) => {
                return Err(ImportError::Missing(file.to_owned()));
            }
            Err(error) => {
                return Err(ImportError::Invalid {
                    file: file.to_owned(),
                    message: error.to_string(),
                });
            }
        };
        let own = file_name(file);
        let name = own.split_once('.').map_or(own, |(stem, _)| stem);
        let name = found.name.as_deref().unwrap_or(name);
        let board = board_parts::board(name, "ipc2581", found.layout, &source, &mut notes);
        Ok(Imported {
            design: Design::single(board),
            notes: notes.into_vec(),
        })
    }
}

#[cfg(test)]
mod tests;
