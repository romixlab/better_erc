//! What changed between two revisions of a design, in one report (RPT-18): the findings, then the nets, the parts and
//! the BOM lines of each board. The library side of `berc diff`.
//!
//! A change is said once. The pins of a part that is new or gone are listed with the part and not as changes of the
//! nets they are on ([`NetChanges::by_parts`]).

mod render;

use super::net_changes::NetChanges;
use super::older;
use super::revision::{
    BomChange, FieldChange, Pair, PartChangeKind, Revision, RevisionError, bom_line, compare_read,
    pairs, parts,
};
use super::revision_findings::{FindingsChange, check_older};
use crate::{OpenOptions, Report};
use erc_model::netcmp::{PinSet, pin_sets};
use erc_model::{Board, View, natural_cmp};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The version of the JSON of [`RevisionReport`]; bumped on any incompatible change
pub const REVISION_REPORT_SCHEMA: u32 = 1;

/// What to compare
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sections {
    /// Check both revisions and compare what is found
    pub findings: bool,
    pub nets: bool,
    pub parts: bool,
    pub bom: bool,
}

impl Sections {
    pub const ALL: Sections = Sections {
        findings: true,
        nets: true,
        parts: true,
        bom: true,
    };

    pub const FINDINGS: Sections = Sections {
        findings: true,
        nets: false,
        parts: false,
        bom: false,
    };

    fn has_boards(self) -> bool {
        self.nets || self.parts || self.bom
    }
}

/// What changed from an older revision of a design to a newer one
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RevisionReport {
    /// [`REVISION_REPORT_SCHEMA`]
    pub schema: u32,
    /// The older revision: a git revision, or a path
    pub old: String,
    pub new: String,
    /// `None`: not compared
    pub findings: Option<FindingsChange>,
    /// The own board first, then the linked ones; empty when only findings are compared
    pub boards: Vec<BoardReport>,
}

/// How a board changed
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoardReport {
    /// The board's name in the newer revision; several for the instances of a linked board that changed alike
    /// (`io@A`, `io@B`). Empty: the linked boards of a revision whose project file does not read, which are not known
    pub boards: Vec<String>,
    #[serde(flatten)]
    pub state: BoardState,
}

/// What became of a board
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "state")]
pub enum BoardState {
    /// The design links it now
    Added,
    /// The design does not link it any more
    Removed,
    Compared(BoardChanges),
    /// One side of it cannot be read
    NotCompared {
        why: String,
    },
}

/// The changes of a board that both revisions have; `None` for what was not compared
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoardChanges {
    pub nets: Option<NetChanges>,
    /// By designator in natural order
    pub parts: Option<Vec<PartLine>>,
    pub bom: Option<Vec<BomChange>>,
}

impl BoardChanges {
    fn is_empty(&self) -> bool {
        self.nets.as_ref().is_none_or(NetChanges::is_empty)
            && self.parts.as_ref().is_none_or(Vec::is_empty)
            && self.bom.as_ref().is_none_or(Vec::is_empty)
    }
}

/// A part that is not the same in both
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartLine {
    pub designator: String,
    #[serde(flatten)]
    pub change: PartLineChange,
}

/// How it changed
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "change")]
pub enum PartLineChange {
    Added(Placed),
    Removed(Placed),
    Changed { fields: Vec<FieldChange> },
}

/// A part that only one revision has, as it is there
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    /// The BOM line it is on: its order code, else its value and footprint. `None`: several parts have its
    /// designator, such as before annotation
    pub what: Option<String>,
    /// Its pins on nets that other pins are on too, by number in natural order
    pub pins: Vec<PinOnNet>,
    /// How many more pins are alone on their net
    pub alone: usize,
}

/// A pin and its net
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinOnNet {
    pub pin: String,
    pub net: String,
}

