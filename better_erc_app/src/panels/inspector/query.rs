//! What the inspector shows: the details of one item, or a line for each of several.

use super::source::Source;
use crate::item_findings::ItemFindings;
use crate::session::Query;
use better_erc::analysis::power::{name_voltage, named_voltages};
use better_erc::analysis::power_tree::{Span, VoltageBy};
use better_erc::checks::project_file::nets::NetVoltage;
use better_erc::model::{NetId, Subject};
use better_erc::parts::mpn::mpn_entries;
use better_erc::workspace::query::{DrawnDetail, Named, NetDetail, PartDetail, PartPin, Selected};
use better_erc::workspace::{Circuit, Item, ItemRef, Selection, Snapshot};
use std::collections::BTreeMap;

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

/// A voltage that something states for a net
#[derive(Clone, Debug)]
pub(crate) struct Statement {
    pub span: Span,
    /// What states it (`the net's name`, `the output of`)
    pub by: &'static str,
    /// The part or rail that `by` is about
    pub item: Option<Named>,
    pub source: Source,
    /// The one berc goes by
    pub is_used: bool,
}

/// What the nets query does not tell of a net
#[derive(Debug)]
pub(crate) struct NetMore {
    /// Every voltage stated for it, the one berc goes by first
    pub stated: Vec<Statement>,
    /// What the project file says; why it cannot say anything about this net
    pub in_file: Result<InFile, String>,
}

/// A net in the project file
#[derive(Debug)]
pub(crate) struct InFile {
    /// The name the file has it under
    pub net: String,
    /// `None`: the file states none
    pub voltage: Option<NetVoltage>,
}

/// What the parts query does not tell of a part
#[derive(Debug, Default)]
pub(crate) struct PartMore {
    pub class_from: Option<Source>,
    pub order_codes: Vec<OrderCode>,
    pub fields: Vec<FieldFact>,
    /// The statement berc goes by for the net of each pin that has one
    pub volts: BTreeMap<ItemRef, Statement>,
}

#[derive(Debug)]
pub(crate) struct OrderCode {
    pub code: String,
    pub maker: Option<String>,
    pub source: Option<Source>,
}

#[derive(Debug)]
pub(crate) struct FieldFact {
    pub name: String,
    pub value: String,
    pub source: Source,
}

