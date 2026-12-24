//! A sheet of one of the two designs: what is drawn, and the part, net and connections behind it.

use super::links::{Links, Side, is_real};
use better_erc::analysis::scene::{PinRef, Scene, SheetPinRef, Tie};
use better_erc::model::geometry::{DrawnSheet, DrawnWire, Segment, SheetGeometry};
use better_erc::model::{Board, LabelKind, NetId, PartId, PinId, Pt, SheetId};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Drawn<'a> {
    pub(super) board: &'a Board,
    pub(super) sheet: SheetId,
    pub(super) geometry: &'a SheetGeometry,
    pub(super) side: Side,
    ties: Vec<Tie>,
    parts: BTreeMap<&'a str, PartId>,
    nets_at: BTreeMap<Pt, NetId>,
}

/// Something that wires, pins and labels join
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum End {
    /// A pin of a part of the open design, else of one that only the older has
    Pin(Side, usize, String),
    Power(String),
    Label(LabelKind, String),
    /// By the sheet of the open design, else of one that only the older has
    SheetPin(Option<(Side, usize)>, String),
    /// A bus entry, by what the wire on it joins
    Entry(BTreeSet<Self>),
}

/// All that one tie joins
pub(super) type Ends = BTreeSet<End>;

/// Bus lines that are joined, with what they join
pub(super) struct Bus {
    /// By index into the geometry's buses
    pub(super) lines: Vec<usize>,
    pub(super) ends: Ends,
}

impl<'a> Drawn<'a> {
    /// `None` for a sheet without a drawing
    pub(super) fn new(board: &'a Board, sheet: SheetId, side: Side) -> Option<Self> {
        let file = &board.sheet(sheet).file;
        let drawings = &board.geometry.as_ref()?.sheets;
        let geometry = drawings.iter().find(|d| d.file == *file)?;
        let placed = board.parts.iter().enumerate().flat_map(|(i, part)| {
            let here = part.units.iter().filter(move |u| u.sheet == sheet);
            here.map(move |u| (u.uuid.as_str(), PartId::from_index(i)))
        });
        let labels = board.labels.iter().filter(|l| l.sheet == sheet);
        Some(Self {
            board,
            sheet,
            geometry,
            side,
            ties: Scene::of(board, geometry).ties,
            parts: placed.collect(),
            nets_at: labels.filter_map(|l| Some((l.at?, l.net?))).collect(),
        })
    }

    /// The part of a symbol; `None` for a power symbol and for one that is no part
    pub(super) fn part(&self, symbol: usize) -> Option<PartId> {
        let part = self
            .parts
            .get(self.geometry.symbols[symbol].uuid.as_str())?;
        is_real(self.board, part.index()).then_some(*part)
    }

    /// The symbols of each part on the sheet, in the order of the parts
    pub(super) fn symbols(&self) -> BTreeMap<PartId, Vec<usize>> {
        let mut parts: BTreeMap<PartId, Vec<usize>> = BTreeMap::new();
        for symbol in 0..self.geometry.symbols.len() {
            if let Some(part) = self.part(symbol) {
                parts.entry(part).or_default().push(symbol);
            }
        }
        parts
    }

    /// The design's pins behind a drawn one: several for a stacked pin
    pub(super) fn pins(&self, at: PinRef) -> Vec<PinId> {
        let Some(part) = self.part(at.symbol) else {
            return Vec::new();
        };
        let numbers = self.geometry.symbols[at.symbol].pins[at.pin].numbers();
        let pins = numbers
            .iter()
            .flat_map(|n| self.board.pins_by_number(part, n));
        pins.collect()
    }

    /// The net of what is joined, as the design has it
    pub(super) fn net(&self, tie: &Tie) -> Option<NetId> {
        let g = self.geometry;
        let mut by_pin = tie.pins.iter().flat_map(|p| self.pins(*p));
        let at_labels = tie.labels.iter().map(|l| g.labels[*l].at);
        let at_sheet_pins = tie.sheet_pins.iter();
        let at_sheet_pins = at_sheet_pins.map(|p| g.sheets[p.sheet].pins[p.pin].at);
        let at_pins = tie.pins.iter().map(|p| g.symbols[p.symbol].pins[p.pin].at);
        let mut named = at_labels.chain(at_sheet_pins).chain(at_pins);
        by_pin
            .find_map(|p| self.board.pin(p).net)
            .or_else(|| named.find_map(|at| self.nets_at.get(&at).copied()))
    }

