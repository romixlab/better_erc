//! The marks of what else decides a connection: no-connect flags, junctions, the pins of sheet symbols, net classes.

use super::drawn::{Drawn, End, Ends};
use super::links::Links;
use super::model::{Both, around, at_pin, connected, plain};
use super::{Change, Kind, Place, SheetMarks};
use better_erc::analysis::scene::Tie;
use better_erc::model::geometry::{DrawnLabel, DrawnSheet, DrawnSheetPin, DrawnWire, Rect, Text};
use better_erc::model::{Fact, LabelKind, NetId, Provenance, Pt};
use std::collections::BTreeMap;

/// Half the box of the mark around a no-connect flag or a junction, nanometres
const AT_POINT: i64 = 700_000;

/// A no-connect flag with the pins it is on, directly or through a wire
struct Flag {
    at: Pt,
    pins: Ends,
    name: String,
}

impl Both<'_> {
    /// The no-connect flags that are new or gone. A flag is the same while it is on the same pin.
    pub(super) fn flags(&self, now: &Drawn<'_>, was: Option<&Drawn<'_>>, marks: &mut SheetMarks) {
        let new = self.flags_of(now);
        let old = was.map(|was| self.flags_of(was)).unwrap_or_default();
        let links = paired(&old, &new);
        let place = |flag: &Flag| [Place::Around(around(flag.at, AT_POINT))];
        for (flag, _) in new.iter().zip(&links.was).filter(|(_, was)| was.is_none()) {
            let change = plain(Kind::New, flag.name.clone(), place(flag));
            marks.changes.push(change);
        }
        for (flag, _) in old.iter().zip(&links.now).filter(|(_, now)| now.is_none()) {
            let change = plain(Kind::Gone, flag.name.clone(), place(flag));
            marks.changes.push(change);
            marks.gone.no_connects.push(flag.at);
        }
    }

    fn flags_of(&self, on: &Drawn<'_>) -> Vec<Flag> {
        let flag = |at: &Pt| {
            let tie = on.tie_at(*at);
            let ends = tie.map(|tie| on.ends(tie, (&self.parts, &self.sheets)));
            let mut pins = ends.unwrap_or_default();
            pins.retain(|end| matches!(end, End::Pin(..) | End::SheetPin(..)));
            let names = tie.map(|tie| pin_names(on, tie)).unwrap_or_default();
            Flag {
                at: *at,
                pins,
                name: match names.is_empty() {
                    true => "no-connect flag on no pin".to_owned(),
                    false => format!("no-connect flag on {}", names.join(", ")),
                },
            }
        };
        on.geometry.no_connects.iter().map(flag).collect()
    }

    /// The junctions that join what was apart, and the gone ones that joined what is apart now. Where a marked wire or
    /// bus of the same kind ends or runs, its own mark says so. It is asked after those have their marks.
    pub(super) fn junctions(&self, now: &Drawn<'_>, was: &Drawn<'_>, marks: &mut SheetMarks) {
        for (at, name) in self.other_junctions(now, was, (Kind::New, &*marks)) {
            let place = [Place::Around(around(at, AT_POINT))];
            marks.changes.push(plain(Kind::New, name, place));
        }
        for (at, name) in self.other_junctions(was, now, (Kind::Gone, &*marks)) {
            let place = [Place::Around(around(at, AT_POINT))];
            marks.changes.push(plain(Kind::Gone, name, place));
            marks.gone.junctions.push(at);
        }
    }

    fn other_junctions(
        &self,
        on: &Drawn<'_>,
        other: &Drawn<'_>,
        (kind, marks): (Kind, &SheetMarks),
    ) -> Vec<(Pt, String)> {
        let known = self.all_ends(Some(other));
        let marked = marks.changes.iter().filter(|c| c.kind == kind);
        let marked: Vec<Place> = marked.flat_map(|c| &c.places).copied().collect();
        let is_marked = |at: Pt| {
            let mut places = marked.iter();
            places.any(|p| matches!(p, Place::Along(line) if line.contains(at)))
        };
        let junctions = on.geometry.junctions.iter().copied();
        let own = junctions.filter(|at| !other.geometry.junctions.contains(at) && !is_marked(*at));
        own.filter_map(|at| {
            if self.is_other_bus(on, other, at) {
                return Some((at, "junction on a bus".to_owned()));
            }
            let mut wires = on.geometry.wires.iter().map(DrawnWire::segment);
            let tie = wires.any(|w| w.contains(at)).then(|| on.tie_at(at))??;
            let name = match on.net(tie) {
                Some(net) => format!("junction on {}", on.board.net(net).name),
                None => "junction".to_owned(),
            };
            self.is_other(on, tie, &known).then_some((at, name))
        })
        .collect()
    }

    /// The pins of a sheet symbol that are new, gone, or have another name, type or net
    pub(super) fn sheet_pins(
        &self,
        (now, symbol): (&Drawn<'_>, &DrawnSheet),
        (was, old): (&Drawn<'_>, &DrawnSheet),
        marks: &mut SheetMarks,
    ) {
        let from = |s: &DrawnSheet, p: &DrawnSheetPin| {
            let corner = s.rect.min;
            Pt::new(p.at.x - corner.x, p.at.y - corner.y)
        };
        let mut links = Links::new(old.pins.len(), symbol.pins.len());
        links.pair_each(|i| Some(&old.pins[i].name), |i| Some(&symbol.pins[i].name));
        // One with another name in the same place of the box
        links.pair_each(
            |i| Some(from(old, &old.pins[i])),
            |i| Some(from(symbol, &symbol.pins[i])),
        );
        let name = |pin: &DrawnSheetPin| format!("pin {} of sheet {}", pin.name, symbol.name);
        for (pin, old_pin) in symbol.pins.iter().zip(&links.was) {
            let place = [Place::Around(pin.text.bbox)];
            let Some(old_pin) = old_pin.map(|i| &old.pins[i]) else {
                marks.changes.push(plain(Kind::New, name(pin), place));
                continue;
            };
            let said = [
                ("Name", &old_pin.name, &pin.name),
                ("Type", &old_pin.shape, &pin.shape),
            ];
            let said = said.into_iter().filter(|(_, from, to)| from != to);
            let said = said.map(|(what, from, to)| format!("{what}: {from} to {to}"));
            let nets = (was.net_at(old_pin.at), now.net_at(pin.at));
            let net = self.net_change(nets).map(|nets| format!("Net: {nets}"));
            let what: Vec<String> = said.chain(net).collect();
            if !what.is_empty() {
                marks.changes.push(Change {
                    what,
                    ..plain(Kind::Changed, name(pin), place)
                });
            }
        }
        // They are shown where they were on the box, also when that moved
        let (corner, was) = (symbol.rect.min, old.rect.min);
        let by = Pt::new(corner.x - was.x, corner.y - was.y);
        for (pin, _) in old
            .pins
            .iter()
            .zip(&links.now)
            .filter(|(_, now)| now.is_none())
        {
            let label = as_label(pin, by);
            let place = [Place::Around(label.bbox)];
            marks.changes.push(plain(Kind::Gone, name(pin), place));
            marks.gone.labels.push(label);
        }
    }

    /// The nets with another net class, at all of each on the sheet
    pub(super) fn net_classes(&self, now: &Drawn<'_>, changes: &mut Vec<Change>) {
        let mut nets: BTreeMap<NetId, Vec<Place>> = BTreeMap::new();
        for tie in now.ties() {
            if let Some(net) = connected(self.now, now.net(tie)) {
                nets.entry(net).or_default().extend(places(now, tie));
            }
        }
        for (net, places) in nets {
            let Some(old) = self.nets.links.was[net.index()] else {
                continue;
            };
            let net = self.now.net(net);
            let old = self.was.nets[old].class.resolve();
            // Without the project file of one side its classes are unknown, not other ones
            let is_known = |(old, new): &(&Fact<String>, &Fact<String>)| {
                is_of_project(&old.source) == is_of_project(&new.source)
            };
            let classes = old.zip(net.class.resolve()).filter(is_known);
            let classes = classes.map(|(old, new)| (&old.value, &new.value));
            if let Some((old, new)) = classes.filter(|(old, new)| old != new) {
                changes.push(Change {
                    what: vec![format!("Net class: {old} to {new}")],
                    ..plain(Kind::Changed, format!("net {}", net.name), places)
                });
            }
        }
    }
}

fn is_of_project(source: &Provenance) -> bool {
    matches!(source, Provenance::KicadProject { .. })
}

/// The flags of two sheets that are on the same pin, and those on no pin, first at the same place
fn paired(old: &[Flag], new: &[Flag]) -> Links {
    let mut links = Links::new(old.len(), new.len());
    let pins = old.iter().enumerate();
    let pins = pins.flat_map(|(i, flag)| flag.pins.iter().map(move |pin| (pin, i)));
    let by_pin: BTreeMap<&End, usize> = pins.collect();
    for (i, flag) in new.iter().enumerate() {
        let mut same = flag.pins.iter().filter_map(|pin| by_pin.get(pin).copied());
        if let Some(was) = same.find(|was| links.now[*was].is_none()) {
            links.join(was, i);
        }
    }
    let loose = |flag: &Flag| flag.pins.is_empty().then_some(flag.at);
    links.pair_each(|i| loose(&old[i]), |i| loose(&new[i]));
    links.pair_each(
        |i| old[i].pins.is_empty().then_some(()),
        |i| new[i].pins.is_empty().then_some(()),
    );
    links
}

/// `U4.5`, `Clamp B.IN`
fn pin_names(on: &Drawn<'_>, tie: &Tie) -> Vec<String> {
    let of_parts = tie.pins.iter().filter_map(|p| {
        let part = &on.board.part(on.part(p.symbol)?).designator;
        let number = &on.geometry.symbols[p.symbol].pins[p.pin].number;
        Some(format!("{part}.{number}"))
    });
    let of_sheets = tie.sheet_pins.iter().map(|p| {
        let sheet = &on.geometry.sheets[p.sheet];
        format!("{}.{}", sheet.name, sheet.pins[p.pin].name)
    });
    of_parts.chain(of_sheets).collect()
}

/// A sheet pin without its sheet, moved: a hierarchical label looks the same
fn as_label(pin: &DrawnSheetPin, by: Pt) -> DrawnLabel {
    let moved = |p: Pt| Pt::new(p.x + by.x, p.y + by.y);
    let bbox = Rect::of(moved(pin.text.bbox.min), moved(pin.text.bbox.max));
    DrawnLabel {
        kind: LabelKind::Hierarchical,
        at: moved(pin.at),
        shape: Some(pin.shape.clone()),
        text: Text {
            at: moved(pin.text.at),
            bbox,
            ..pin.text.clone()
        },
        text_colour: pin.text_colour,
        bbox,
        runs: pin.side.opposite(),
        uuid: String::new(),
        line: None,
    }
}

/// Where a net shows at one tie: its wires, else its labels, else its pins
fn places(on: &Drawn<'_>, tie: &Tie) -> Vec<Place> {
    let g = on.geometry;
    let wires = tie
        .wires
        .iter()
        .map(|w| Place::Along(g.wires[*w].segment()));
    let labels = tie.labels.iter().map(|l| Place::Around(g.labels[*l].bbox));
    let sheet_pins = tie.sheet_pins.iter();
    let sheet_pins = sheet_pins.map(|p| Place::Around(g.sheets[p.sheet].pins[p.pin].text.bbox));
    let pins = tie
        .pins
        .iter()
        .map(|p| at_pin(&g.symbols[p.symbol].pins[p.pin]));
    match (tie.wires.is_empty(), tie.labels.is_empty()) {
        (false, _) => wires.collect(),
        (true, false) => labels.collect(),
        (true, true) => sheet_pins.chain(pins).collect(),
    }
}
