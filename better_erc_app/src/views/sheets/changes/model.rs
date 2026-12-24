//! The marks of each sheet: what of its circuit is new, changed or gone.
//!
//! A move is no change: parts pair by designator and symbol. A wire counts only where its net connects other pins or
//! has another name, and where it joins other things than before. So a circuit drawn again elsewhere with the same
//! connections has no marks.

use super::drawn::{Drawn, Ends, uncovered};
use super::joints;
use super::links::{self, Links, Nets, Side, older_part};
use super::{Change, Kind, Place, SheetMarks};
use better_erc::analysis::scene::{PinRef, Tie};
use better_erc::diff::revision::{FieldChange, part_fields};
use better_erc::model::geometry::{DrawnLabel, DrawnPin, DrawnSymbol, DrawnWire, Rect, Segment};
use better_erc::model::{Board, LabelKind, NetId, NetKind, PartId, Pt, SheetId};
use std::collections::{BTreeMap, BTreeSet};

/// The name of the field that has the designator
const REFERENCE: &str = "Reference";
/// Half the box of the mark at a pin without a length, nanometres
const PIN: i64 = 400_000;
/// What a pin on no net is on
const NOWHERE: &str = "no net";

/// The sheet of one side that is missing or cannot be read
#[derive(Debug)]
pub(super) struct Unread(pub(super) String);

/// The marks of each sheet of the open board, by its place among the board's sheets
pub(super) fn compare(was: &Board, now: &Board) -> Result<Vec<SheetMarks>, Unread> {
    let sheets = links::sheets(was, now);
    let parts = links::parts(was, now, &sheets);
    let nets = Nets::new(was, now, &parts);
    let older = drawn(was, Side::Was)?;
    let open = drawn(now, Side::Now)?;
    let both = Both {
        was,
        now,
        sheets,
        parts,
        nets,
        are_classes_known: joints::has_project(was) == joints::has_project(now),
        older,
    };
    let marks = open.iter().enumerate().map(|(i, open)| {
        let Some(open) = open else {
            return SheetMarks::default();
        };
        let older = both.sheets.was[i].and_then(|old| both.older[old].as_ref());
        both.sheet(open, older)
    });
    Ok(marks.collect())
}

/// Every sheet of a board as drawn, `None` for one without a drawing
fn drawn(board: &Board, side: Side) -> Result<Vec<Option<Drawn<'_>>>, Unread> {
    let ids = (0..board.sheets.len()).map(SheetId::from_index);
    let sheets: Vec<_> = ids.map(|id| Drawn::new(board, id, side)).collect();
    let unread = sheets.iter().flatten().find_map(Drawn::unread);
    match unread {
        Some(file) => Err(Unread(file.to_owned())),
        None => Ok(sheets),
    }
}

/// The two boards with what they have in common
pub(super) struct Both<'a> {
    pub(super) was: &'a Board,
    pub(super) now: &'a Board,
    pub(super) sheets: Links,
    pub(super) parts: Links,
    pub(super) nets: Nets,
    /// Whether both boards have net classes from a project file, or neither
    are_classes_known: bool,
    /// The older sheets
    older: Vec<Option<Drawn<'a>>>,
}