    /// What is joined, in names that both designs share
    pub(super) fn ends(&self, tie: &Tie, (parts, sheets): (&Links, &Links)) -> Ends {
        let g = self.geometry;
        let pin = |p: &PinRef| {
            let symbol = &g.symbols[p.symbol];
            let number = symbol.pins[p.pin].number.clone();
            match (self.part(p.symbol), self.side) {
                (Some(part), Side::Now) => Some(End::Pin(Side::Now, part.index(), number)),
                (Some(part), Side::Was) => Some(match parts.now[part.index()] {
                    Some(now) => End::Pin(Side::Now, now, number),
                    None => End::Pin(Side::Was, part.index(), number),
                }),
                (None, _) => symbol.power.then(|| End::Power(symbol.value.clone())),
            }
        };
        let label = |l: &usize| {
            let label = &g.labels[*l];
            End::Label(label.kind, label.text.text.clone())
        };
        let sheet_pins = tie.sheet_pins.iter();
        let sheet_pins = sheet_pins.map(|p| self.sheet_pin(*p, sheets));
        let pins = tie.pins.iter().filter_map(pin);
        pins.chain(tie.labels.iter().map(label))
            .chain(sheet_pins)
            .collect()
    }

    fn sheet_pin(&self, at: SheetPinRef, sheets: &Links) -> End {
        let symbol = &self.geometry.sheets[at.sheet];
        let child = self.child(symbol).map(|child| match self.side {
            Side::Now => (Side::Now, child.index()),
            Side::Was => match sheets.now[child.index()] {
                Some(now) => (Side::Now, now),
                None => (Side::Was, child.index()),
            },
        });
        End::SheetPin(child, symbol.pins[at.pin].name.clone())
    }

    /// What is joined at a place, by a wire, a pin, a label or a sheet pin there
    pub(super) fn tie_at(&self, at: Pt) -> Option<&Tie> {
        let g = self.geometry;
        self.ties.iter().find(|tie| {
            let mut wires = tie.wires.iter().map(|w| g.wires[*w].segment());
            let mut pins = tie.pins.iter().map(|p| g.symbols[p.symbol].pins[p.pin].at);
            let mut labels = tie.labels.iter().map(|l| g.labels[*l].at);
            let sheet_pins = tie.sheet_pins.iter();
            let mut sheet_pins = sheet_pins.map(|p| g.sheets[p.sheet].pins[p.pin].at);
            wires.any(|w| w.contains(at))
                || pins.any(|p| p == at)
                || labels.any(|l| l == at)
                || sheet_pins.any(|p| p == at)
        })
    }

    /// The net that the design has at a label or a sheet pin
    pub(super) fn net_at(&self, at: Pt) -> Option<NetId> {
        self.nets_at.get(&at).copied()
    }

    /// The buses: lines whose ends meet, or that a junction, a label or a sheet pin joins
    pub(super) fn buses(&self, (parts, sheets): (&Links, &Links)) -> Vec<Bus> {
        let g = self.geometry;
        let lines: Vec<Segment> = g.buses.iter().map(DrawnWire::segment).collect();
        let mut group: Vec<usize> = (0..lines.len()).collect();
        let mut join = |is_on: &dyn Fn(&Segment) -> bool| {
            let mut on = (0..lines.len()).filter(|i| is_on(&lines[*i]));
            let Some(first) = on.next() else { return };
            for other in on {
                let (to, from) = (group[first], group[other]);
                for g in group.iter_mut().filter(|g| **g == from) {
                    *g = to;
                }
            }
        };
        for end in lines.iter().flat_map(|l| [l.a, l.b]) {
            join(&|l| l.a == end || l.b == end);
        }
        let sheet_pins = g.sheets.iter().enumerate();
        let sheet_pins = sheet_pins.flat_map(|(sheet, s)| {
            let pins = s.pins.iter().enumerate();
            pins.map(move |(pin, p)| (SheetPinRef { sheet, pin }, p.at))
        });
        let sheet_pins: Vec<(SheetPinRef, Pt)> = sheet_pins.collect();
        let at_labels = g.labels.iter().map(|l| l.at);
        let at_sheet_pins = sheet_pins.iter().map(|(_, at)| *at);
        for at in at_labels.chain(at_sheet_pins).chain(g.junctions.clone()) {
            join(&|l| l.contains(at));
        }
        let mut buses: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (line, group) in group.iter().enumerate() {
            buses.entry(*group).or_default().push(line);
        }
        let bus = |own: Vec<usize>| {
            let is_on = |at: Pt| own.iter().any(|l| lines[*l].contains(at));
            let labels = g.labels.iter().filter(|l| is_on(l.at));
            let labels = labels.map(|l| End::Label(l.kind, l.text.text.clone()));
            let pins = sheet_pins.iter().filter(|(_, at)| is_on(*at));
            let pins = pins.map(|(pin, _)| self.sheet_pin(*pin, sheets));
            let entries = g.bus_entries.iter();
            let entries = entries.filter(|e| is_on(e.a) || is_on(e.b)).map(|e| {
                let tie = [e.a, e.b].into_iter().find_map(|at| self.tie_at(at));
                End::Entry(
                    tie.map(|t| self.ends(t, (parts, sheets)))
                        .unwrap_or_default(),
                )
            });
            let ends = labels.chain(pins).chain(entries).collect();
            Bus { lines: own, ends }
        };
        buses.into_values().map(bus).collect()
    }

