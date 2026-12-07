//! Flat cables between linked boards (CONN-14): the pin order an FFC or FPC gives, from its type, the contact side of
//! each connector and the side of its board each connector sits on.
//!
//! The cable runs flat between two connectors whose openings face each other. Two top-contact connectors on the top
//! of their boards, joined by a cable with its contacts on the same side at both ends, meet pin 1 to pin N. Each of
//! the three facts turned the other way (a cable with contacts on opposite sides, a connector with its contacts at
//! the bottom, a connector on the bottom of its board) turns the order once more.

use erc_model::layout::Side;
use erc_model::{Board, LinkMap, PartId};
use serde::{Deserialize, Serialize};

/// Which faces of a flat cable carry the contacts at its two ends
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CableKind {
    /// Both ends on the same face: Molex type A, Wurth type 1
    SameSide,
    /// The ends on opposite faces: Molex type D, Wurth type 2
    OppositeSide,
}

impl CableKind {
    /// The name in the project file (`same-side`)
    pub fn name(self) -> &'static str {
        match self {
            CableKind::SameSide => "same-side",
            CableKind::OppositeSide => "opposite-side",
        }
    }

    /// The kind a [`CableKind::name`] names
    pub fn from_name(name: &str) -> Option<CableKind> {
        [CableKind::SameSide, CableKind::OppositeSide]
            .into_iter()
            .find(|k| k.name() == name)
    }

    fn other(self) -> CableKind {
        match self {
            CableKind::SameSide => CableKind::OppositeSide,
            CableKind::OppositeSide => CableKind::SameSide,
        }
    }
}

/// `[parts.REF] cable`: the flat cable from a host connector to the linked board's header
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cable {
    pub kind: CableKind,
    /// The contact side of the host connector, then of the header
    pub contacts: [Side; 2],
    /// The side of its board each connector sits on; `None`: from the layouts, else the top
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sides: Option<[Side; 2]>,
}

/// Where a connector's side came from
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideSource {
    ProjectFile,
    Layout,
    /// No layout was read and the project file does not say: the top
    Assumed,
}

/// The pin order a cable gives, with the sides it rests on
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order {
    /// Pin n meets pin N+1-n
    pub reversed: bool,
    /// The side of its board each connector sits on, host first
    pub sides: [(Side, SideSource); 2],
}

impl Cable {
    /// The pin order between the host's `part` and `board`'s `header`
    pub fn order(&self, host: &Board, part: PartId, board: &Board, header: PartId) -> Order {
        let side = |i: usize, b: &Board, p: PartId| match (&self.sides, layout_side(b, p)) {
            (Some(s), _) => (s[i], SideSource::ProjectFile),
            (None, Some(s)) => (s, SideSource::Layout),
            (None, None) => (Side::Front, SideSource::Assumed),
        };
        let sides = [side(0, host, part), side(1, board, header)];
        Order {
            reversed: (self.kind == CableKind::SameSide)
                ^ (self.contacts[0] != self.contacts[1])
                ^ (sides[0].0 != sides[1].0),
            sides,
        }
    }

    /// The link map of the order
    pub fn map(&self, host: &Board, part: PartId, board: &Board, header: PartId) -> LinkMap {
        if self.order(host, part, board, header).reversed {
            LinkMap::Reversed
        } else {
            LinkMap::ByNumber
        }
    }

    /// The cable kind that gives the other order
    pub fn other_kind(&self) -> CableKind {
        self.kind.other()
    }
}

/// The side a part's footprint sits on, when the board's layout places it
fn layout_side(board: &Board, part: PartId) -> Option<Side> {
    board
        .layout
        .as_ref()?
        .footprints
        .iter()
        .find(|f| f.part == Some(part))
        .map(|f| f.side)
}

/// A side as the project file writes it
pub fn side_name(side: Side) -> &'static str {
    match side {
        Side::Front => "top",
        Side::Back => "bottom",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_fact_turns_the_order() {
        let cable = |kind, contacts: [Side; 2], sides: [Side; 2]| Cable {
            kind,
            contacts,
            sides: Some(sides),
        };
        let b = Board::default();
        let reversed = |c: Cable| c.order(&b, PartId(0), &b, PartId(0)).reversed;
        let (t, bo) = (Side::Front, Side::Back);
        assert!(reversed(cable(CableKind::SameSide, [t, t], [t, t])));
        assert!(!reversed(cable(CableKind::OppositeSide, [t, t], [t, t])));
        assert!(!reversed(cable(CableKind::SameSide, [t, bo], [t, t])));
        assert!(!reversed(cable(CableKind::SameSide, [t, t], [t, bo])));
        assert!(reversed(cable(CableKind::OppositeSide, [t, bo], [t, t])));
        assert!(reversed(cable(CableKind::SameSide, [t, bo], [bo, t])));
    }

    #[test]
    fn sides_default_to_the_top() {
        let c = Cable {
            kind: CableKind::SameSide,
            contacts: [Side::Front; 2],
            sides: None,
        };
        let b = Board::default();
        let o = c.order(&b, PartId(0), &b, PartId(0));
        assert_eq!(o.sides, [(Side::Front, SideSource::Assumed); 2]);
        assert!(o.reversed);
    }
}
