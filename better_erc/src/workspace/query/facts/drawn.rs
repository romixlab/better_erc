//! What a drawn thing says beyond its text: the nets of a bus, the other places of a label, what a text names.

use super::mention::web_links;
use super::sheet::{PageFacts, SheetPinFacts};
use crate::workspace::query::sheets::drawing_of;
use crate::workspace::query::{DrawnDetail, Named, Selected, Selection};
use crate::workspace::{DrawnAt, Item, ItemRef};
use erc_model::bus::Bus;
use erc_model::geometry::{Colour, DrawnWire, Segment, SheetGeometry, Stroke};
use erc_model::{Board, BoardId, Label, LabelKind, NetId, Pt, SheetId, Subject};
use std::collections::{BTreeSet, HashMap};

/// What is known of a drawn thing beside its [`DrawnDetail`]; only what its kind has is there
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawnFacts {
    /// Of a wire, a bus, a bus entry and a graphic
    pub line: Option<LineFacts>,
    /// Of a bus, a bus entry, and a label or sheet pin that names a bus
    pub bus: Option<BusFacts>,
    /// Of a label, a power symbol and a sheet pin
    pub label: Option<LabelFacts>,
    pub sheet_pin: Option<SheetPinFacts>,
    /// The pin a no-connect flag is on
    pub no_connect: Option<Named>,
    /// Of the title block
    pub page: Option<PageFacts>,
    /// The parts, pins and nets that a text names
    pub mentions: Vec<Named>,
    /// The http and https addresses in it
    pub links: Vec<String>,
}

/// How a line or a shape is drawn
#[derive(Clone, Debug, PartialEq)]
pub struct LineFacts {
    /// `wire`, `rectangle`, `circle`
    pub shape: String,
    /// From end to end of a straight line, nanometres
    pub length: Option<f64>,
    /// Width and height of a shape, nanometres
    pub size: Option<(i64, i64)>,
    pub stroke: Stroke,
    pub fill: Option<Colour>,
}

impl LineFacts {
    fn of(shape: &str, wire: &DrawnWire) -> LineFacts {
        let (x, y) = (wire.b.x - wire.a.x, wire.b.y - wire.a.y);
        LineFacts {
            shape: shape.to_owned(),
            length: Some((x as f64).hypot(y as f64)),
            size: None,
            stroke: wire.stroke.clone(),
            fill: None,
        }
    }
}

/// The nets a bus carries
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BusFacts {
    /// The labels and sheet pins that name it (`D[0..7]`), each once
    pub names: Vec<String>,
    /// The aliases in those names with what they stand for
    pub aliases: Vec<(String, Vec<String>)>,
    pub members: Vec<BusMember>,
}

/// A line of a bus
#[derive(Clone, Debug, PartialEq)]
pub struct BusMember {
    /// `D3`
    pub name: String,
    /// `None` for a name that no net has
    pub net: Option<Named>,
}

/// A label with the other places of its name
#[derive(Clone, Debug, PartialEq)]
pub struct LabelFacts {
    pub kind: LabelKind,
    /// `input`, `output`, `bidirectional`, `tri_state`, `passive`
    pub shape: Option<String>,
    /// It is attached to nothing
    pub is_dangling: bool,
    pub places: Vec<LabelPlace>,
}

/// Another label of the same name
#[derive(Clone, Debug, PartialEq)]
pub struct LabelPlace {
    /// The sheet it is on, with its board when that is another one
    pub sheet: Named,
    pub kind: LabelKind,
    /// The label itself, to select it; `None` for a source without drawings
    pub drawn: Option<ItemRef>,
    /// Its net, when that is another one than the first label's
    pub other_net: Option<Named>,
}