    /// Everything that is joined on the sheet
    pub(super) fn ties(&self) -> &[Tie] {
        &self.ties
    }

    /// The sheet that a sheet symbol stands for
    pub(super) fn child(&self, symbol: &DrawnSheet) -> Option<SheetId> {
        let inside = || {
            let sheets = self.board.sheets.iter().enumerate();
            sheets.filter(move |(_, s)| s.parent == Some(self.sheet))
        };
        let by_uuid = inside().find(|(_, s)| {
            let last = s.uuid_path.rsplit('/').next();
            !symbol.uuid.is_empty() && last == Some(symbol.uuid.as_str())
        });
        let found = by_uuid.or_else(|| inside().find(|(_, s)| s.name == symbol.name));
        found.map(|(i, _)| SheetId::from_index(i))
    }

    /// The file of a sheet symbol whose sheet was not read: what is on it is unknown, not gone
    pub(super) fn unread(&self) -> Option<&'a str> {
        let mut symbols = self.geometry.sheets.iter();
        let unread = symbols.find(|s| self.child(s).is_none())?;
        Some(match unread.file.as_str() {
            "" => unread.name.as_str(),
            file => file,
        })
    }
}

/// The pieces of a line that none of `others` lies on
pub(super) fn uncovered(line: Segment, others: impl IntoIterator<Item = Segment>) -> Vec<Segment> {
    if line.is_empty() {
        return Vec::new();
    }
    // Along the longer side, so that a place on the line has one number
    let is_flat = (line.b.x - line.a.x).abs() >= (line.b.y - line.a.y).abs();
    let along = |p: Pt| if is_flat { p.x } else { p.y };
    let (first, last) = match along(line.a) <= along(line.b) {
        true => (line.a, line.b),
        false => (line.b, line.a),
    };
    let mut covered: Vec<(i64, i64)> = others
        .into_iter()
        .filter(|o| !o.is_empty() && is_on(first, last, o.a) && is_on(first, last, o.b))
        .map(|o| (along(o.a).min(along(o.b)), along(o.a).max(along(o.b))))
        .collect();
    covered.sort_unstable();
    let place = |at: i64| {
        let part = |from: i64, to: i64| {
            let run = i128::from(at - along(first)) * i128::from(to - from);
            let whole = i128::from(along(last) - along(first));
            from + i64::try_from(run / whole).expect("a part of a line is no longer than the line")
        };
        Pt::new(part(first.x, last.x), part(first.y, last.y))
    };
    let mut pieces = Vec::new();
    let mut from = along(first);
    let end = along(last);
    for (start, stop) in covered {
        if start.min(end) > from {
            pieces.push(Segment::new(place(from), place(start.min(end))));
        }
        from = from.max(stop);
    }
    if from < end {
        pieces.push(Segment::new(place(from), last));
    }
    pieces
}

/// Whether a point is on the endless line through two others
fn is_on(a: Pt, b: Pt, p: Pt) -> bool {
    let way = |from: i64, to: i64| i128::from(to - from);
    way(a.x, b.x) * way(a.y, p.y) == way(a.y, b.y) * way(a.x, p.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(a: (i64, i64), b: (i64, i64)) -> Segment {
        Segment::new(Pt::new(a.0, a.1), Pt::new(b.0, b.1))
    }

    #[test]
    fn a_line_drawn_in_other_pieces_is_covered() {
        let whole = line((0, 0), (100, 0));
        let pieces = [line((60, 0), (0, 0)), line((50, 0), (100, 0))];
        assert!(uncovered(whole, pieces).is_empty());
        assert!(uncovered(pieces[0], [whole]).is_empty());
    }

    #[test]
    fn what_is_longer_than_before_is_new() {
        let old = [line((20, 5), (40, 5)), line((60, 5), (70, 5))];
        let left = uncovered(line((0, 5), (100, 5)), old);
        let new = [
            line((0, 5), (20, 5)),
            line((40, 5), (60, 5)),
            line((70, 5), (100, 5)),
        ];
        assert_eq!(left, new);
        let up = uncovered(line((5, 100), (5, 0)), [line((5, 0), (5, 30))]);
        assert_eq!(up, [line((5, 30), (5, 100))]);
    }

    #[test]
    fn a_line_beside_or_across_covers_nothing() {
        let whole = line((0, 0), (100, 0));
        let others = [
            line((0, 1), (100, 1)),
            line((50, -50), (50, 50)),
            line((200, 0), (300, 0)),
            line((50, 0), (50, 0)),
        ];
        assert_eq!(uncovered(whole, others), [whole]);
    }
}
