//! Linked boards (NET-13): a board of its own, read from another KiCad project or schematic, plugged into a part of
//! the host.
//!
//! `[internals.NAME] project = "../dir"` or `schematic = "file"` in the host's project file names the board. A host
//! part whose `Internals` names it with a header (`bluepill@A:P4`) is linked to that header part of the board: each
//! instance (`bluepill@A`, `bluepill@B`) is a board of its own, with its own copy of the parts. `[parts.REF] map`
//! says how the pins pair. [`ProjectFile::read_linked`](crate::project_file::ProjectFile::read_linked) reads the
//! boards when the project opens; [`apply`] adds one per instance to the design before a run, and fills
//! [`Design::links`].
//!
//! A linked board links on from its own connector (NET-31): `[parts."adapter/J1"]` in the host's project file names
//! the board behind it as `[parts.J1]` does for the host, to any depth.

use crate::ctx::Config;
use crate::internals::{self, PartSettings, Spec};
use crate::project::{BoardSource, ImportRequest};
use erc_import::Registry;
use erc_model::{
    Board, BoardId, BoardLink, Design, DirFiles, ImportOptions, LinkMap, PartId, Provenance, Source,
};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

pub mod cable;
pub(crate) mod locate;
pub(crate) mod names;
pub(crate) mod own;
mod project;
pub(crate) mod settings;
#[cfg(test)]
mod tests;

pub use own::Identity;
pub use project::LinkedProject;
use project::Place;

/// What a linked board is read from
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkedKind {
    /// A directory with a design in it, read as `berc check DIR` reads one
    Project,
    /// One schematic file and its sheets
    Schematic,
}

impl LinkedKind {
    /// The project-file key that names it
    pub fn key(self) -> &'static str {
        match self {
            LinkedKind::Project => "project",
            LinkedKind::Schematic => "schematic",
        }
    }
}

/// `[internals.NAME]` with `project` or `schematic`: a board to link to the host's parts
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkedDef {
    pub kind: LinkedKind,
    /// Relative to the host's project directory
    pub path: String,
    pub description: String,
    /// The board as read, its sheet files relative to the host's project directory; `None` until
    /// [`ProjectFile::read_linked`](crate::project_file::ProjectFile::read_linked)
    #[serde(skip)]
    pub board: Option<Arc<Board>>,
    /// What the board's own project says of it (CFG-14), read with the board
    #[serde(skip)]
    pub project: Arc<LinkedProject>,
}

impl LinkedDef {
    /// Reads the board and what its own project says of it. `dir` is the host's project directory and `host` its
    /// project file; the board's import comes from `boards` when given.
    ///
    /// # Errors
    ///
    /// The design, its project file or its parts snapshot does not read; nothing is changed then.
    pub fn read(
        &mut self,
        dir: &Path,
        host: Option<&str>,
        opts: &ImportOptions,
        boards: Option<&dyn BoardSource>,
    ) -> Result<(), String> {
        let host = host.map(|file| dir.join(file));
        let (board, project) = read(dir, self, host.as_deref(), opts, boards)?;
        self.board = Some(Arc::new(board));
        self.project = Arc::new(project);
        Ok(())
    }
}

fn read(
    dir: &Path,
    def: &LinkedDef,
    host: Option<&Path>,
    opts: &ImportOptions,
    boards: Option<&dyn BoardSource>,
) -> Result<(Board, LinkedProject), String> {
    let registry = Registry::default();
    let path = Path::new(&def.path);
    let (base, main, prefix) = match def.kind {
        LinkedKind::Project => {
            let base = dir.join(path);
            let main = crate::project::pick_main(&registry, &base).map_err(|e| e.to_string())?;
            (base, main, def.path.trim_end_matches('/').to_owned())
        }
        LinkedKind::Schematic => {
            let parent = path.parent().unwrap_or(Path::new(""));
            let main = path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| format!("{} names no file", def.path))?;
            let prefix = parent.to_str().unwrap_or_default().to_owned();
            (dir.join(parent), main.to_owned(), prefix)
        }
    };
    let files = DirFiles(base.clone());
    let src = Source::new(main.clone(), &files);
    let (importer, _) = registry
        .pick(&src)
        .ok_or_else(|| format!("no importer reads {main}"))?;
    let request = ImportRequest {
        dir: &base,
        main: &main,
        files: &files,
        importer,
        options: opts,
    };
    let imported = request.from(boards).map_err(|e| e.to_string())?;
    let mut board = imported
        .design
        .boards
        .into_iter()
        .next()
        .ok_or_else(|| format!("{main} holds no board"))?;
    let place = Place {
        dir: &base,
        main: &main,
        prefix: &prefix,
    };
    let project = LinkedProject::read(&place, host)?;
    if !prefix.is_empty() {
        // A sheet finds its drawing by the file
        let sheets = board.sheets.iter_mut().map(|s| &mut s.file);
        let drawings = board.geometry.iter_mut().flat_map(|g| &mut g.sheets);
        for file in sheets.chain(drawings.map(|d| &mut d.file)) {
            *file = format!("{prefix}/{file}");
        }
    }
    Ok((board, project))
}

