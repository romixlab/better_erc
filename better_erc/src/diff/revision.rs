//! Two revisions of a design compared (VIEW-50): the open one against an older one, by nets, parts and BOM lines. The
//! Compare page draws a [`DesignDiff`].
//!
//! [`compare`] looks at the first board of each design, the one its own files draw, as the base design mounts it;
//! [`compare_boards`] at the linked ones too. A variant's overrides are fields of the part (`Value (variant Lite)`). Virtual parts (`#PWR01`) are left out.

use super::older::{self, Unread};
use erc_model::netcmp::{self, NetDiff};
use erc_model::{
    Board, BoardData, Design, ImportError, Layout, PartFlags, PartId, View, natural_cmp,
};
use erc_parts::mpn::mpns;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

/// The largest file read from a git revision
pub const REVISION_FILE_SIZE_BYTES_MAX: u64 = 256 << 20;

/// The most read from one git revision, all files together
pub const REVISION_SIZE_BYTES_MAX: u64 = 1 << 30;

/// Where the older revision of a design is
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Revision {
    /// Another design: a file, or a directory with one design
    Path(PathBuf),
    /// The open design as a commit, a branch or a tag of its git repository has it
    Git(String),
}

impl fmt::Display for Revision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Revision::Path(path) => path.display().fmt(f),
            Revision::Git(rev) => f.write_str(rev),
        }
    }
}

/// The branches and tags of the git repository that the design at `path` is in, each with the subject of its commit or
/// tag: the newest first, for a list to pick a [`Revision::Git`] from. Empty where there is no repository.
pub fn names(path: &Path) -> Vec<(String, String)> {
    older::names(path)
}

/// What changed from the older revision to the open design
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DesignDiff {
    /// The nets as the pins they connect, `a` the older revision
    pub nets: NetDiff,
    /// By designator in natural order
    pub parts: Vec<PartChange>,
    /// By what is ordered
    pub bom: Vec<BomChange>,
}

/// A part that is not the same in both
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartChange {
    pub designator: String,
    pub kind: PartChangeKind,
}

/// How a part changed
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartChangeKind {
    Added,
    Removed,
    /// In both, with these fields changed
    Fields(Vec<FieldChange>),
}

/// A field of a part (`Value`, `Footprint`, `Mpn1`), its library symbol (`Symbol`), or a flag as KiCad's dialog names
/// it (`DNP`, `Exclude from BOM`), `yes` or `no`. What a variant overrides has the variant's name behind it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldChange {
    pub field: String,
    /// `None`: the older revision does not have the field, or it is empty
    pub was: Option<String>,
    pub now: Option<String>,
}

/// A BOM line with another number of parts: new when none were on it, gone when none are now
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BomChange {
    /// The order code, else the value with the footprint
    pub line: String,
    /// The fitted parts on it, by designator
    pub was: Vec<String>,
    pub now: Vec<String>,
}

/// Why two revisions could not be compared
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RevisionError {
    /// The other design cannot be opened: what [`crate::CheckError`] says
    Open(String),
    /// git cannot be started or refuses: what it says
    Git(String),
    /// The repository has no commit, branch or tag of this name
    NoSuchRevision(String),
    /// The design's main file is not in the git revision
    NotInRevision { file: String, revision: String },
    /// The files of the git revision cannot be read as a design
    Import {
        revision: String,
        error: ImportError,
    },
    /// One side has placements only (a PnP file, a board without its schematic): no nets to compare
    NoParts(String),
    /// A sheet of one side was not read (its file is missing or broken): what is on it is unknown, not removed
    SheetNotRead { design: String, sheet: String },
}

impl fmt::Display for RevisionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RevisionError::Open(message) => f.write_str(message),
            RevisionError::Git(message) => write!(f, "git: {message}"),
            RevisionError::NoSuchRevision(revision) => {
                write!(f, "no commit, branch or tag `{revision}` in the repository")
            }
            RevisionError::NotInRevision { file, revision } => {
                write!(f, "{file} is not in revision {revision}")
            }
            RevisionError::Import { revision, error } => write!(f, "revision {revision}: {error}"),
            RevisionError::NoParts(design) => write!(
                f,
                "{design}: only placements, no nets to compare (a schematic or a netlist has them)"
            ),
            RevisionError::SheetNotRead { design, sheet } => write!(
                f,
                "{design}: the sheet {sheet} is missing or cannot be read, so its parts and nets are unknown"
            ),
        }
    }
}

impl std::error::Error for RevisionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            RevisionError::Import { error, .. } => Some(error),
            _ => None,
        }
    }
}

/// How a board of the design changed: the own one, or a linked one
#[derive(Clone, Debug, PartialEq)]
pub struct BoardDiff {
    /// The board's name in the open design, in the older one when it is gone (`sensor`, `bluepill@A`)
    pub board: String,
    pub change: BoardChange,
}