#[derive(Debug)]
pub(crate) struct BoardFacts {
    pub name: String,
    pub project: String,
    /// Not the project's own, but one linked to it
    pub is_linked: bool,
    pub tool: String,
    pub version: Option<String>,
    pub files: Vec<String>,
    pub revision: Option<String>,
    pub sheets: usize,
    pub parts: usize,
    pub nets: usize,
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

/// The project file knows a net that runs over linked boards by its name on the first of them
fn in_file(snapshot: &Snapshot, net: &NetDetail) -> Result<InFile, String> {
    let first = net.row.members.first().unwrap_or(&net.row.net.item);
    let Item::Net(name) = &first.item else {
        return Err("The net has no name".to_owned());
    };
    let is_own = snapshot.board_of(first).is_some_and(|b| snapshot.is_own(b));
    if !is_own {
        let board = &first.board.name;
        return Err(format!(
            "The net is on {board}, a linked board: its own project file states the voltage"
        ));
    }
    let file = snapshot.project_file.as_ref();
    let facts = file.and_then(|f| f.config.nets.get(&name.name));
    Ok(InFile {
        net: name.name.clone(),
        voltage: facts.and_then(|f| f.voltage),
    })
}

fn board_facts(selected: &Selected, subject: Subject) -> BoardFacts {
    let snapshot = &selected.snapshot;
    let id = subject.board();
    let board = snapshot.design.board(id);
    BoardFacts {
        name: board.name.clone(),
        project: snapshot.project.to_string(),
        is_linked: id.index() >= snapshot.own_boards,
        tool: board.source.tool.clone(),
        version: board.source.version.clone(),
        files: board.source.files.clone(),
        revision: board.sheets.first().and_then(|s| s.rev.clone()),
        sheets: board.sheets.len(),
        parts: board.view(None).components().count(),
        nets: board.nets.len(),
    }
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

    /// Every voltage stated for a net of the circuit, the one berc goes by first; for a signal the level its name states
    fn statements(&self, net: NetId) -> Vec<Statement> {
        let Some(facts) = self.circuit.analyses.power_tree.voltages.get(&net) else {
            return self.level(net).into_iter().collect();
        };
        let used = facts.resolve();
        let mut out: Vec<Statement> = facts
            .iter()
            .map(|fact| {
                let (span, by) = fact.value;
                let (by, item) = self.by(net, by);
                Statement {
                    span,
                    by,
                    item,
                    source: Source::of(fact),
                    is_used: used.is_some_and(|u| std::ptr::eq(u, fact)),
                }
            })
            .collect();
        out.sort_by_key(|s| !s.is_used);
        out
    }

    fn used(&self, net: NetId) -> Option<Statement> {
        self.statements(net).into_iter().find(|s| s.is_used)
    }

    /// The level that a signal's name states (`DATA_5V`)
    fn level(&self, net: NetId) -> Option<Statement> {
        let fact = self.circuit.analyses.power.levels.get(&net)?;
        Some(Statement {
            span: Span {
                min: fact.value,
                nominal: fact.value,
                max: fact.value,
            },
            by: "the net's name, as the level of the signal",
            item: None,
            source: Source::of(fact),
            is_used: true,
        })
    }

    /// The net of a board whose name gives a joined net its voltage; `None` for a net of one board
    fn naming_member(&self, net: NetId) -> Option<Named> {
        let members = self.circuit.members(net);
        if members.len() < 2 {
            return None;
        }
        let name = &self.circuit.on().net(net).name;
        let (given, volts) = *named_voltages(name, false).first()?;
        let (board, own) = members.iter().find(|(board, own)| {
            let own = &self.selected.snapshot.design.board(*board).net(*own).name;
            name_voltage(own, false) == Some(volts) && given.ends_with(own.trim_start_matches('/'))
        })?;
        let item = self.selected.snapshot.item(Subject::Net(*board, *own))?;
        Some(Named {
            item,
            name: given.to_owned(),
        })
    }

    /// What states the voltage of `net`, and the item it is read from
    fn by(&self, net: NetId, by: VoltageBy) -> (&'static str, Option<Named>) {
        let board = self.circuit.on();
        let part = |id| {
            let item = self.item(Subject::Part(self.circuit.board, id))?;
            let name = board.part(id).designator.clone();
            Some(Named { item, name })
        };
        match by {
            VoltageBy::Project => ("the project file", None),
            VoltageBy::Name => ("the net's name", self.naming_member(net)),
            VoltageBy::FixedOutput(id) => ("the output of", part(id)),
            VoltageBy::Divider(id) => ("the feedback divider of", part(id)),
            VoltageBy::Passed(net) => {
                let item = self.item(Subject::Net(self.circuit.board, net));
                let name = board.net(net).name.clone();
                ("the rail", item.map(|item| Named { item, name }))
            }
        }
    }

    fn part_more(&self, subject: Subject) -> Option<PartMore> {
        let Subject::Part(on, own) = subject else {
            return None;
        };
        let id = self.circuit.part(on, own)?;
        let view = self.circuit.view();
        let board = self.circuit.on();
        let source = |field: &str| view.field_fact(id, field).map(Source::of);
        let codes = mpn_entries(view, id).into_iter().map(|entry| OrderCode {
            code: entry.mpn.to_owned(),
            maker: entry.maker.map(|(_, name)| name.to_owned()),
            source: source(entry.field),
        });
        let fields = board.part(id).fields.iter().filter_map(|field| {
            let fact = view.field_fact(id, &field.name)?;
            Some(FieldFact {
                name: field.name.clone(),
                value: fact.value.clone(),
                source: Source::of(fact),
            })
        });
        let volts = board.part(id).pins.iter().filter_map(|pin| {
            let item = self.item(Subject::Pin(self.circuit.board, *pin))?;
            Some((item, self.used(board.pin(*pin).net?)?))
        });
        Some(PartMore {
            class_from: Some(Source::of(self.circuit.analyses.classes.fact(id))),
            order_codes: codes.collect(),
            fields: fields.collect(),
            volts: volts.collect(),
        })
    }
}
