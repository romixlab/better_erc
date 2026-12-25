//! What the inspector shows: the details of one item, or a line for each of several.

mod board;
mod net;
mod part;

pub(crate) use board::BoardFacts;
use board::board_facts;
use net::in_file;
pub(crate) use net::{NetMore, Statement};
pub(crate) use part::PartMore;

use crate::item_findings::ItemFindings;
use crate::session::Query;
use better_erc::model::Subject;
use better_erc::workspace::query::{DrawnDetail, Named, NetDetail, PartDetail, PartPin, Selected};
use better_erc::workspace::{Circuit, Item, ItemRef, Selection};

/// The details of the selected items
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct DetailQuery(pub Vec<ItemRef>);

#[derive(Debug)]
pub(crate) enum Details {
    One(Box<Detail>),
    /// More than one item: which they are, to pick one
    Several(Vec<Brief>),
}

/// A selected item in a line
#[derive(Debug)]
pub(crate) struct Brief {
    pub named: Named,
    /// A net's members on every board, else empty
    pub members: Vec<ItemRef>,
    pub kind: &'static str,
    /// Its class and value
    pub about: String,
}

#[derive(Debug)]
pub(crate) struct Detail {
    pub what: What,
    /// The findings about it; why they are not known when the checks could not run
    pub findings: Result<ItemFindings, String>,
    /// What was clicked on a sheet to select it: this segment of the net, this field of the part
    pub drawn: Vec<DrawnDetail>,
}

#[derive(Debug)]
pub(crate) enum What {
    Net(NetDetail, NetMore),
    Part(Box<PartDetail>, PartMore),
    Pin(Box<PartPin>, Named, Option<Statement>),
    Board(BoardFacts),
    /// A drawn thing that stands for nothing else, such as a text
    Drawn(Box<DrawnDetail>),
    /// An item without details of its own, by its name
    Other(String),
    /// The design has it no more
    Gone(String),
}

impl Query for DetailQuery {
    type Answer = Details;

    fn run(&self, on: &Selection) -> Details {
        let mut briefs: Vec<Brief> = Vec::new();
        let (drawn, items): (Vec<&ItemRef>, Vec<&ItemRef>) = {
            let is_drawn = |i: &&ItemRef| matches!(i.item, Item::Drawn { .. });
            self.0.iter().partition(is_drawn)
        };
        // A drawn thing comes with the net or the part it is of
        let mut with: Vec<DrawnDetail> = Vec::new();
        let mut alone = Vec::new();
        for item in drawn {
            let detail = on.drawn(item);
            let is_with = detail.as_ref().is_some_and(|d| {
                let net = d.net.iter().flat_map(|(_, members)| members);
                let of = d.of.iter().map(|of| &of.item);
                net.chain(of).any(|i| items.contains(&i))
            });
            match detail.filter(|_| is_with) {
                Some(detail) => with.push(detail),
                None => alone.push(item),
            }
        }
        for item in items.into_iter().chain(alone) {
            // A net is selected with its members on every board, and counts once
            if !briefs.iter().any(|b| b.members.contains(item)) {
                briefs.push(brief(on, item));
            }
        }
        match briefs.as_slice() {
            [one] => Details::One(Box::new(Detail {
                what: what(on, &one.named.item),
                findings: ItemFindings::of(on, &one.named.item, &one.members),
                drawn: with,
            })),
            _ => Details::Several(briefs),
        }
    }
}

fn brief(on: &Selection, item: &ItemRef) -> Brief {
    let words = |texts: [Option<&String>; 2]| {
        let texts: Vec<&str> = texts.into_iter().flatten().map(String::as_str).collect();
        texts.join(" ")
    };
    let plain = |kind, about: String| Brief {
        named: Named {
            item: item.clone(),
            name: item_name(&item.item, &item.board.name),
        },
        members: Vec::new(),
        kind,
        about,
    };
    match what(on, item) {
        What::Net(net, _) => Brief {
            named: net.row.net,
            members: net.row.members,
            kind: "net",
            about: match net.row.pins {
                1 => "1 pin".to_owned(),
                pins => format!("{pins} pins"),
            },
        },
        What::Part(part, _) => Brief {
            about: words([part.row.class.as_ref(), part.row.value.as_ref()]),
            named: part.row.part,
            ..plain("part", String::new())
        },
        What::Pin(pin, part, _) => Brief {
            named: Named {
                item: item.clone(),
                name: format!("{}.{}", part.name, pin.number),
            },
            about: words([pin.name.as_ref(), None]),
            ..plain("pin", String::new())
        },
        What::Board(board) => plain("board", format!("{} parts", board.parts)),
        What::Drawn(drawn) => plain("drawn", drawn.text),
        What::Other(_) => plain("item", String::new()),
        What::Gone(_) => plain("item", "no longer in the design".to_owned()),
    }
}

/// The name of an item without the design it is in
fn item_name(item: &Item, board: &str) -> String {
    match item {
        Item::Board => board.to_owned(),
        Item::Part(part) => part.name.clone(),
        Item::Pin { part, pin } => format!("{}.{}", part.name, pin.name),
        Item::Net(net) => net.name.clone(),
        Item::Sheet(sheet) => sheet.name.clone(),
        Item::Label { label, .. } => label.name.clone(),
        Item::Pad { footprint, pad } => format!("{footprint}.{}", pad.name),
        Item::Drawn { drawn, .. } => drawn.kind.title().to_owned(),
    }
}

fn what(on: &Selection, item: &ItemRef) -> What {
    let gone = || What::Gone(item_name(&item.item, &item.board.name));
    if matches!(item.item, Item::Drawn { .. }) {
        return on
            .drawn(item)
            .map_or_else(gone, |d| What::Drawn(Box::new(d)));
    }
    let found = on
        .projects
        .iter()
        .find_map(|s| Some((s, s.snapshot.resolve(item)?)));
    let Some((selected, subject)) = found else {
        return gone();
    };
    let circuit = selected.snapshot.circuit(subject.board());
    let place = circuit.map(|circuit| Place { selected, circuit });
    let details = match subject {
        Subject::Net(board, net) => on.net(item).map(|detail| {
            let known = place.and_then(|p| Some(p.statements(p.circuit.net(board, net)?)));
            let more = NetMore {
                stated: known.unwrap_or_default(),
                in_file: in_file(&selected.snapshot, &detail),
            };
            What::Net(detail, more)
        }),
        Subject::Part(..) => on.part(item).map(|detail| {
            let more = place.and_then(|p| p.part_more(subject));
            What::Part(Box::new(detail), more.unwrap_or_default())
        }),
        Subject::Pin(board, pin) => on.part(item).and_then(|detail| {
            let own = detail.pins.into_iter().find(|p| p.item == *item)?;
            let net = selected.snapshot.design.board(board).pin(pin).net;
            let volts = net
                .zip(place)
                .and_then(|(n, p)| p.used(p.circuit.net(board, n)?));
            Some(What::Pin(Box::new(own), detail.row.part, volts))
        }),
        Subject::Board(_) => Some(What::Board(board_facts(selected, subject))),
        _ => Some(What::Other(item_name(&item.item, &item.board.name))),
    };
    details.unwrap_or_else(gone)
}

/// A circuit of a selected project
#[derive(Clone, Copy)]
struct Place<'s> {
    selected: &'s Selected,
    circuit: &'s Circuit,
}

impl Place<'_> {
    fn item(&self, subject: Subject) -> Option<ItemRef> {
        self.selected.snapshot.item(self.circuit.origin(subject))
    }
}
