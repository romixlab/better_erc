//! What a sheet's drawing stands for: each drawn thing with its box and the part, pin, net or sheet behind it.

use super::Selected;
use super::sheets::parts_on;
use crate::workspace::ItemRef;
use erc_analysis::scene::{Item, ItemKind, PinRef, Scene, Tie};
use erc_model::geometry::{DrawnSheet, Rect, Segment, SheetGeometry};
use erc_model::{Board, BoardId, NetId, PartId, PinId, Pt, SheetId, Subject};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Something drawn on a sheet that can be pointed at
#[derive(Clone, Debug, PartialEq)]
pub struct SheetItem {
    pub kind: ItemKind,
    /// `R501`, `R501.2`, a net's name, a sheet's name; else what it is (`text "Notes"`)
    pub name: String,
    pub rect: Rect,
    /// The line of a wire, a bus or a pin's stub, which is touched along it and not in its whole box
    pub line: Option<Segment>,
    /// What it stands for, and what a click selects: a net with all its members, every pin of a stacked one; empty
    /// for a text and for a wire with no net
    pub items: Arc<[ItemRef]>,
    /// The net it is on, with all its members; the same as `items` for a wire and a label
    pub net: Arc<[ItemRef]>,
    /// The symbol it belongs to, a place in the geometry's symbols
    pub symbol: Option<usize>,
    /// The name of the symbol's field (`Reference`, `Value`), for a field of a part
    pub field: Option<String>,
    /// The UUID of the file's item: of the symbol for its body, fields and pins, of the sheet symbol for its pins
    pub uuid: String,
}

impl SheetItem {
    /// Whether it is no further than `reach` nanometres from a point
    pub fn touches(&self, at: Pt, reach: i64) -> bool {
        match self.line {
            Some(line) => line.distance_to(at) <= reach as f64,
            None => self.rect.grown(reach).contains(at),
        }
    }

    /// The area of its box in square nanometres; none for a straight line
    fn size(&self) -> i128 {
        i128::from(self.rect.width()) * i128::from(self.rect.height())
    }
}

/// The items of a sheet, the smallest first, those of one size as the file has them
pub(super) fn of(
    selected: &Selected,
    (board, sheet): (BoardId, SheetId),
    geometry: &SheetGeometry,
) -> Vec<SheetItem> {
    let b = selected.snapshot.design.board(board);
    let scene = Scene::of(b, geometry);
    let place = Place {
        selected,
        board,
        sheet,
        geometry,
        parts: parts_on(b, sheet),
        labels: nets_by_label(b, sheet),
        none: Arc::new([]),
    };
    let nets: Vec<Net> = scene.ties.iter().map(|t| place.net_of(t)).collect();
    let mut wires = geometry.wires.iter();
    let mut buses = geometry.buses.iter();
    let mut items: Vec<SheetItem> = Vec::with_capacity(scene.items.len());
    for item in &scene.items {
        let line = match item.kind {
            ItemKind::Wire => wires.next().map(|w| w.segment()),
            ItemKind::Bus => buses.next().map(|w| w.segment()),
            ItemKind::Pin => Some(Segment::new(item.rect.min, item.rect.max)),
            _ => None,
        };
        let net = item.tie.map(|t| &nets[t]);
        items.push(place.item(item, line, net));
    }
    items.sort_by_key(SheetItem::size);
    items
}

/// The net at each label, power symbol and sheet pin of a sheet
fn nets_by_label(b: &Board, sheet: SheetId) -> BTreeMap<Pt, NetId> {
    let here = b.labels.iter().filter(|l| l.sheet == sheet);
    here.filter_map(|l| Some((l.at?, l.net?))).collect()
}

/// A net with all its members; without a name and members where the design knows none
struct Net {
    name: Option<String>,
    members: Arc<[ItemRef]>,
}

/// One sheet of a board, to find what its drawing stands for
struct Place<'a> {
    selected: &'a Selected,
    board: BoardId,
    sheet: SheetId,
    geometry: &'a SheetGeometry,
    parts: BTreeMap<&'a str, PartId>,
    labels: BTreeMap<Pt, NetId>,
    none: Arc<[ItemRef]>,
}

