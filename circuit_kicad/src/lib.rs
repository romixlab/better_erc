//! Reads a KiCad schematic as a circuit.
//!
//! The hierarchical labels of the root sheet are the pins, every net is a node, and every symbol that is not a power
//! symbol is a device. Sheets below the root are part of the same circuit: each object says on which it is drawn.
//! KiCad is read, never written.

mod device;

use circuit_model::*;
use erc_model::{
    Files, ImportError, ImportNote, ImportOptions, LabelKind, NetId, NoteKind, PartId,
};
use std::collections::{BTreeSet, HashSet};
use std::fmt;

/// The circuit of a schematic, and everything in it that the circuit does not hold.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    pub library: Library,
    pub notes: Vec<ImportNote>,
}

/// Why a schematic cannot be read as a circuit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Kicad(ImportError),
    /// The circuit breaks a rule of the model.
    Model(ModelError),
    /// The project has no schematic.
    Empty,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Kicad(e) => write!(f, "{e}"),
            Error::Model(e) => write!(f, "{e}"),
            Error::Empty => write!(f, "no schematic found"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Kicad(e) => Some(e),
            Error::Model(e) => Some(e),
            Error::Empty => None,
        }
    }
}

/// Reads the schematic `main` (`.kicad_sch` or `.kicad_pro`) and the sheets below it.
///
/// # Errors
///
/// A schematic that does not read, and one that breaks a limit of [`circuit_model::limits`].
pub fn import(files: &dyn Files, main: &str) -> Result<Imported, Error> {
    let options = ImportOptions {
        no_layout: true,
        ..ImportOptions::default()
    };
    let read = erc_kicad::project::read(files, main, &options).map_err(Error::Kicad)?;
    let mut notes = read.notes;
    let board = read
        .design
        .boards
        .first()
        .filter(|b| !b.sheets.is_empty())
        .ok_or(Error::Empty)?;
    let circuit = Assembly::new(board, main).circuit(&mut notes);
    let library = Library {
        circuits: vec![circuit],
    };
    library.check().map_err(Error::Model)?;
    Ok(Imported { library, notes })
}

struct Assembly<'a> {
    board: &'a erc_model::Board,
    builder: Builder,
    /// The name of each net's node.
    nets: Vec<String>,
    sheets: Vec<ScopeId>,
}