/// What became of a board
#[derive(Clone, Debug, PartialEq)]
pub enum BoardChange {
    Added,
    Removed,
    /// In both, with what differs
    Compared(DesignDiff),
    /// One side of it cannot be read
    Failed(RevisionError),
}

/// The older design with its drawing, as the checks see it: the own board first, then the linked ones by instance.
/// The project file beside it says which boards are linked. A linked board that cannot be read is left out;
/// [`compare_boards`] names it. It reads files and may run git: not for the thread of a UI.
///
/// # Errors
///
/// The older revision cannot be read, or the parts and nets of its own board are not all known.
pub fn older(main: &Path, old: &Revision) -> Result<Design, RevisionError> {
    let older = older::read(main, old)?;
    whole(&older.design, &old.to_string())?;
    Ok(older.design)
}

/// Compares the own board of the design `new`, read from the main file `main`, with an older revision of it. It reads
/// files and may run git: not for the thread of a UI.
///
/// # Errors
///
/// The older revision cannot be read, or the parts and nets of one side are not all known.
pub fn compare(new: &Design, main: &Path, old: &Revision) -> Result<DesignDiff, RevisionError> {
    let older = older(main, old)?;
    let was = whole(&older, &old.to_string())?;
    let now = whole(new, &main.display().to_string())?;
    Ok(compare_read(was, now))
}

/// [`compare`] for every board of `new`, which has its linked boards beside its own as [`older`] has: the own board
/// first, then the linked ones in natural order. The own boards are a pair whatever their names; linked boards pair
/// by name.
///
/// # Errors
///
/// Those of [`compare`]; a linked board that cannot be compared is its own [`BoardChange::Failed`].
pub fn compare_boards(
    new: &Design,
    main: &Path,
    old: &Revision,
) -> Result<Vec<BoardDiff>, RevisionError> {
    let older = older::read(main, old)?;
    let (old, main) = (old.to_string(), main.display().to_string());
    let unread = Unread::default();
    let pairs = pairs((&older.design, &older.unread, &old), (new, &unread, &main))?;
    Ok(pairs
        .into_iter()
        .map(|(board, pair)| BoardDiff {
            board,
            change: match pair {
                Pair::Added => BoardChange::Added,
                Pair::Removed => BoardChange::Removed,
                Pair::Both(was, now) => BoardChange::Compared(compare_read(was, now)),
                Pair::Failed(error) => BoardChange::Failed(error),
            },
        })
        .collect())
}

/// A board as two revisions of a design have it
pub(super) enum Pair<'a> {
    /// Only the newer one has it
    Added,
    /// Only the older one
    Removed,
    /// The older, then the newer
    Both(&'a Board, &'a Board),
    /// One side of it cannot be read
    Failed(RevisionError),
}

/// A design with the links that were not read, and what an error calls it
type Read<'a> = (&'a Design, &'a Unread, &'a str);

/// The boards of two revisions by name: the own ones, a pair whatever their names, then the linked ones in natural
/// order
pub(super) fn pairs<'a>(
    was: Read<'a>,
    now: Read<'a>,
) -> Result<Vec<(String, Pair<'a>)>, RevisionError> {
    let (own_was, own_now) = (whole(was.0, was.2)?, whole(now.0, now.2)?);
    let mut out = vec![(own_now.name.clone(), Pair::Both(own_was, own_now))];
    let (boards_was, boards_now) = (linked(was.0), linked(now.0));
    let names: BTreeSet<&str> = boards_was
        .keys()
        .chain(boards_now.keys())
        .copied()
        .collect();
    // An unread link with no board on the other side is named by itself
    let unread: BTreeSet<&str> = was
        .1
        .links
        .keys()
        .chain(now.1.links.keys())
        .map(String::as_str)
        .filter(|link| !names.iter().any(|name| older::link_name(name) == *link))
        .collect();
    let mut all: Vec<&str> = names.into_iter().chain(unread).collect();
    all.sort_by(|a, b| natural_cmp(a, b));
    out.extend(all.into_iter().map(|name| {
        let pair = match (boards_was.get(name), boards_now.get(name)) {
            (Some(old), Some(new)) => both(old, new, name, was.2),
            (Some(_), None) => now.1.why(name).map_or(Pair::Removed, Pair::Failed),
            (None, Some(_)) => was.1.why(name).map_or(Pair::Added, Pair::Failed),
            (None, None) => {
                let why = was.1.why(name).or_else(|| now.1.why(name));
                why.map_or(Pair::Removed, Pair::Failed)
            }
        };
        (name.to_owned(), pair)
    }));
    Ok(out)
}

/// The linked boards of a design by name
fn linked(design: &Design) -> BTreeMap<&str, &Board> {
    let boards = design.boards.iter().skip(1);
    boards.map(|board| (board.name.as_str(), board)).collect()
}