impl Both<'_> {
    fn sheet(&self, now: &Drawn<'_>, was: Option<&Drawn<'_>>) -> SheetMarks {
        let mut marks = SheetMarks {
            are_classes_unknown: !self.are_classes_known,
            ..SheetMarks::default()
        };
        for (part, symbols) in now.symbols() {
            self.part(now, (part, &symbols), &mut marks.changes);
        }
        self.new_wires(now, was, &mut marks.changes);
        let named = Named::new(now, was);
        self.named_now(now, (was, &named), &mut marks.changes);
        self.sheet_symbols_now(now, &mut marks);
        self.flags(now, was, &mut marks);
        self.buses(now, was, &mut marks);
        self.bus_entries(now, was, &mut marks);
        if self.are_classes_known {
            self.net_classes(now, &mut marks.changes);
        }
        if let Some(was) = was {
            self.gone_parts(was, &mut marks);
            self.gone_wires(was, now, &mut marks);
            self.gone_named(was, (now, &named), &mut marks);
            self.gone_sheets(was, &mut marks);
            self.junctions(now, was, &mut marks);
        }
        marks
    }

    /// The marks of a part with these symbols on the sheet
    fn part(&self, on: &Drawn<'_>, (part, symbols): (PartId, &[usize]), changes: &mut Vec<Change>) {
        let name = &self.now.part(part).designator;
        let drawn = &on.geometry.symbols;
        let Some(old) = older_part(&self.parts, part) else {
            changes.push(framed(
                Kind::New,
                name.clone(),
                symbols.iter().map(|s| &drawn[*s]),
            ));
            return;
        };
        let old_units: BTreeSet<u32> = units(self.was, old);
        // A netlist gives a part of one unit the unit 0
        let is_kept = |s: &usize| old_units.contains(&drawn[*s].unit) || old_units.contains(&0);
        let (kept, new): (Vec<usize>, Vec<usize>) = symbols.iter().copied().partition(is_kept);
        changes.extend(new.iter().map(|s| {
            let symbol = &drawn[*s];
            framed(Kind::New, unit_name(name, symbol), [symbol])
        }));
        let mut what = self.fields(old, part);
        let is_framed = !what.is_empty();
        let mut places = Vec::new();
        for symbol in &kept {
            let gone = self.gone_pins((old, part), drawn[*symbol].unit);
            // A pin that is gone has no place in the open drawing
            if is_framed || !gone.is_empty() {
                places.push(Place::Around(drawn[*symbol].outline()));
            }
            let changed = self.pins(on, (old, *symbol)).into_iter();
            let changed = changed.map(|(pin, line)| {
                places.push(at_pin(&drawn[*symbol].pins[pin]));
                line
            });
            // Once for a number that is drawn several times, such as the mounting pins of a connector
            for line in gone.into_iter().chain(changed) {
                if !what.contains(&line) {
                    what.push(line);
                }
            }
        }
        if !what.is_empty() {
            changes.push(Change {
                kind: Kind::Changed,
                name: name.clone(),
                what,
                places,
                around: kept
                    .iter()
                    .flat_map(|s| texts(&drawn[*s]).chain([drawn[*s].outline()]))
                    .collect(),
            });
        }
    }

    /// The fields of a part that changed, a line each
    fn fields(&self, was: PartId, now: PartId) -> Vec<String> {
        let (old, new) = (self.was.part(was), self.now.part(now));
        let renumbered = (old.designator != new.designator)
            .then(|| format!("Designator: {} to {}", old.designator, new.designator));
        let fields = part_fields((self.was, was), (self.now, now));
        renumbered
            .into_iter()
            .chain(fields.iter().map(field_line))
            .collect()
    }

    /// The drawn pins of a symbol that are new or on another net, each with the line that says so
    fn pins(&self, on: &Drawn<'_>, (old, symbol): (PartId, usize)) -> Vec<(usize, String)> {
        let pins = 0..on.geometry.symbols[symbol].pins.len();
        let changed = pins.filter_map(|pin| {
            let known = on.pins(PinRef { symbol, pin }).into_iter();
            let mut lines = known.filter_map(|now| {
                let number = self.now.pin(now).number.as_str();
                let net = self.now.pin(now).net;
                let older: Vec<_> = self.was.pins_by_number(old, number).collect();
                if older.is_empty() {
                    return Some(format!("Pin {number}: new, on {}", net_name(self.now, net)));
                }
                // A drawing gives a number one net, a netlist can have it on several
                let nets = older
                    .iter()
                    .map(|p| connected(self.was, self.was.pin(*p).net));
                let nets: BTreeSet<NetId> = nets.flatten().collect();
                if nets.len() > 1 {
                    let names: Vec<&str> =
                        nets.iter().map(|n| net_name(self.was, Some(*n))).collect();
                    let names = names.join(" and ");
                    return Some(format!("Pin {number}: change not known, it was on {names}"));
                }
                let change = self.net_change((nets.first().copied(), net))?;
                Some(format!("Pin {number}: {change}"))
            });
            Some((pin, lines.next()?))
        });
        changed.collect()
    }

    /// The pins of a unit whose numbers the open part does not have, a line each
    fn gone_pins(&self, (was, now): (PartId, PartId), unit: u32) -> Vec<String> {
        let pins = self.was.part(was).pins.iter().map(|p| self.was.pin(*p));
        // A netlist does not know the unit
        let of_unit = pins.filter(|p| p.unit == unit || p.unit == 0);
        let gone = of_unit.filter(|p| self.now.pins_by_number(now, &p.number).next().is_none());
        gone.map(|p| {
            let net = net_name(self.was, p.net);
            format!("Pin {}: gone, was on {net}", p.number)
        })
        .collect()
    }

    /// `/A to /B` when the open net is not what the older one became
    pub(super) fn net_change(&self, (was, now): (Option<NetId>, Option<NetId>)) -> Option<String> {
        let (was, now) = (connected(self.was, was), connected(self.now, now));
        let is_same = match (was, now) {
            (None, None) => true,
            (Some(was), Some(now)) => self.nets.links.was[now.index()] == Some(was.index()),
            _ => false,
        };
        (!is_same).then(|| format!("{} to {}", net_name(self.was, was), net_name(self.now, now)))
    }

    pub(super) fn all_ends(&self, on: Option<&Drawn<'_>>) -> BTreeSet<Ends> {
        let ties = on.into_iter().flat_map(|on| {
            let ties = on.ties().iter();
            ties.map(move |tie| on.ends(tie, (&self.parts, &self.sheets)))
        });
        ties.collect()
    }

    /// The wires of `on` that `other` does not have, by their net, with the places of the wires
    fn wires(
        &self,
        on: &Drawn<'_>,
        other: Option<&Drawn<'_>>,
    ) -> BTreeMap<Option<NetId>, Vec<(usize, Segment)>> {
        let known = self.all_ends(other);
        let mut nets: BTreeMap<Option<NetId>, Vec<(usize, Segment)>> = BTreeMap::new();
        for tie in on.ties() {
            if tie.wires.is_empty() || !self.is_other(on, tie, &known) {
                continue;
            }
            for wire in &tie.wires {
                let others = other.into_iter().flat_map(|o| &o.geometry.wires);
                let line = on.geometry.wires[*wire].segment();
                let pieces = uncovered(line, others.map(DrawnWire::segment));
                let pieces = pieces.into_iter().map(|piece| (*wire, piece));
                nets.entry(on.net(tie)).or_default().extend(pieces);
            }
        }
        nets.retain(|_, pieces| !pieces.is_empty());
        nets
    }

    fn new_wires(&self, now: &Drawn<'_>, was: Option<&Drawn<'_>>, changes: &mut Vec<Change>) {
        for (net, pieces) in self.wires(now, was) {
            changes.push(wire_change(Kind::New, (self.now, net), &pieces));
        }
    }

    fn gone_wires(&self, was: &Drawn<'_>, now: &Drawn<'_>, marks: &mut SheetMarks) {
        for (net, pieces) in self.wires(was, Some(now)) {
            marks
                .changes
                .push(wire_change(Kind::Gone, (self.was, net), &pieces));
            let wires = pieces.into_iter().map(|(wire, piece)| DrawnWire {
                a: piece.a,
                b: piece.b,
                ..was.geometry.wires[wire].clone()
            });
            marks.gone.wires.extend(wires);
        }
    }

    /// Whether what is joined at `tie` differs: its net connects other pins or has another name, and nothing on the
    /// other side joins the same
    pub(super) fn is_other(&self, on: &Drawn<'_>, tie: &Tie, known: &BTreeSet<Ends>) -> bool {
        let both = (self.was, self.now);
        let is_untouched = |n| self.nets.is_untouched(both, n, on.side);
        !on.net(tie).is_some_and(is_untouched)
            && !known.contains(&on.ends(tie, (&self.parts, &self.sheets)))
    }

    /// The labels and power symbols that are new or have another text
    fn named_now(
        &self,
        now: &Drawn<'_>,
        (was, named): (Option<&Drawn<'_>>, &Named),
        changes: &mut Vec<Change>,
    ) {
        let known = self.all_ends(was);
        for (i, label) in now.geometry.labels.iter().enumerate() {
            let place = [Place::Around(label.bbox)];
            let name = label_name(label);
            if let Some((old, was)) = named.labels.was[i].zip(was) {
                let what = label_lines(&was.geometry.labels[old], label);
                if !what.is_empty() {
                    changes.push(Change {
                        what,
                        ..plain(Kind::Changed, name, place)
                    });
                }
            } else if self.is_new_label(now, i, &known) {
                changes.push(plain(Kind::New, name, place));
            }
        }
        for (i, symbol) in now.geometry.symbols.iter().enumerate() {
            if !symbol.power {
                continue;
            }
            let (value, place) = (&symbol.value, [Place::Around(symbol.outline())]);
            if let Some((old, was)) = named.powers.was[i].zip(was) {
                let old = &was.geometry.symbols[old].value;
                if old != value {
                    changes.push(renamed(power_name(symbol), (old, value), place));
                }
            } else if self.is_new_name(now, |tie| has_symbol(tie, i), &known) {
                changes.push(plain(Kind::New, power_name(symbol), place));
            }
        }
    }

    /// Whether the label or power symbol on the tie that `is_on` finds matters
    fn is_new_name(
        &self,
        on: &Drawn<'_>,
        is_on: impl Fn(&Tie) -> bool,
        known: &BTreeSet<Ends>,
    ) -> bool {
        let mut ties = on.ties().iter().filter(|tie| is_on(tie));
        ties.any(|tie| self.is_other(on, tie, known))
    }

    /// Whether a label without a partner matters. A net class flag says something of its own, also on a net with the
    /// same pins and name.
    fn is_new_label(&self, on: &Drawn<'_>, label: usize, known: &BTreeSet<Ends>) -> bool {
        let is_flag = on.geometry.labels[label].kind == LabelKind::Directive;
        let mut ties = on.ties().iter().filter(|tie| tie.labels.contains(&label));
        ties.any(|tie| {
            let is_unknown = || !known.contains(&on.ends(tie, (&self.parts, &self.sheets)));
            self.is_other(on, tie, known) || (is_flag && is_unknown())
        })
    }

    fn gone_named(
        &self,
        was: &Drawn<'_>,
        (now, named): (&Drawn<'_>, &Named),
        marks: &mut SheetMarks,
    ) {
        let known = self.all_ends(Some(now));
        for (i, label) in was.geometry.labels.iter().enumerate() {
            let is_left = named.labels.now[i].is_none();
            if is_left && self.is_new_label(was, i, &known) {
                let place = [Place::Around(label.bbox)];
                marks
                    .changes
                    .push(plain(Kind::Gone, label_name(label), place));
                marks.gone.labels.push(label.clone());
            }
        }
        for (i, symbol) in was.geometry.symbols.iter().enumerate() {
            let is_left = symbol.power && named.powers.now[i].is_none();
            if is_left && self.is_new_name(was, |tie| has_symbol(tie, i), &known) {
                let place = [Place::Around(symbol.outline())];
                marks
                    .changes
                    .push(plain(Kind::Gone, power_name(symbol), place));
                marks.gone.symbols.push(symbol.clone());
            }
        }
    }

    fn gone_parts(&self, was: &Drawn<'_>, marks: &mut SheetMarks) {
        for (part, symbols) in was.symbols() {
            let name = &self.was.part(part).designator;
            let drawn = symbols.iter().map(|s| &was.geometry.symbols[*s]);
            let gone: Vec<&DrawnSymbol> = match self.parts.now[part.index()] {
                None => {
                    let gone: Vec<_> = drawn.collect();
                    let symbols = gone.iter().copied();
                    marks
                        .changes
                        .push(framed(Kind::Gone, name.clone(), symbols));
                    gone
                }
                Some(now) => {
                    let units = units(self.now, PartId::from_index(now));
                    let gone: Vec<_> = drawn.filter(|s| !units.contains(&s.unit)).collect();
                    let changes = gone
                        .iter()
                        .map(|s| framed(Kind::Gone, unit_name(name, s), [*s]));
                    marks.changes.extend(changes);
                    gone
                }
            };
            let symbols = gone.into_iter().map(|s| with_reference(s, name));
            marks.gone.symbols.extend(symbols);
        }
    }

    /// The sheet symbols that are new, or have another name, file or pin
    fn sheet_symbols_now(&self, now: &Drawn<'_>, marks: &mut SheetMarks) {
        for symbol in &now.geometry.sheets {
            let Some(child) = now.child(symbol) else {
                continue;
            };
            let name = format!("sheet {}", symbol.name);
            let place = [Place::Around(symbol.rect)];
            let Some(old) = self.sheets.was[child.index()] else {
                marks.changes.push(plain(Kind::New, name, place));
                continue;
            };
            let old = SheetId::from_index(old);
            // It may have stood on another sheet
            let older = self.older.iter().flatten();
            let mut older = older.flat_map(|was| was.geometry.sheets.iter().map(move |s| (was, s)));
            let old = older.find(|(was, s)| was.child(s) == Some(old));
            let Some((was, old)) = old else { continue };
            let what: Vec<String> = [
                ("Name", &old.name, &symbol.name),
                ("File", &old.file, &symbol.file),
            ]
            .into_iter()
            .filter(|(_, from, to)| from != to)
            .map(|(what, from, to)| format!("{what}: {from} to {to}"))
            .collect();
            if !what.is_empty() {
                marks.changes.push(Change {
                    what,
                    ..plain(Kind::Changed, name, place)
                });
            }
            self.sheet_pins((now, symbol), (was, old), marks);
        }
    }

    /// The sheet symbols that are gone, with the parts that went with them: these sheets are not there to be marked
    fn gone_sheets(&self, was: &Drawn<'_>, marks: &mut SheetMarks) {
        for symbol in &was.geometry.sheets {
            let Some(child) = was.child(symbol) else {
                continue;
            };
            if self.sheets.now[child.index()].is_some() {
                continue;
            }
            let parts = self.gone_below(child);
            let what = match parts.is_empty() {
                true => Vec::new(),
                false => vec![format!("With {}", parts.join(", "))],
            };
            let name = format!("sheet {}", symbol.name);
            marks.changes.push(Change {
                what,
                ..plain(Kind::Gone, name, [Place::Around(symbol.rect)])
            });
            marks.gone.sheets.push(symbol.clone());
        }
    }

    /// The gone parts of an older sheet and of those in it, in natural order
    fn gone_below(&self, sheet: SheetId) -> Vec<&str> {
        let is_below = |mut at: SheetId| {
            loop {
                if at == sheet {
                    return true;
                }
                match self.was.sheet(at).parent {
                    Some(parent) => at = parent,
                    None => return false,
                }
            }
        };
        let parts = self.was.parts.iter().enumerate();
        let gone = parts.filter(|(i, part)| {
            let is_gone = self.parts.now[*i].is_none() && links::is_real(self.was, *i);
            is_gone && part.units.iter().any(|u| is_below(u.sheet))
        });
        let mut names: Vec<&str> = gone.map(|(_, part)| part.designator.as_str()).collect();
        names.sort_by(|a, b| better_erc::model::natural_cmp(a, b));
        names
    }
}

/// The labels and the power symbols of two sheets that are the same items of the file
struct Named {
    labels: Links,
    powers: Links,
}

impl Named {
    fn new(now: &Drawn<'_>, was: Option<&Drawn<'_>>) -> Self {
        let now = now.geometry;
        let was = was.map(|w| w.geometry);
        let (old_labels, old_symbols) =
            was.map_or((&[][..], &[][..]), |w| (&w.labels[..], &w.symbols[..]));
        let some = |uuid: &str| (!uuid.is_empty()).then(|| uuid.to_owned());
        let mut labels = Links::new(old_labels.len(), now.labels.len());
        labels.pair(|i| some(&old_labels[i].uuid), |i| some(&now.labels[i].uuid));
        let power = |s: &DrawnSymbol| some(&s.uuid).filter(|_| s.power);
        let mut powers = Links::new(old_symbols.len(), now.symbols.len());
        powers.pair(|i| power(&old_symbols[i]), |i| power(&now.symbols[i]));
        Self { labels, powers }
    }
}

fn has_symbol(tie: &Tie, symbol: usize) -> bool {
    tie.pins.iter().any(|p| p.symbol == symbol)
}

/// The net of a pin, `None` for the one of a pin that is connected to nothing
pub(super) fn connected(b: &Board, net: Option<NetId>) -> Option<NetId> {
    net.filter(|n| b.net(*n).kind != NetKind::Unconnected)
}

/// The name of the net a pin is on
fn net_name(b: &Board, net: Option<NetId>) -> &str {
    connected(b, net).map_or(NOWHERE, |n| b.net(n).name.as_str())
}

fn units(b: &Board, part: PartId) -> BTreeSet<u32> {
    b.part(part).units.iter().map(|u| u.unit).collect()
}

fn unit_name(part: &str, symbol: &DrawnSymbol) -> String {
    format!("{part} unit {}", symbol.unit)
}

fn power_name(symbol: &DrawnSymbol) -> String {
    format!("power symbol {}", symbol.value)
}

fn label_name(label: &DrawnLabel) -> String {
    match label.kind {
        LabelKind::Directive => format!("net class flag {}", label.text.text),
        _ => format!("label {}", label.text.text),
    }
}

/// What a label says otherwise than before
fn label_lines(was: &DrawnLabel, now: &DrawnLabel) -> Vec<String> {
    let shape = |label: &DrawnLabel| label.shape.clone().unwrap_or_default();
    let said = [
        ("Name", was.text.text.clone(), now.text.text.clone()),
        ("Type", shape(was), shape(now)),
    ];
    let said = said.into_iter().filter(|(_, from, to)| from != to);
    said.map(|(what, from, to)| format!("{what}: {from} to {to}"))
        .collect()
}

fn field_line(change: &FieldChange) -> String {
    let field = &change.field;
    match (&change.was, &change.now) {
        (Some(was), Some(now)) => format!("{field}: {was} to {now}"),
        (None, Some(now)) => format!("{field}: {now}, was empty"),
        (Some(was), None) => format!("{field}: empty, was {was}"),
        (None, None) => field.clone(),
    }
}

/// A change with nothing more to say of it
pub(super) fn plain(kind: Kind, name: String, places: impl IntoIterator<Item = Place>) -> Change {
    Change {
        kind,
        name,
        what: Vec::new(),
        places: places.into_iter().collect(),
        around: Vec::new(),
    }
}

/// A new or gone part, with a frame around each of its symbols
fn framed<'a>(
    kind: Kind,
    name: String,
    symbols: impl IntoIterator<Item = &'a DrawnSymbol>,
) -> Change {
    let symbols: Vec<&DrawnSymbol> = symbols.into_iter().collect();
    let frames = symbols.iter().map(|s| Place::Around(s.outline()));
    Change {
        around: symbols.iter().flat_map(|s| texts(s)).collect(),
        ..plain(kind, name, frames)
    }
}

