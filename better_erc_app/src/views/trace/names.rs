//! The boards' own names for the parts, pins and nets of a circuit, which joins linked boards into one.

use better_erc::model::{BoardId, NetId, PartClass, PartId, PinId, Subject};
use better_erc::workspace::query::{Named, Selected};
use better_erc::workspace::{Circuit, ItemRef};
use std::collections::BTreeMap;

/// The pins each pin of a mated connector meets on the other board
pub(super) type Mates = BTreeMap<PinId, Vec<PinId>>;

pub(super) fn mates(circuit: &Circuit) -> Mates {
    let mut mates = Mates::new();
    if circuit.map.is_some() {
        for link in &circuit.design.links {
            for (a, b) in link.pairs(&circuit.design) {
                mates.entry(a).or_default().push(b);
                mates.entry(b).or_default().push(a);
            }
        }
    }
    mates
}

/// A circuit with the project it is of
#[derive(Clone, Copy)]
pub(super) struct Names<'a> {
    pub(super) selected: &'a Selected,
    pub(super) circuit: &'a Circuit,
}

impl<'a> Names<'a> {
    pub(super) fn new(selected: &'a Selected, circuit: &'a Circuit) -> Names<'a> {
        Names { selected, circuit }
    }

    /// The board a pin of the circuit is on
    pub(super) fn board_of(&self, pin: PinId) -> BoardId {
        self.circuit
            .origin(Subject::Pin(self.circuit.board, pin))
            .board()
    }

    /// The net as a board has it: its own number there, or on the first board that has the net
    pub(super) fn own(&self, net: NetId, board: BoardId) -> Option<(BoardId, NetId)> {
        let members = self.circuit.members(net);
        let here = members.iter().find(|(b, _)| *b == board);
        here.or(members.first()).copied()
    }

    /// The net's name on a board
    pub(super) fn name_on(&self, net: NetId, board: BoardId) -> String {
        let design = &self.selected.snapshot.design;
        match self.own(net, board) {
            Some((board, own)) => design.board(board).net(own).name.clone(),
            None => self.circuit.on().net(net).name.clone(),
        }
    }

    /// A part with its designator on its own board
    pub(super) fn part(&self, part: PartId) -> Named {
        let origin = self.circuit.origin(Subject::Part(self.circuit.board, part));
        let Subject::Part(board, own) = origin else {
            unreachable!("a part comes from a part");
        };
        let snapshot = &self.selected.snapshot;
        Named {
            item: snapshot.item(origin).expect("the part is on its board"),
            name: snapshot.design.board(board).part(own).designator.clone(),
        }
    }

    /// The class in words; `None` when not known
    pub(super) fn class(&self, part: PartId) -> Option<String> {
        let class = self.circuit.analyses.classes.get(part);
        (class != PartClass::Unknown).then(|| class.describe())
    }

    /// The value as the schematic writes it
    pub(super) fn value(&self, part: PartId) -> Option<String> {
        let value = self.circuit.view().value_text(part).and_then(stated)?;
        (value != self.part(part).name).then_some(value)
    }
}

/// A pin by its part's designator and its number on its own board
pub(super) fn pin_named(selected: &Selected, board: BoardId, pin: PinId) -> Named {
    let snapshot = &selected.snapshot;
    let b = snapshot.design.board(board);
    let p = b.pin(pin);
    let item: Option<ItemRef> = snapshot.item(Subject::Pin(board, pin));
    Named {
        item: item.expect("the pin is on its board"),
        name: format!("{}.{}", b.part(p.part).designator, p.number),
    }
}

/// A text of the schematic; `None` for an empty one and for KiCad's `~`
pub(super) fn stated(text: &str) -> Option<String> {
    (!matches!(text.trim(), "" | "~")).then(|| text.to_owned())
}