fn both<'a>(was: &'a Board, now: &'a Board, name: &str, old: &str) -> Pair<'a> {
    let whole = whole_board(was, &format!("{name} in {old}")).and_then(|()| whole_board(now, name));
    match whole {
        Ok(()) => Pair::Both(was, now),
        Err(error) => Pair::Failed(error),
    }
}

/// Compares two boards that are read: nets, parts and BOM lines
pub fn compare_read(was: &Board, now: &Board) -> DesignDiff {
    DesignDiff {
        nets: netcmp::compare(was, now),
        parts: part_changes(was, now),
        bom: bom_changes(was, now),
    }
}

/// The fields that differ between two parts, whatever their designators
pub fn part_fields(was: (&Board, PartId), now: (&Board, PartId)) -> Vec<FieldChange> {
    field_changes(&stated(was.0, was.1), &stated(now.0, now.1))
}

/// The own board of the design called `name`, when all its parts and nets were read
fn whole<'a>(design: &'a Design, name: &str) -> Result<&'a Board, RevisionError> {
    let board = design.boards.first();
    let board = board.ok_or_else(|| RevisionError::NoParts(name.to_owned()))?;
    whole_board(board, name).map(|()| board)
}

/// Whether all parts and nets of the board called `name` were read
pub(super) fn whole_board(board: &Board, name: &str) -> Result<(), RevisionError> {
    let alone = |layout: &Layout| board.sheets.is_empty() || !layout.states.has(BoardData::Nets);
    if board.nets.is_empty() && board.layout.as_ref().is_some_and(alone) {
        return Err(RevisionError::NoParts(name.to_owned()));
    }
    match unread_sheet(board) {
        Some(sheet) => Err(RevisionError::SheetNotRead {
            design: name.to_owned(),
            sheet: sheet.to_owned(),
        }),
        None => Ok(()),
    }
}

/// The file of a sheet symbol whose sheet is not in the board, its name when it has no file: the importer only notes
/// a sheet it cannot read
fn unread_sheet(board: &Board) -> Option<&str> {
    let read: BTreeSet<&str> = board
        .sheets
        .iter()
        .filter_map(|sheet| Some(sheet.uuid_path.rsplit_once('/')?.1))
        .collect();
    let drawn = board.geometry.iter().flat_map(|g| &g.sheets);
    drawn
        .flat_map(|sheet| &sheet.sheets)
        .find(|symbol| !read.contains(symbol.uuid.as_str()))
        .map(|symbol| filled(&symbol.file).unwrap_or(&symbol.name))
}

/// The parts that are drawn as such, without the virtual ones
pub(super) fn parts(board: &Board) -> impl Iterator<Item = PartId> + '_ {
    (0..board.parts.len())
        .map(PartId::from_index)
        .filter(move |p| !board.part(*p).designator.starts_with('#'))
}

/// A text that says something; KiCad writes `~` for an empty one
fn filled(text: &str) -> Option<&str> {
    let text = text.trim();
    (!text.is_empty() && text != "~").then_some(text)
}

/// What a part states, by the name shown
type Stated = Vec<(String, String)>;

const SYMBOL: &str = "Symbol";

/// The name shown of each flag, its KiCad name and the value it has when nothing states it. The text shown is `yes`
/// for the other value.
const FLAGS: [(&str, &str, bool); 5] = [
    ("DNP", "dnp", false),
    ("Exclude from BOM", "in_bom", true),
    ("Exclude from board", "on_board", true),
    ("Exclude from position files", "in_pos_files", true),
    ("Exclude from simulation", "exclude_from_sim", false),
];

fn flag_text(value: bool, default: bool) -> String {
    let text = if value == default { "no" } else { "yes" };
    text.to_owned()
}

/// A field's name as shown: one that is called like a flag or the symbol says that it is a field
fn field_name(name: &str) -> String {
    if name == SYMBOL || FLAGS.iter().any(|(flag, ..)| *flag == name) {
        format!("{name} (field)")
    } else {
        name.to_owned()
    }
}

fn stated(board: &Board, id: PartId) -> Stated {
    let part = board.part(id);
    let mut out = Stated::new();
    for field in &part.fields {
        // The designator pairs the parts, and a library's `ki_` properties are not the part's
        if field.name == "Reference" || field.name.starts_with("ki_") {
            continue;
        }
        if let Some(text) = field.value.get().and_then(|v| filled(v)) {
            out.push((field_name(&field.name), text.to_owned()));
        }
    }
    if let Some(symbol) = filled(&part.lib_id) {
        out.push((SYMBOL.to_owned(), symbol.to_owned()));
    }
    let flag = |flags: &PartFlags, key: &str| flags.by_name(key).and_then(|f| f.get()).copied();
    for (name, key, default) in FLAGS {
        let value = flag(&part.flags, key).unwrap_or(default);
        out.push((name.to_owned(), flag_text(value, default)));
    }
    for over in &part.variants {
        let variant = &board.variants[over.variant.index()].name;
        for field in &over.fields {
            // An empty text is an override too: the variant takes the field away
            if let Some(text) = field.value.get() {
                let name = format!("{} (variant {variant})", field_name(&field.name));
                out.push((name, text.clone()));
            }
        }
        for (name, key, default) in FLAGS {
            if let Some(value) = flag(&over.flags, key) {
                let name = format!("{name} (variant {variant})");
                out.push((name, flag_text(value, default)));
            }
        }
    }
    out
}