impl<'a> Assembly<'a> {
    fn new(board: &'a erc_model::Board, main: &str) -> Assembly<'a> {
        let file = main.rsplit('/').next().unwrap_or(main);
        let name = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
        let mut builder = Builder::new(name);
        let mut sheets = Vec::new();
        for (i, s) in board.sheets.iter().enumerate() {
            let path = board.sheet_path(erc_model::SheetId::from_index(i));
            let id = ScopeId::derived(&["sheet", name, &s.uuid_path]);
            builder.circuit().sheets.push(Sheet { id, name: path });
            sheets.push(id);
        }
        Assembly {
            nets: node_names(board),
            board,
            builder,
            sheets,
        }
    }

    fn circuit(mut self, notes: &mut Vec<ImportNote>) -> Circuit {
        self.pins();
        for i in 0..self.board.parts.len() {
            let part = PartId::from_index(i);
            if self.board.is_component(part) {
                self.part(part, notes);
            }
        }
        self.drawing();
        let file = self
            .board
            .sheets
            .first()
            .map_or("", |s| s.file.as_str())
            .to_owned();
        let wires: usize = self
            .board
            .geometry
            .iter()
            .flat_map(|g| &g.sheets)
            .map(|s| s.wires.len())
            .sum();
        if wires > 0 {
            notes.push(ImportNote {
                file: file.clone(),
                at: "drawing".into(),
                kind: NoteKind::Ignored,
                message: format!("{wires} drawn wires are not kept, only what they join"),
            });
        }
        let (circuit, lost) = self.builder.finish();
        notes.extend(lost.iter().map(|e| ImportNote {
            file: file.clone(),
            at: "circuit".into(),
            kind: NoteKind::Missing,
            message: e.to_string(),
        }));
        circuit
    }

    /// The hierarchical labels of the root sheet, each name once.
    fn pins(&mut self) {
        let mut seen = HashSet::new();
        for l in &self.board.labels {
            if l.kind != LabelKind::Hierarchical
                || l.sheet.index() != 0
                || !seen.insert(l.text.as_str())
            {
                continue;
            }
            let node = self.node(l.net, &l.text);
            let pin = Pin {
                node,
                number: String::new(),
                direction: l.shape.as_deref().and_then(|s| match s {
                    "input" => Some(Direction::Input),
                    "output" => Some(Direction::Output),
                    "bidirectional" => Some(Direction::Bidirectional),
                    "tri_state" => Some(Direction::Tristate),
                    // What KiCad gives a label nobody chose a shape for says nothing
                    _ => None,
                }),
                undervoltage: None,
            };
            self.builder.add(Object::new(pin).named(&l.text));
        }
    }

    /// The node of a net, or one of its own for what joins nothing.
    fn node(&mut self, net: Option<NetId>, alone: &str) -> Ref {
        match net.and_then(|n| self.nets.get(n.index())) {
            Some(name) => self.builder.node(name),
            None => self.builder.node(alone),
        }
    }

    fn part(&mut self, id: PartId, notes: &mut Vec<ImportNote>) {
        let p = self.board.part(id);
        let file = self.board.sheet(p.sheet).file.clone();
        let mut note = |kind, message: String| {
            notes.push(ImportNote {
                file: file.clone(),
                at: format!("symbol {}", p.designator),
                kind,
                message,
            });
        };
        if !self.board.fitted(id, None) {
            note(NoteKind::Ignored, "it is not fitted and is left out".into());
            return;
        }
        let made = device::device(self.board, id, &mut |net, alone| self.node(net, alone));
        for message in made.notes {
            note(NoteKind::Ignored, message);
        }
        let mut object = Object::new(made.body).named(&p.designator);
        let unit = p.units.first();
        object.sheet = self.sheets.get(p.sheet.index()).copied();
        object.place = unit.and_then(|u| u.at.as_ref()).and_then(|at| {
            let place = place(at);
            if place.is_none() {
                note(
                    NoteKind::Ignored,
                    format!("it is turned by {} degrees and gets no place", at.rotation),
                );
            }
            place
        });
        if p.units.len() > 1 {
            note(
                NoteKind::Ignored,
                "only the place of its first unit is kept".into(),
            );
        }
        self.builder.add(object);
    }

    /// The labels that are drawn.
    fn drawing(&mut self) {
        for l in &self.board.labels {
            let (Some(at), Some(net)) = (l.at, l.net) else {
                continue;
            };
            let style = match l.kind {
                LabelKind::Local | LabelKind::LocalPower => LabelStyle::Local,
                LabelKind::Global | LabelKind::Power => LabelStyle::Global,
                LabelKind::Hierarchical | LabelKind::SheetPin => LabelStyle::Sheet,
                LabelKind::Directive => continue,
            };
            let node = Some(self.node(Some(net), &l.text));
            let mut object = Object::new(Label {
                text: l.text.clone(),
                node,
                style,
            });
            object.sheet = self.sheets.get(l.sheet.index()).copied();
            object.place = Some(Place {
                x: at.x,
                y: at.y,
                ..Place::default()
            });
            self.builder.add(object);
        }
    }
}

/// Where a symbol stands; `None` for a turn that is no quarter.
fn place(at: &erc_model::Placement) -> Option<Place> {
    let turns = at.rotation / 90.0;
    let quarter_turns = (0u8..4).find(|q| f64::from(*q) == turns.rem_euclid(4.0))?;
    // KiCad mirrors after the turn, and `x` mirrors top to bottom: that is left to right and half a turn
    let (mirrored, quarter_turns) = match at.mirror {
        None => (false, quarter_turns),
        Some('x') => (true, (6 - quarter_turns) % 4),
        Some(_) => (true, (4 - quarter_turns) % 4),
    };
    Some(Place {
        x: at.at.x,
        y: at.at.y,
        quarter_turns,
        mirrored,
    })
}

/// A name for the node of each net: KiCad's, without the slash of the root sheet where no other net has that name.
fn node_names(board: &erc_model::Board) -> Vec<String> {
    let taken: BTreeSet<&str> = board.nets.iter().map(|n| n.name.as_str()).collect();
    let short = |name: &str| {
        name.strip_prefix('/')
            .filter(|s| !s.is_empty() && !taken.contains(s))
            .map(str::to_owned)
    };
    board
        .nets
        .iter()
        .map(|n| short(&n.name).unwrap_or_else(|| n.name.clone()))
        .collect()
}
