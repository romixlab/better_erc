//! What the inspector shows: the details of one item, or a line for each of several.

mod board;
mod net;
mod part;
mod pin;
mod several;

pub(crate) use board::BoardFacts;
use board::board_facts;
use net::in_file;
pub(crate) use net::{NetMore, Statement};
pub(crate) use part::PartMore;
pub(crate) use pin::PinMore;
pub(crate) use several::Sums;

use crate::item_findings::ItemFindings;
use crate::session::Query;
use better_erc::model::Subject;
use better_erc::workspace::query::{
    DrawnDetail, DrawnFacts, Named, NetDetail, PartDetail, PartPin, Selected, SheetFacts,
};
use better_erc::workspace::{Circuit, Item, ItemRef, Selection};

/// The details of the selected items
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct DetailQuery(pub Vec<ItemRef>);

#[derive(Debug)]
pub(crate) enum Details {
    One(Box<Detail>),
    /// More than one item: which they are, to pick one, and what they have in common
    Several(Vec<Brief>, Box<Sums>),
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
    /// The net of a pin
    pub net: Option<Named>,
}

#[derive(Debug)]
pub(crate) struct Detail {
    pub what: What,
    /// The findings about it; why they are not known when the checks could not run
    pub findings: Result<ItemFindings, String>,
    /// What was clicked on a sheet to select it: this segment of the net, this field of the part
    pub drawn: Vec<Clicked>,
}

/// A drawn thing with what it says
#[derive(Debug)]
pub(crate) struct Clicked {
    pub detail: DrawnDetail,
    pub facts: DrawnFacts,
}

impl Clicked {
    fn of(on: &Selection, detail: DrawnDetail) -> Clicked {
        Clicked {
            facts: on.drawn_facts(&detail).unwrap_or_default(),
            detail,
        }
    }
}

#[derive(Debug)]
pub(crate) enum What {
    Net(Box<NetDetail>, Box<NetMore>),
    Part(Box<PartDetail>, Box<PartMore>),
    Pin(Box<PartPin>, Box<PinMore>),
    Sheet(Box<SheetFacts>),
    Board(Box<BoardFacts>),
    /// A drawn thing that stands for nothing else, such as a text
    Drawn(Box<Clicked>),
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
                drawn: with.into_iter().map(|d| Clicked::of(on, d)).collect(),
            })),
            _ => {
                let sums = Sums::of(&briefs);
                Details::Several(briefs, Box::new(sums))
            }
        }
    }
}

/// An item in a line. Of many selected items each has one, so it asks for no more than the line shows.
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
        net: None,
    };
    let gone = || plain("item", "no longer in the design".to_owned());
    if matches!(item.item, Item::Drawn { .. }) {
        return on.drawn(item).map_or_else(gone, |d| plain("drawn", d.text));
    }
    let Some((selected, subject)) = place_of(on, item) else {
        return gone();
    };
    let known = match subject {
        Subject::Net(..) => on.net(item).map(|net| Brief {
            named: net.row.net,
            members: net.row.members,
            about: match net.row.pins {
                1 => "1 pin".to_owned(),
                pins => format!("{pins} pins"),
            },
            ..plain("net", String::new())
        }),
        Subject::Part(..) => on.part(item).map(|part| Brief {
            about: words([part.row.class.as_ref(), part.row.value.as_ref()]),
            named: part.row.part,
            ..plain("part", String::new())
        }),
        Subject::Pin(..) => on.part(item).and_then(|part| {
            let pin = part.pins.into_iter().find(|p| p.item == *item)?;
            Some(Brief {
                named: Named {
                    item: item.clone(),
                    name: format!("{}.{}", part.row.part.name, pin.number),
                },
                about: words([pin.name.as_ref(), None]),
                net: pin.net,
                ..plain("pin", String::new())
            })
        }),
        Subject::Board(_) => {
            let board = board_facts(selected, subject);
            Some(plain("board", format!("{} parts", board.parts)))
        }
        Subject::Sheet(..) => Some(plain("sheet", String::new())),
        _ => Some(plain("item", String::new())),
    };
    known.unwrap_or_else(gone)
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

/// The selected project of an item, with the item's ids there
fn place_of<'s>(on: &'s Selection, item: &ItemRef) -> Option<(&'s Selected, Subject)> {
    let mut projects = on.projects.iter();
    projects.find_map(|s| Some((s, s.snapshot.resolve(item)?)))
}

fn what(on: &Selection, item: &ItemRef) -> What {
    let gone = || What::Gone(item_name(&item.item, &item.board.name));
    if matches!(item.item, Item::Drawn { .. }) {
        let drawn = on.drawn(item).map(|d| Clicked::of(on, d));
        return drawn.map_or_else(gone, |d| What::Drawn(Box::new(d)));
    }
    let Some((selected, subject)) = place_of(on, item) else {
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
                facts: on.net_facts(item),
            };
            What::Net(Box::new(detail), Box::new(more))
        }),
        Subject::Part(..) => on.part(item).map(|detail| {
            let mut more = place.and_then(|p| p.part_more(subject)).unwrap_or_default();
            more.facts = on.part_facts(item);
            more.circuit = on.circuit_facts(item).filter(|known| {
                // Of a passive nobody asks for one
                let is_chip = || {
                    let place = place?;
                    let Subject::Part(board, own) = subject else {
                        return None;
                    };
                    let id = place.circuit.part(board, own)?;
                    Some(place.circuit.analyses.classes.get(id).is_ic())
                };
                known.is_ok() || is_chip() == Some(true)
            });
            What::Part(Box::new(detail), Box::new(more))
        }),
        Subject::Pin(board, pin) => on.part(item).and_then(|detail| {
            let own = detail.pins.into_iter().find(|p| p.item == *item)?;
            let net = selected.snapshot.design.board(board).pin(pin).net;
            let volts = net
                .zip(place)
                .and_then(|(n, p)| p.used(p.circuit.net(board, n)?));
            let more = PinMore {
                part: detail.row.part,
                volts,
                facts: on.pin_facts(item),
                circuit: on.circuit_facts(item),
            };
            Some(What::Pin(Box::new(own), Box::new(more)))
        }),
        Subject::Board(_) => Some(What::Board(Box::new(board_facts(selected, subject)))),
        Subject::Sheet(..) => on.sheet_facts(item).map(|s| What::Sheet(Box::new(s))),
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