/// A link a part names, before its board is placed
struct Found {
    /// The part, on the host or on a board linked before
    from: (BoardId, PartId),
    /// The instance's board name (`bluepill@A`)
    instance: String,
    /// The entry's name (`bluepill`)
    name: String,
    header: String,
    origin: String,
}

/// The design with a board for each linked instance the project file's parts name, and the links between them; notes
/// on links that could not be made. The host's parts link first, then those of each board linked so far (NET-31), so
/// an instance that several connectors name is one board. The design is copied only when there is a link.
pub fn apply<'d>(design: &'d Design, config: &Config) -> (Cow<'d, Design>, Vec<String>) {
    let mut notes = Vec::new();
    let Some(host) = design.boards.first() else {
        return (Cow::Borrowed(design), notes);
    };
    let first = found(host, BoardId(0), config, &mut notes);
    let mut placed_by_position = by_position(config);
    if first.is_empty() && placed_by_position.is_empty() {
        return (Cow::Borrowed(design), notes);
    }
    let mut linker = Linker {
        out: design.clone(),
        config,
        boards: BTreeMap::new(),
        headers: BTreeMap::new(),
        notes,
    };
    for f in first {
        linker.link(f);
    }
    // Every board's parts are read once, so this ends whatever the links are
    let mut next = design.boards.len();
    loop {
        while next < linker.out.boards.len() {
            let id = BoardId::from_index(next);
            let found = found(linker.out.board(id), id, config, &mut linker.notes);
            for f in found {
                linker.link(f);
            }
            next += 1;
        }
        let Some(name) = placed_by_position.pop_first() else {
            break;
        };
        linker.board(name, name);
    }
    (Cow::Owned(linker.out), linker.notes)
}

/// The linked boards that a position link names and whose own parts link on: [`crate::needles`] finds them placed
fn by_position(config: &Config) -> BTreeSet<&str> {
    let links_on = |name: &str| {
        let mut keys = config.parts.keys().filter_map(|k| k.rsplit_once('/'));
        config.linked.contains_key(name) && keys.any(|(board, _)| board == name)
    };
    let ends = config.positions.values();
    ends.flat_map(|p| [p.breakout.as_str(), p.board.as_str()])
        .filter(|name| links_on(name))
        .collect()
}

/// A part on a header of an instance, and how their pins pair
struct Mated {
    part: (BoardId, PartId),
    map: LinkMap,
}

/// The design while its boards are linked
struct Linker<'c> {
    out: Design,
    config: &'c Config,
    /// The board of each instance
    boards: BTreeMap<String, BoardId>,
    /// The parts each header of an instance is linked to, with how their pins pair
    headers: BTreeMap<(String, String), Vec<Mated>>,
    notes: Vec<String>,
}

impl Linker<'_> {
    /// The board of `instance`, placed the first time it is named; `None` when the entry `name` was not read
    fn board(&mut self, instance: &str, name: &str) -> Option<BoardId> {
        if let Some(id) = self.boards.get(instance) {
            return Some(*id);
        }
        let mut board = Board::clone(self.config.linked[name].board.as_ref()?);
        instance.clone_into(&mut board.name);
        self.out.boards.push(board);
        let id = BoardId::from_index(self.out.boards.len() - 1);
        self.boards.insert(instance.to_owned(), id);
        Some(id)
    }

    fn link(&mut self, f: Found) {
        let def = &self.config.linked[&f.name];
        let Some(board) = &def.board else {
            self.notes.push(format!(
                "{}: the board of {} was not read, not linked",
                f.origin, f.name
            ));
            return;
        };
        let Some(header) = board.part_by_designator(&f.header) else {
            self.notes.push(format!(
                "{}: {} has no part {}, not linked",
                f.origin, def.path, f.header
            ));
            return;
        };
        let near = self.out.board(f.from.0);
        let settings = settings(&self.out, self.config, f.from);
        let map = match settings.map(|s| (&s.map, &s.cable)) {
            Some((Some(map), _)) => map.clone(),
            Some((None, Some(cable))) => cable.map(near, f.from.1, board, header),
            _ => LinkMap::ByNumber,
        };
        let end = (f.instance.clone(), f.header.clone());
        let others = self.headers.get(&end).into_iter().flatten();
        let mut taken = others.filter(|other| !names_other_pins(&other.map, &map));
        if let Some(other) = taken.next() {
            self.notes.push(format!(
                "{}: {} is also {}:{}; name the instances ({}@A:{h}, {}@B:{h}), or give each part a map to pins of its own, not linked",
                f.origin,
                name_of(&self.out, other.part),
                f.instance,
                f.header,
                f.name,
                f.name,
                h = f.header
            ));
            return;
        }
        let Some(id) = self.board(&f.instance, &f.name) else {
            return;
        };
        let linked = self.headers.entry(end).or_default();
        linked.push(Mated {
            part: f.from,
            map: map.clone(),
        });
        self.out.links.push(BoardLink {
            a: f.from,
            b: (id, header),
            map,
            source: Provenance::ProjectFile {
                file: self.config.file.clone().unwrap_or_default(),
                key: format!("internals.{}.{}", f.name, def.kind.key()),
            },
        });
    }
}