impl Place<'_> {
    fn design_board(&self) -> &Board {
        self.selected.snapshot.design.board(self.board)
    }

    fn part(&self, symbol: usize) -> Option<PartId> {
        let uuid = self.geometry.symbols[symbol].uuid.as_str();
        self.parts.get(uuid).copied()
    }

    /// The design's pins behind a drawn one: several for a stacked pin
    fn pins(&self, at: PinRef) -> Vec<PinId> {
        let Some(part) = self.part(at.symbol) else {
            return Vec::new();
        };
        let b = self.design_board();
        let numbers = self.geometry.symbols[at.symbol].pins[at.pin].numbers();
        let pins = numbers.iter().flat_map(|n| b.pins_by_number(part, n));
        pins.collect()
    }

    fn net_of(&self, tie: &Tie) -> Net {
        let b = self.design_board();
        let g = self.geometry;
        let by_pin = tie.pins.iter().flat_map(|p| self.pins(*p));
        let at_pins = tie.pins.iter().map(|p| g.symbols[p.symbol].pins[p.pin].at);
        let at_labels = tie.labels.iter().map(|l| g.labels[*l].at);
        let sheet_pins = tie.sheet_pins.iter();
        let at_sheet_pins = sheet_pins.map(|p| g.sheets[p.sheet].pins[p.pin].at);
        let mut named = at_labels.chain(at_sheet_pins).chain(at_pins);
        let net = { by_pin }
            .find_map(|p| b.pin(p).net)
            .or_else(|| named.find_map(|at| self.labels.get(&at).copied()));
        Net {
            name: net.map(|n| b.net(n).name.clone()),
            members: net.map_or(self.none.clone(), |n| self.members(n)),
        }
    }

    fn members(&self, net: NetId) -> Arc<[ItemRef]> {
        let snapshot = &self.selected.snapshot;
        let own = [(self.board, net)];
        let circuit = snapshot.circuit(self.board);
        let joined = circuit.and_then(|c| Some(c.members(c.net(self.board, net)?)));
        let members = joined.filter(|m| !m.is_empty()).unwrap_or(&own);
        let items = members.iter().map(|(b, n)| Subject::Net(*b, *n));
        items.filter_map(|s| snapshot.item(s)).collect()
    }

    /// The sheet a sheet symbol stands for in this place
    fn child(&self, symbol: &DrawnSheet) -> Option<SheetId> {
        let b = self.design_board();
        let inside = || {
            let sheets = b.sheets.iter().enumerate();
            sheets.filter(|(_, s)| s.parent == Some(self.sheet))
        };
        let by_uuid = inside().find(|(_, s)| {
            let last = s.uuid_path.rsplit('/').next();
            !symbol.uuid.is_empty() && last == Some(symbol.uuid.as_str())
        });
        let found = by_uuid.or_else(|| inside().find(|(_, s)| s.name == symbol.name));
        found.map(|(i, _)| SheetId::from_index(i))
    }

    fn refs(&self, subjects: impl IntoIterator<Item = Subject>) -> Arc<[ItemRef]> {
        let snapshot = &self.selected.snapshot;
        let items = subjects.into_iter().filter_map(|s| snapshot.item(s));
        items.collect()
    }

    fn item(&self, item: &Item, line: Option<Segment>, net: Option<&Net>) -> SheetItem {
        let b = self.design_board();
        let of_net = net.map_or(&self.none, |n| &n.members);
        let mut out = SheetItem {
            kind: item.kind,
            name: item.name.clone(),
            rect: item.rect,
            line,
            items: self.none.clone(),
            net: of_net.clone(),
            symbol: None,
            field: item.field.clone(),
            uuid: item.uuid.clone(),
        };
        let net_name = net.and_then(|n| n.name.clone());
        match item.kind {
            ItemKind::Wire | ItemKind::Label | ItemKind::Power | ItemKind::SheetPin => {
                out.items = of_net.clone();
                out.name = net_name.unwrap_or(out.name);
                out.symbol = item.owner.filter(|_| item.kind == ItemKind::Power);
            }
            ItemKind::Body | ItemKind::Field => {
                out.symbol = item.owner;
                if let Some(part) = item.owner.and_then(|s| self.part(s)) {
                    out.items = self.refs([Subject::Part(self.board, part)]);
                    out.name = b.part(part).designator.clone();
                }
            }
            ItemKind::Pin | ItemKind::PinName | ItemKind::PinNumber => {
                out.symbol = item.owner;
                let at = item.owner.zip(item.pin);
                let at = at.map(|(symbol, pin)| PinRef { symbol, pin });
                if let Some((at, part)) = at.and_then(|at| Some((at, self.part(at.symbol)?))) {
                    let pins = self.pins(at).into_iter();
                    out.items = self.refs(pins.map(|p| Subject::Pin(self.board, p)));
                    let number = &self.geometry.symbols[at.symbol].pins[at.pin].number;
                    out.name = format!("{}.{number}", b.part(part).designator);
                }
            }
            ItemKind::Sheet | ItemKind::SheetField => {
                let symbol = item.owner.map(|s| &self.geometry.sheets[s]);
                if let Some(child) = symbol.and_then(|s| self.child(s)) {
                    out.items = self.refs([Subject::Sheet(self.board, child)]);
                    out.name = b.sheet(child).name.clone();
                }
            }
            ItemKind::Text | ItemKind::TextBox | ItemKind::Table | ItemKind::Bus => {}
        }
        out
    }
}