/// The boxes of the fields that show: a reader points at the value that changed
fn texts(symbol: &DrawnSymbol) -> impl Iterator<Item = Rect> {
    let fields = symbol.fields.iter();
    let shown = fields.filter(|f| !f.hidden && !f.text.text.is_empty());
    shown.map(|f| f.text.bbox)
}

fn renamed(name: String, (was, now): (&str, &str), places: [Place; 1]) -> Change {
    Change {
        what: vec![format!("Name: {was} to {now}")],
        ..plain(Kind::Changed, name, places)
    }
}

fn wire_change(
    kind: Kind,
    (board, net): (&Board, Option<NetId>),
    pieces: &[(usize, Segment)],
) -> Change {
    let name = net.map_or(NOWHERE, |n| board.net(n).name.as_str());
    let lines = pieces.iter().map(|(_, piece)| Place::Along(*piece));
    plain(kind, format!("wire of {name}"), lines)
}

/// Along the stub of a pin, around the place of one without a length
pub(super) fn at_pin(pin: &DrawnPin) -> Place {
    let stub = Segment::new(pin.at, pin.root());
    match pin.hidden || stub.is_empty() {
        true => Place::Around(around(pin.at, PIN)),
        false => Place::Along(stub),
    }
}

/// The box around a point, `half` nanometres to each side
pub(super) fn around(at: Pt, half: i64) -> Rect {
    let corner = |by: i64| Pt::new(at.x + by, at.y + by);
    Rect::of(corner(-half), corner(half))
}

/// The symbol with the designator of its own part: a file placed twice has that of its first place
fn with_reference(symbol: &DrawnSymbol, designator: &str) -> DrawnSymbol {
    let mut own = symbol.clone();
    let drawn = std::mem::replace(&mut own.reference, designator.to_owned());
    if !drawn.is_empty() && drawn != designator {
        for field in own.fields.iter_mut().filter(|f| f.name == REFERENCE) {
            // The unit's letter behind it stays
            field.text.text = field.text.text.replacen(&drawn, designator, 1);
        }
    }
    own
}