impl RevisionReport {
    /// Compares two revisions of the design at `main`, a file or a directory with one design; a design that only
    /// commits have is named by its main file. `open` is what both sides are opened with for the findings. It reads
    /// files and may run git and all checks.
    ///
    /// # Errors
    ///
    /// A revision cannot be read or checked, or the parts and nets of its own board are not all known. A linked
    /// board that cannot be compared is [`BoardState::NotCompared`].
    pub fn compare(
        main: &Path,
        (old, new): (&Revision, &Revision),
        sections: Sections,
        open: &OpenOptions,
    ) -> Result<RevisionReport, RevisionError> {
        let main = older::main_file(main)?;
        let findings = || {
            let check = |revision| check_older(&main, revision, None, open);
            let (was, now) = both(|| check(old), || check(new));
            Ok(FindingsChange::between(&was?, &now?))
        };
        let boards = || boards(&main, old, new, sections);
        let (findings, boards) = both(
            || sections.findings.then(findings).transpose(),
            || match sections.has_boards() {
                true => boards(),
                false => Ok(Vec::new()),
            },
        );
        Ok(RevisionReport {
            schema: REVISION_REPORT_SCHEMA,
            old: old.to_string(),
            new: new.to_string(),
            // The nets and parts say more plainly why a design cannot be compared
            boards: boards?,
            findings: findings?,
        })
    }

    /// The findings of two saved reports compared, `old` and `new` with the names shown
    pub fn of_reports(old: (&str, &Report), new: (&str, &Report)) -> RevisionReport {
        RevisionReport {
            schema: REVISION_REPORT_SCHEMA,
            old: old.0.to_owned(),
            new: new.0.to_owned(),
            findings: Some(FindingsChange::between(old.1, new.1)),
            boards: Vec::new(),
        }
    }

    /// Whether nothing changed in what was compared
    pub fn is_empty(&self) -> bool {
        let same = |board: &BoardReport| match &board.state {
            BoardState::Compared(changes) => changes.is_empty(),
            _ => false,
        };
        self.findings.as_ref().is_none_or(FindingsChange::is_empty) && self.boards.iter().all(same)
    }

    /// Whether every board was compared
    pub fn is_complete(&self) -> bool {
        let failed = |board: &BoardReport| matches!(board.state, BoardState::NotCompared { .. });
        !self.boards.iter().any(failed)
    }

    /// The report as JSON
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a report serialises")
    }
}

/// Runs both at the same time
fn both<A: Send, B>(a: impl FnOnce() -> A + Send, b: impl FnOnce() -> B) -> (A, B) {
    std::thread::scope(|scope| {
        let a = scope.spawn(a);
        let b = b();
        match a.join() {
            Ok(a) => (a, b),
            Err(panic) => std::panic::resume_unwind(panic),
        }
    })
}

fn boards(
    main: &Path,
    old: &Revision,
    new: &Revision,
    sections: Sections,
) -> Result<Vec<BoardReport>, RevisionError> {
    let (was, now) = both(|| older::read(main, old), || older::read(main, new));
    let (was, now) = (was?, now?);
    let (old, new) = (old.to_string(), new.to_string());
    let pairs = pairs(
        (&was.design, &was.unread, &old),
        (&now.design, &now.unread, &new),
    )?;
    let mut out: Vec<BoardReport> = Vec::new();
    for (at, (name, pair)) in pairs.into_iter().enumerate() {
        let state = match pair {
            Pair::Added => BoardState::Added,
            Pair::Removed => BoardState::Removed,
            Pair::Both(was, now) => BoardState::Compared(changes(was, now, sections)),
            Pair::Failed(error) => BoardState::NotCompared {
                why: error.to_string(),
            },
        };
        let link = |name: &str| older::link_name(name).to_owned();
        let alike = |board: &BoardReport| {
            board.state == state && board.boards.iter().any(|b| link(b) == link(&name))
        };
        // The own board is never an instance of a linked one
        let instances = out.iter_mut().skip(1).find(|board| at > 0 && alike(board));
        match instances {
            Some(board) => board.boards.push(name),
            None => out.push(BoardReport {
                boards: vec![name],
                state,
            }),
        }
    }
    // A board that one side lacks has said so already. One that both lack, or none, has not.
    for error in [was.unread.file, now.unread.file].into_iter().flatten() {
        let state = BoardState::NotCompared {
            why: error.to_string(),
        };
        if !out.iter().any(|board| board.state == state) {
            out.push(BoardReport {
                boards: Vec::new(),
                state,
            });
        }
    }
    Ok(out)
}