impl Selection {
    /// What a drawn thing says; `None` where [`Selection::drawn`] has none
    pub fn drawn_facts(&self, detail: &DrawnDetail) -> Option<DrawnFacts> {
        let (selected, Subject::Sheet(board, id)) = self.sheet_of_drawn(&detail.item)? else {
            return None;
        };
        let on = OnSheet::of(selected, (board, id))?;
        let mut out = DrawnFacts::default();
        match detail.at {
            DrawnAt::Junction(_) => {}
            DrawnAt::Wire(i) => out.line = Some(LineFacts::of("wire", &on.g.wires[i])),
            DrawnAt::Bus(i) => {
                let bus = &on.g.buses[i];
                out.line = Some(LineFacts::of("bus", bus));
                out.bus = Some(on.bus(bus.segment(), &[]));
            }
            DrawnAt::BusEntry(i) => {
                let entry = &on.g.bus_entries[i];
                out.line = Some(LineFacts::of("bus entry", entry));
                out.bus = Some(on.bus(entry.segment(), &[]));
            }
            DrawnAt::Graphic(i) => {
                let graphic = &on.g.graphics[i];
                out.line = Some(LineFacts {
                    shape: graphic.kind.clone(),
                    length: None,
                    size: Some((graphic.bbox.width(), graphic.bbox.height())),
                    stroke: graphic.stroke.clone(),
                    fill: graphic.fill,
                });
            }
            DrawnAt::NoConnect(i) => {
                let at = on.g.no_connects[i];
                let mut flags = on.b.no_connects.iter();
                let flag = flags.find(|n| n.sheet == on.id && n.at == at);
                out.no_connect = flag.and_then(|n| n.pin).map(|pin| {
                    let of = &on.b.part(on.b.pin(pin).part).designator;
                    let name = format!("{of}.{}", on.b.pin(pin).number);
                    selected.item_named(Subject::Pin(on.board, pin), &name)
                });
            }
            DrawnAt::Label(i) => {
                let label = &on.g.labels[i];
                out.bus = on.bus_named(&label.text.text, label.at);
                out.label = on.label(detail.at);
            }
            DrawnAt::Power(_) => out.label = on.label(detail.at),
            DrawnAt::SheetPin { sheet, pin } => {
                let of = &on.g.sheets[sheet];
                let pin = &of.pins[pin];
                out.bus = on.bus_named(&pin.name, pin.at);
                out.label = on.label(detail.at);
                let child = detail.of.as_ref();
                let child = child.and_then(|of| selected.snapshot.resolve(&of.item));
                let net = on.label_at(detail.at).and_then(|l| l.net);
                if let Some(Subject::Sheet(_, child)) = child {
                    let shape = Some(pin.shape.clone()).filter(|s| !s.is_empty());
                    out.sheet_pin =
                        Some(selected.sheet_pin((on.board, child), (&pin.name, shape), net));
                }
            }
            DrawnAt::Title => out.page = PageFacts::of(on.b, on.id),
            DrawnAt::Field { .. }
            | DrawnAt::SheetField { .. }
            | DrawnAt::Text(_)
            | DrawnAt::TextBox(_)
            | DrawnAt::Cell { .. } => {
                out.links = web_links(&detail.text);
                out.mentions = selected.mentions((on.board, on.id), &detail.text);
                // A reference names its own part, which the panel shows already
                let own = detail.of.as_ref().map(|of| &of.item);
                out.mentions.retain(|m| Some(&m.item) != own);
            }
        }
        Some(out)
    }
}

/// A sheet with its drawing and its board
struct OnSheet<'a> {
    selected: &'a Selected,
    b: &'a Board,
    g: &'a SheetGeometry,
    board: BoardId,
    id: SheetId,
}

/// The connection point of a label, a power symbol or a sheet pin
fn is_label_at(g: &SheetGeometry, at: DrawnAt, label: &Label) -> bool {
    let Some(point) = label.at else {
        return false;
    };
    match at {
        DrawnAt::Label(i) => g.labels[i].at == point && g.labels[i].text.text == label.text,
        DrawnAt::Power(i) => {
            let symbol = &g.symbols[i];
            label.kind.is_power()
                && (symbol.at == point || symbol.pins.iter().any(|p| p.at == point))
        }
        DrawnAt::SheetPin { sheet, pin } => {
            let pin = &g.sheets[sheet].pins[pin];
            label.kind == LabelKind::SheetPin && pin.at == point && pin.name == label.text
        }
        _ => false,
    }
}