/// The fields that differ, in the order of `now`, then those only `was` has
fn field_changes(was: &[(String, String)], now: &[(String, String)]) -> Vec<FieldChange> {
    let text = |side: &[(String, String)], name: &str| {
        let found = side.iter().find(|(n, _)| n == name);
        found.map(|(_, text)| text.clone())
    };
    let gone = was.iter().filter(|(name, _)| text(now, name).is_none());
    now.iter()
        .chain(gone)
        .map(|(name, _)| FieldChange {
            field: name.clone(),
            was: text(was, name),
            now: text(now, name),
        })
        .filter(|change| change.was != change.now)
        .collect()
}

fn by_designator(board: &Board) -> BTreeMap<&str, Vec<Stated>> {
    let mut out: BTreeMap<&str, Vec<Stated>> = BTreeMap::new();
    for id in parts(board) {
        out.entry(&board.part(id).designator)
            .or_default()
            .push(stated(board, id));
    }
    out
}

fn part_changes(was: &Board, now: &Board) -> Vec<PartChange> {
    let (mut was, mut now) = (by_designator(was), by_designator(now));
    let designators: BTreeSet<&str> = was.keys().chain(now.keys()).copied().collect();
    let mut designators: Vec<&str> = designators.into_iter().collect();
    designators.sort_by(|a, b| natural_cmp(a, b));
    let mut out = Vec::new();
    for designator in designators {
        let mut was = was.remove(designator).unwrap_or_default();
        let mut now = now.remove(designator).unwrap_or_default();
        // Several parts share a designator before annotation (`R?`): the equal ones pair first
        was.retain(|old| {
            let mut candidates = now.iter();
            let same = candidates.position(|new| field_changes(old, new).is_empty());
            same.map(|i| now.remove(i)).is_none()
        });
        let both = was.len().min(now.len());
        let changed = was.iter().zip(&now);
        let kinds = changed
            .map(|(old, new)| PartChangeKind::Fields(field_changes(old, new)))
            .chain(was[both..].iter().map(|_| PartChangeKind::Removed))
            .chain(now[both..].iter().map(|_| PartChangeKind::Added));
        out.extend(kinds.map(|kind| PartChange {
            designator: designator.to_owned(),
            kind,
        }));
    }
    out
}

/// The BOM line a part is on: its first order code, else its value with the footprint's name, else its symbol
pub(super) fn bom_line(view: View<'_>, id: PartId) -> String {
    if let Some((_, code)) = mpns(view, id).first() {
        return (*code).to_owned();
    }
    let field = |name: &str| view.field(id, name).and_then(filled);
    // The same footprint from another library is the same part to order
    let footprint = field("Footprint").map(|f| f.rsplit_once(':').map_or(f, |(_, name)| name));
    match (field("Value"), footprint) {
        (Some(value), Some(footprint)) => format!("{value}, {footprint}"),
        (Some(one), None) | (None, Some(one)) => one.to_owned(),
        (None, None) => filled(&view.board.part(id).lib_id)
            .unwrap_or("no value and no footprint")
            .to_owned(),
    }
}

fn bom_lines(board: &Board) -> BTreeMap<String, Vec<String>> {
    let view = View::base(board);
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in parts(board).filter(|p| view.in_bom(*p)) {
        out.entry(bom_line(view, id))
            .or_default()
            .push(board.part(id).designator.clone());
    }
    for designators in out.values_mut() {
        designators.sort_by(|a, b| natural_cmp(a, b));
    }
    out
}

fn bom_changes(was: &Board, now: &Board) -> Vec<BomChange> {
    let (mut was, mut now) = (bom_lines(was), bom_lines(now));
    let lines: BTreeSet<String> = was.keys().chain(now.keys()).cloned().collect();
    let mut out: Vec<BomChange> = lines
        .into_iter()
        .map(|line| BomChange {
            was: was.remove(&line).unwrap_or_default(),
            now: now.remove(&line).unwrap_or_default(),
            line,
        })
        .filter(|change| change.was.len() != change.now.len())
        .collect();
    out.sort_by(|a, b| natural_cmp(&a.line, &b.line));
    out
}