fn changes(was: &Board, now: &Board, sections: Sections) -> BoardChanges {
    let diff = compare_read(was, now);
    let (old, new) = (Parts::of(was), Parts::of(now));
    // Pins are told by the parts only where the parts are listed
    let (gone, added) = match sections.parts {
        true => (old.pins_not_in(&new), new.pins_not_in(&old)),
        false => Default::default(),
    };
    let nets = sections
        .nets
        .then(|| NetChanges::of(&diff.nets, &gone, &added));
    let line = |designator: String, kind| PartLine {
        change: match kind {
            PartChangeKind::Added => PartLineChange::Added(new.placed(&designator, &old)),
            PartChangeKind::Removed => PartLineChange::Removed(old.placed(&designator, &new)),
            PartChangeKind::Fields(fields) => PartLineChange::Changed { fields },
        },
        designator,
    };
    let parts = sections.parts.then(|| {
        let parts = diff.parts.into_iter();
        parts.map(|part| line(part.designator, part.kind)).collect()
    });
    BoardChanges {
        nets,
        parts,
        bom: sections.bom.then_some(diff.bom),
    }
}

/// The parts of a board with the pins on nets
struct Parts {
    /// By designator the BOM line of each part that has it
    what: BTreeMap<String, Vec<String>>,
    /// By designator the pins on nets
    pins: BTreeMap<String, Vec<PinOnNet>>,
    /// The nets with one pin
    alone: BTreeSet<String>,
}

impl Parts {
    fn of(board: &Board) -> Parts {
        let view = View::base(board);
        let mut what: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for id in parts(board) {
            let designator = board.part(id).designator.clone();
            what.entry(designator).or_default().push(bom_line(view, id));
        }
        let sets = pin_sets(board);
        let alone = sets.iter().filter(|(_, pins)| pins.len() == 1);
        let alone = alone.map(|(net, _)| net.clone()).collect();
        let mut pins: BTreeMap<String, Vec<PinOnNet>> = BTreeMap::new();
        for (net, set) in &sets {
            for name in set {
                // Pin names are `R1.2`, with the last dot before the number
                if let Some((designator, pin)) = name.rsplit_once('.') {
                    pins.entry(designator.to_owned())
                        .or_default()
                        .push(PinOnNet {
                            pin: pin.to_owned(),
                            net: net.clone(),
                        });
                }
            }
        }
        for pins in pins.values_mut() {
            pins.sort_by(|a, b| natural_cmp(&a.pin, &b.pin));
        }
        Parts { what, pins, alone }
    }

    /// The names of the pins of the parts whose designator `other` does not have
    fn pins_not_in(&self, other: &Parts) -> PinSet {
        let pins = self.pins.iter();
        pins.filter(|(designator, _)| !other.what.contains_key(*designator))
            .flat_map(|(designator, pins)| pins.iter().map(move |p| (designator, p)))
            .map(|(designator, p)| format!("{designator}.{}", p.pin))
            .collect()
    }

    /// The part `designator`, which `other` does not have; of one of several with the designator nothing is said, and
    /// the pins of one that `other` has too are changes of the nets
    fn placed(&self, designator: &str, other: &Parts) -> Placed {
        let what = match self.what.get(designator).map(Vec::as_slice) {
            Some([one]) if !other.what.contains_key(designator) => one.clone(),
            _ => return Placed::default(),
        };
        let pins = self.pins.get(designator).cloned().unwrap_or_default();
        let (alone, pins): (Vec<_>, Vec<_>) =
            pins.into_iter().partition(|p| self.alone.contains(&p.net));
        Placed {
            what: Some(what),
            pins,
            alone: alone.len(),
        }
    }
}