/// Everything of a sheet that is a label of the design
fn drawn_labels(g: &SheetGeometry) -> impl Iterator<Item = DrawnAt> {
    let labels = (0..g.labels.len()).map(DrawnAt::Label);
    let symbols = g.symbols.iter().enumerate();
    let power = symbols
        .filter(|(_, s)| s.power)
        .map(|(i, _)| DrawnAt::Power(i));
    let sheets = g.sheets.iter().enumerate();
    let pins = sheets
        .flat_map(|(sheet, s)| (0..s.pins.len()).map(move |pin| DrawnAt::SheetPin { sheet, pin }));
    labels.chain(power).chain(pins)
}

/// Whether two lines meet: an end of one is on the other
fn meet(a: &Segment, b: &Segment) -> bool {
    a.contains(b.a) || a.contains(b.b) || b.contains(a.a) || b.contains(a.b)
}

impl<'a> OnSheet<'a> {
    fn of(selected: &'a Selected, (board, id): (BoardId, SheetId)) -> Option<OnSheet<'a>> {
        let b = selected.snapshot.design.board(board);
        Some(OnSheet {
            selected,
            b,
            g: &b.geometry.as_ref()?.sheets[drawing_of(b, id)?],
            board,
            id,
        })
    }

    fn net(&self, net: NetId) -> Named {
        let subject = Subject::Net(self.board, net);
        self.selected.item_named(subject, &self.b.net(net).name)
    }

    /// The label of the design behind a drawn one
    fn label_at(&self, at: DrawnAt) -> Option<&'a Label> {
        let mut here = self.b.labels.iter().filter(|l| l.sheet == self.id);
        here.find(|l| is_label_at(self.g, at, l))
    }

    fn label(&self, at: DrawnAt) -> Option<LabelFacts> {
        let own = self.label_at(at)?;
        let snapshot = &self.selected.snapshot;
        let circuit = snapshot.circuit(self.board);
        // The nets of linked boards are one where the circuit joins them
        let members = own.net.and_then(|net| {
            let circuit = circuit?;
            Some(circuit.members(circuit.net(self.board, net)?))
        });
        let mut places = Vec::new();
        for board in &self.selected.boards {
            let b = snapshot.design.board(*board);
            let same = b.labels.iter().filter(|l| {
                l.text == own.text && l.kind != LabelKind::Directive && !std::ptr::eq(*l, own)
            });
            for label in same {
                let mut sheet = self.selected.sheet_named((*board, label.sheet));
                if *board != self.board && sheet.name != b.name {
                    sheet.name = format!("{} / {}", b.name, sheet.name);
                }
                let is_same = label.net.is_some_and(|net| {
                    let is_own = *board == self.board && own.net == Some(net);
                    is_own || members.is_some_and(|m| m.contains(&(*board, net)))
                });
                let other = label.net.filter(|_| !is_same);
                places.push(LabelPlace {
                    drawn: drawn_label(&sheet.item, b, label),
                    sheet,
                    kind: label.kind,
                    other_net: other.map(|net| {
                        let subject = Subject::Net(*board, net);
                        self.selected.item_named(subject, &b.net(net).name)
                    }),
                });
            }
        }
        Some(LabelFacts {
            kind: own.kind,
            shape: own.shape.clone(),
            is_dangling: own.dangling,
            places,
        })
    }

    /// The bus that a label or a sheet pin names; `None` for one that names a net
    fn bus_named(&self, name: &str, at: Pt) -> Option<BusFacts> {
        Bus::parse(name)?;
        Some(self.bus(Segment::new(at, at), &[name]))
    }