/// Whether two parts can be on one connector at once, as the needles on a pin header are: each has a table, and no pin of
/// the connector is in both
fn names_other_pins(a: &LinkMap, b: &LinkMap) -> bool {
    let (LinkMap::Table(a), LinkMap::Table(b)) = (a, b) else {
        return false;
    };
    a.iter().all(|(_, far)| b.iter().all(|(_, f)| f != far))
}

/// A part as the project file and the joined boards name it: `J5` on the host, `adapter/J1` on a linked board
pub(crate) fn name_of(design: &Design, (board, part): (BoardId, PartId)) -> String {
    let b = design.board(board);
    erc_model::system::designator(&b.name, board.index() == 0, &b.part(part).designator)
}

/// The `[parts.REF]` table of a part on any board of the design
pub(crate) fn settings<'c>(
    design: &Design,
    config: &'c Config,
    (board, part): (BoardId, PartId),
) -> Option<&'c PartSettings> {
    let b = design.board(board);
    config.part_settings(b, board.index() == 0, &b.part(part).designator)
}

/// The parts of `board` whose internals name a linked board, in part order. The parts of a linked board name one in
/// the host's project file only: its schematic's own `Internals` fields speak of that board's project.
fn found(board: &Board, id: BoardId, config: &Config, notes: &mut Vec<String>) -> Vec<Found> {
    let is_host = id.index() == 0;
    let mut out = Vec::new();
    for (i, part) in board.parts.iter().enumerate() {
        let stated = || config.part_settings(board, is_host, &part.designator);
        if !is_host && stated().is_none_or(|s| s.internals.is_none()) {
            continue;
        }
        let Some((text, origin)) = internals::named(board, is_host, part, config) else {
            continue;
        };
        let Some(spec) = Spec::parse(&text) else {
            continue;
        };
        if !config.linked.contains_key(&spec.name) {
            continue;
        }
        let Some(header) = spec.header.clone() else {
            notes.push(format!(
                "{origin}: {text:?} names no header part of {}: write {}:REF, not linked",
                spec.name, spec.name
            ));
            continue;
        };
        out.push(Found {
            from: (id, PartId::from_index(i)),
            instance: spec.board(),
            name: spec.name,
            header,
            origin,
        });
    }
    out
}

/// The first circle of boards that link on to each other, from the `[parts]` table that closes it: that table's key,
/// and the boards in order, the first again at the end
pub(crate) fn circle(config: &Config) -> Option<(&str, Vec<String>)> {
    let mut onward: BTreeMap<&str, Vec<(&str, String)>> = BTreeMap::new();
    for (key, part) in &config.parts {
        let (Some((board, _)), Some(text)) = (key.rsplit_once('/'), &part.internals) else {
            continue;
        };
        let linked = Spec::parse(text).filter(|s| config.linked.contains_key(&s.name));
        if let Some(spec) = linked {
            onward.entry(board).or_default().push((key, spec.board()));
        }
    }
    let mut done = BTreeSet::new();
    let starts: Vec<&str> = onward.keys().copied().collect();
    starts
        .into_iter()
        .find_map(|start| circle_from(start, &onward, &mut done))
}

/// [`circle`] among the boards reached from `start`; `done` holds the boards known to lead into none
fn circle_from<'c>(
    start: &str,
    onward: &BTreeMap<&'c str, Vec<(&'c str, String)>>,
    done: &mut BTreeSet<String>,
) -> Option<(&'c str, Vec<String>)> {
    // The boards on the way from `start`, each with the number of its links followed
    let mut way = vec![(start.to_owned(), 0)];
    while let Some((board, followed)) = way.last_mut() {
        let links = onward.get(board.as_str());
        let Some((key, to)) = links.and_then(|l| l.get(*followed)) else {
            done.insert(board.clone());
            way.pop();
            continue;
        };
        *followed += 1;
        if let Some(at) = way.iter().position(|(b, _)| b == to) {
            let mut boards: Vec<String> = way.drain(at..).map(|(b, _)| b).collect();
            boards.push(to.clone());
            return Some((key, boards));
        }
        if !done.contains(to) {
            way.push((to.clone(), 0));
        }
    }
    None
}