    /// The bus that `line` touches, with the lines of all that name it
    fn bus(&self, line: Segment, names: &[&str]) -> BusFacts {
        let segments: Vec<Segment> = self.g.buses.iter().map(DrawnWire::segment).collect();
        let mut group = vec![line];
        let mut left: BTreeSet<usize> = (0..segments.len()).collect();
        let mut next = 0;
        while let Some(line) = group.get(next).copied() {
            let touching = left.iter().filter(|i| meet(&line, &segments[**i]));
            let touching: Vec<usize> = touching.copied().collect();
            for i in touching {
                left.remove(&i);
                group.push(segments[i]);
            }
            next += 1;
        }
        let is_on = |at: Pt| group.iter().any(|s| s.contains(at));
        let labels = self.g.labels.iter().filter(|l| is_on(l.at));
        let labels = labels.map(|l| l.text.text.as_str());
        let pins = self.g.sheets.iter().flat_map(|s| &s.pins);
        let pins = pins.filter(|p| is_on(p.at)).map(|p| p.name.as_str());
        let mut out = BusFacts::default();
        let aliases: HashMap<String, Vec<String>> = self.g.bus_aliases.iter().cloned().collect();
        let own = self.b.labels.iter().filter(|l| l.sheet == self.id);
        let own = own.filter(|l| l.kind == LabelKind::SheetPin && l.at.is_some_and(is_on));
        let inside: Vec<(SheetId, Bus)> = own
            .filter_map(|l| Some((l.child?, Bus::parse(&l.text)?.with_aliases(&aliases))))
            .collect();
        for name in names.iter().copied().chain(labels).chain(pins) {
            let Some(bus) = Bus::parse(name) else {
                continue;
            };
            if out.names.iter().any(|n| n == name) {
                continue;
            }
            out.names.push(name.to_owned());
            let used = self.g.bus_aliases.iter();
            let used = used.filter(|(alias, _)| names_alias(name, alias));
            for alias in used {
                if !out.aliases.contains(alias) {
                    out.aliases.push(alias.clone());
                }
            }
            let bus = bus.with_aliases(&aliases);
            for (nth, member) in bus.member_names().into_iter().enumerate() {
                if !out.members.iter().any(|m| m.name == member) {
                    let here = self.member_net(&member);
                    let net = here.or_else(|| self.net_inside(&inside, (&bus, nth), &member));
                    out.members.push(BusMember {
                        net: net.map(|net| self.net(net)),
                        name: member,
                    });
                }
            }
        }
        out
    }

    /// The net of a line of `bus` that only the sheets its pins lead to name. KiCad joins the lines of vectors by
    /// their place and those of groups by name.
    fn net_inside(
        &self,
        inside: &[(SheetId, Bus)],
        (bus, nth): (&Bus, usize),
        member: &str,
    ) -> Option<NetId> {
        inside.iter().find_map(|(sheet, pin)| {
            let mut names = pin.member_names().into_iter();
            let name = match (bus, pin) {
                (Bus::Vector { .. }, Bus::Vector { .. }) => names.nth(nth),
                _ => names.find(|name| name == member),
            }?;
            let mut labels = self.b.labels.iter().filter(|l| l.sheet == *sheet);
            labels.find_map(|l| l.net.filter(|_| l.text == name))
        })
    }

    /// The net a member of a bus is here: that of a label with its name on this sheet, else the net KiCad names so
    fn member_net(&self, member: &str) -> Option<NetId> {
        let mut here = self.b.labels.iter().filter(|l| l.sheet == self.id);
        let by_label = here.find_map(|l| l.net.filter(|_| l.text == member));
        by_label.or_else(|| {
            let local = format!("{}{member}", self.b.sheet_path(self.id));
            let named = |name: &str| self.b.nets.iter().position(|n| n.name == name);
            let at = named(&local).or_else(|| named(member))?;
            Some(NetId::from_index(at))
        })
    }
}

/// Whether a bus label has an alias among its members (`{USB CTRL}` has `USB`)
fn names_alias(label: &str, alias: &str) -> bool {
    let inside = label
        .split_once('{')
        .map(|(_, rest)| rest.trim_end_matches('}'));
    inside.is_some_and(|members| members.split_whitespace().any(|m| m == alias))
}

/// The drawn thing of a label of the design
fn drawn_label(sheet: &ItemRef, b: &Board, label: &Label) -> Option<ItemRef> {
    let Item::Sheet(place) = &sheet.item else {
        return None;
    };
    let g = &b.geometry.as_ref()?.sheets[drawing_of(b, label.sheet)?];
    let at = drawn_labels(g).find(|at| is_label_at(g, *at, label))?;
    Some(ItemRef {
        item: Item::Drawn {
            sheet: place.clone(),
            drawn: at.name(g),
        },
        ..sheet.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alias_is_a_whole_member() {
        assert!(names_alias("{USB CTRL}", "USB"));
        assert!(names_alias("PORT{USB}", "USB"));
        assert!(!names_alias("{USB2}", "USB"));
        assert!(!names_alias("USB[0..3]", "USB"));
    }
}
