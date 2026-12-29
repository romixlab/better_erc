//! What a sheet's drawing stands for: each drawn thing with its box and the part, pin, net or sheet behind it.

use super::Selected;
use super::outline;
use super::sheets::parts_on;
use crate::workspace::{DrawnAt, DrawnKind, Item as Named, ItemRef};
use erc_analysis::scene::{Item, ItemKind, PinRef, Scene, Tie};
use erc_model::geometry::{DrawnField, DrawnSheet, Rect, Segment, SheetGeometry};
use erc_model::{Board, BoardId, NetId, PartId, PinId, Pt, SheetId, Subject};
use std::collections::{BTreeMap, BTreeSet};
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
    /// The lines of a graphic that is not filled, which is touched along them
    pub outline: Vec<Segment>,
    /// What it stands for: a net with all its members, every pin of a stacked one; empty for a text and for a wire with
    /// no net
    pub items: Arc<[ItemRef]>,
    /// The thing itself, for all but a body, a pin with its texts, and a sheet symbol, which `items` says in full
    pub drawn: Option<DrawnItem>,
    /// The net it is on, with all its members; the same as `items` for a wire and a label
    pub net: Arc<[ItemRef]>,
    /// The symbol it belongs to, a place in the geometry's symbols
    pub symbol: Option<usize>,
    /// Which pin of its symbol it is, for a pin and its texts
    pub pin: Option<usize>,
    /// The sheet symbol it is, or is a field of, a place in the geometry's sheets
    pub child: Option<usize>,
    /// The name of the symbol's field (`Reference`, `Value`), for a field of a part
    pub field: Option<String>,
    /// The UUID of the file's item: of the symbol for its body, fields and pins, of the sheet symbol for its pins
    pub uuid: String,
}

/// A drawn thing with a name of its own
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnItem {
    /// An [`Item::Drawn`](crate::workspace::Item::Drawn)
    pub item: ItemRef,
    /// Where it is in the sheet's geometry
    pub at: DrawnAt,
}

impl SheetItem {
    /// What a click selects: what it stands for, and the thing itself
    pub fn selects(&self) -> Arc<[ItemRef]> {
        match &self.drawn {
            None => Arc::clone(&self.items),
            Some(own) => self.items.iter().chain([&own.item]).cloned().collect(),
        }
    }

    /// Whether a click on it selects something
    pub fn is_selectable(&self) -> bool {
        !self.items.is_empty() || self.drawn.is_some()
    }

    /// Whether one of `items` is what it stands for or the thing itself
    pub fn is_one_of(&self, items: &BTreeSet<ItemRef>) -> bool {
        let own = self.drawn.iter().map(|d| &d.item);
        self.items.iter().chain(own).any(|i| items.contains(i))
    }

    fn lines(&self) -> impl Iterator<Item = &Segment> {
        self.line.iter().chain(&self.outline)
    }

    fn has_lines(&self) -> bool {
        self.line.is_some() || !self.outline.is_empty()
    }

    /// Whether it is no further than `reach` nanometres from a point
    pub fn touches(&self, at: Pt, reach: i64) -> bool {
        match self.has_lines() {
            true => self.lines().any(|l| l.distance_to(at) <= reach as f64),
            false => self.rect.grown(reach).contains(at),
        }
    }

    /// How far it is from a point, nanometres: 0 in its box, for a line the distance to it
    fn distance_to(&self, at: Pt) -> f64 {
        if self.has_lines() {
            let distances = self.lines().map(|l| l.distance_to(at));
            return distances.fold(f64::INFINITY, f64::min);
        }
        let r = self.rect;
        let x = (r.min.x - at.x).max(at.x - r.max.x).max(0);
        let y = (r.min.y - at.y).max(at.y - r.max.y).max(0);
        (x as f64).hypot(y as f64)
    }

    /// Whether a point is on it, and not only near it. A line counts as [`ON_LINE`] wide, at most `reach`.
    fn is_at(&self, at: Pt, reach: i64) -> bool {
        match self.has_lines() {
            true => self.touches(at, reach.min(ON_LINE)),
            false => self.rect.contains(at),
        }
    }

    /// The area it takes a click in, in square nanometres: none for a line, also for a slanting one,
    /// and less for a junction
    fn target_area(&self) -> i128 {
        match (self.kind, self.line) {
            // On the wires it joins, which its net is too
            (ItemKind::Junction, _) => -1,
            (_, Some(_)) => 0,
            _ => self.size(),
        }
    }

    /// The area of its box in square nanometres; none for a straight line
    fn size(&self) -> i128 {
        i128::from(self.rect.width()) * i128::from(self.rect.height())
    }
}

/// How far beside a line a point is still on it, nanometres. The pins of a small part end this close to its middle, so
/// it must not grow with the distance the sheet is seen from.
const ON_LINE: i64 = 300_000;

/// What one click takes
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// An item, a place in [`SheetDrawing::items`](super::SheetDrawing::items)
    Item(usize),
    /// The part that this item, a field, belongs to, without the field: in the room of a symbol without a body
    PartOf(usize),
}

/// Which of `candidates` a click at a point takes, the first click first.
///
/// 1. What the point is on, the smallest first and the rooms of symbols without a body last. Several drawn things that stand for the same are one.
/// 2. Where it is on nothing that stands for something: the nearest within `reach`.
/// 3. Else a thing that stands for nothing, such as a text.
pub(super) fn pile(
    (items, rooms): (&[SheetItem], &[Room]),
    candidates: impl IntoIterator<Item = usize>,
    (at, reach): (Pt, i64),
) -> Vec<Pick> {
    let touched = candidates.into_iter();
    let mut touched: Vec<usize> = touched.filter(|i| items[*i].touches(at, reach)).collect();
    // Where a wire lies on a pin, the pin is first
    let not_pin = |i: usize| items[i].kind != ItemKind::Pin;
    let far = |i: usize| items[i].distance_to(at);
    touched.sort_by(|a, b| {
        let size = |i: usize| items[i].target_area();
        let by_size = size(*a).cmp(&size(*b));
        let by_distance = far(*a).total_cmp(&far(*b));
        let by_kind = not_pin(*a).cmp(&not_pin(*b));
        by_size.then(by_distance).then(by_kind).then(a.cmp(b))
    });
    let there = touched.iter().copied();
    let there = there.filter(|i| items[*i].is_selectable() && items[*i].is_at(at, reach));
    // The wires that meet at a point are one net, and the texts of a pin stand for the same as its line
    let is_same = |a: &SheetItem, b: &SheetItem| {
        let kind = |i: &SheetItem| i.drawn.as_ref().map(|d| d.at.kind());
        let is_once = matches!(kind(a), None | Some(DrawnKind::Wire));
        is_once && kind(a) == kind(b) && !a.items.is_empty() && a.items == b.items
    };
    let mut on: Vec<usize> = Vec::new();
    for i in there {
        if !on.iter().any(|o| is_same(&items[*o], &items[i])) {
            on.push(i);
        }
    }
    let in_rooms = rooms.iter().filter(|r| r.rect.contains(at));
    let in_rooms = in_rooms.map(|r| Pick::PartOf(r.field));
    let on: Vec<Pick> = on.into_iter().map(Pick::Item).chain(in_rooms).collect();
    if !on.is_empty() {
        return on;
    }
    let stands_for_nothing = |i: usize| !items[i].is_selectable();
    // The first of those equally far is the smallest
    let nearest = touched.into_iter().min_by(|a, b| {
        let by_use = stands_for_nothing(*a).cmp(&stands_for_nothing(*b));
        by_use.then(far(*a).total_cmp(&far(*b)))
    });
    nearest.map(Pick::Item).into_iter().collect()
}

/// The room a symbol without a body takes: around its pins with their texts, which are all that shows of it
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub rect: Rect,
    /// The symbol, a place in the geometry's symbols
    pub symbol: usize,
    /// A field of the part, which stands for it; a place among the sheet's items
    pub field: usize,
}

/// How far the room of a symbol goes beyond its pins, nanometres: they can lie on one line
const ROOM: i64 = 635_000;

/// The rooms of the symbols that have two pins or more, a field, and no body
pub(super) fn rooms(items: &[SheetItem]) -> Vec<Room> {
    let mut has_body = BTreeSet::new();
    let mut fields: BTreeMap<usize, usize> = BTreeMap::new();
    let mut pins: BTreeMap<usize, (usize, Rect)> = BTreeMap::new();
    for (at, item) in items.iter().enumerate() {
        let Some(symbol) = item.symbol.filter(|_| !item.items.is_empty()) else {
            continue;
        };
        match item.kind {
            ItemKind::Body => {
                has_body.insert(symbol);
            }
            ItemKind::Field => {
                fields.entry(symbol).or_insert(at);
            }
            ItemKind::Pin | ItemKind::PinName | ItemKind::PinNumber => {
                let (count, rect) = pins.entry(symbol).or_insert((0, item.rect));
                *count += usize::from(item.kind == ItemKind::Pin);
                *rect = around(*rect, item.rect);
            }
            _ => {}
        }
    }
    let rooms = pins.into_iter().filter_map(|(symbol, (count, rect))| {
        let field = *fields.get(&symbol)?;
        let rect = rect.grown(ROOM);
        (count > 1 && !has_body.contains(&symbol)).then_some(Room {
            rect,
            symbol,
            field,
        })
    });
    rooms.collect()
}

/// The box around two boxes
fn around(a: Rect, b: Rect) -> Rect {
    let min = Pt::new(a.min.x.min(b.min.x), a.min.y.min(b.min.y));
    let max = Pt::new(a.max.x.max(b.max.x), a.max.y.max(b.max.y));
    Rect::of(min, max)
}

/// The items of a sheet, the smallest first, those of one size as the file has them
pub(super) fn of(
    selected: &Selected,
    (board, sheet): (BoardId, SheetId),
    (geometry, title): (&SheetGeometry, Option<Rect>),
) -> Vec<SheetItem> {
    let b = selected.snapshot.design.board(board);
    let scene = Scene::of(b, geometry);
    let place = Place::new(selected, (board, sheet), geometry);
    let nets: Vec<Net> = scene.ties.iter().map(|t| place.net_of(t)).collect();
    let mut wires = geometry.wires.iter();
    let mut buses = geometry.buses.iter();
    let mut drawn = in_scene_order(geometry);
    let mut items: Vec<SheetItem> = Vec::with_capacity(scene.items.len());
    for item in &scene.items {
        let line = match item.kind {
            ItemKind::Wire => wires.next().map(|w| w.segment()),
            ItemKind::Bus => buses.next().map(|w| w.segment()),
            ItemKind::Pin => Some(Segment::new(item.rect.min, item.rect.max)),
            _ => None,
        };
        let net = item.tie.map(|t| &nets[t]);
        let mut out = place.item(item, line, net);
        out.drawn = at_of(item, geometry, &mut drawn).and_then(|at| place.drawn(at));
        items.push(out);
    }
    items.extend(place.beside_scene(&scene, &nets, title));
    items.sort_by_key(SheetItem::size);
    items
}

/// The places of the things that come in the scene in the order of the geometry, by kind
struct InOrder {
    wires: std::ops::Range<usize>,
    buses: std::ops::Range<usize>,
    labels: std::ops::Range<usize>,
    texts: std::ops::Range<usize>,
    boxes: std::ops::Range<usize>,
}

fn in_scene_order(g: &SheetGeometry) -> InOrder {
    InOrder {
        wires: 0..g.wires.len(),
        buses: 0..g.buses.len(),
        labels: 0..g.labels.len(),
        texts: 0..g.texts.len(),
        boxes: 0..g.text_boxes.len(),
    }
}

/// Where an item of the scene is in the geometry, when it has a name of its own
fn at_of(item: &Item, g: &SheetGeometry, next: &mut InOrder) -> Option<DrawnAt> {
    let shown = |f: &DrawnField| Some(&f.name) == item.field.as_ref() && !f.hidden;
    match item.kind {
        ItemKind::Wire => next.wires.next().map(DrawnAt::Wire),
        ItemKind::Bus => next.buses.next().map(DrawnAt::Bus),
        ItemKind::Label => next.labels.next().map(DrawnAt::Label),
        ItemKind::Text => next.texts.next().map(DrawnAt::Text),
        ItemKind::TextBox => next.boxes.next().map(DrawnAt::TextBox),
        ItemKind::Power => item.owner.map(DrawnAt::Power),
        ItemKind::Field => {
            let symbol = item.owner?;
            let field = g.symbols[symbol].fields.iter().position(shown)?;
            Some(DrawnAt::Field { symbol, field })
        }
        ItemKind::SheetPin => {
            let (sheet, pin) = item.owner.zip(item.pin)?;
            Some(DrawnAt::SheetPin { sheet, pin })
        }
        ItemKind::SheetField => {
            let sheet = item.owner?;
            let is_it = |f: &DrawnField| !f.hidden && f.text.bbox == item.rect;
            let field = g.sheets[sheet].fields.iter().position(is_it)?;
            Some(DrawnAt::SheetField { sheet, field })
        }
        _ => None,
    }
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
pub(super) struct Place<'a> {
    selected: &'a Selected,
    board: BoardId,
    sheet: SheetId,
    geometry: &'a SheetGeometry,
    parts: BTreeMap<&'a str, PartId>,
    labels: BTreeMap<Pt, NetId>,
    none: Arc<[ItemRef]>,
}

/// How far the dot of a junction and the cross of a no-connect flag reach from their middle, nanometres
const JUNCTION: i64 = 457_200;
const NO_CONNECT: i64 = 609_600;

impl<'a> Place<'a> {
    pub(super) fn new(
        selected: &'a Selected,
        (board, sheet): (BoardId, SheetId),
        geometry: &'a SheetGeometry,
    ) -> Self {
        let b = selected.snapshot.design.board(board);
        Self {
            selected,
            board,
            sheet,
            geometry,
            parts: parts_on(b, sheet),
            labels: nets_by_label(b, sheet),
            none: Arc::new([]),
        }
    }
}

impl Place<'_> {
    /// A drawn thing of this sheet by its name
    fn drawn(&self, at: DrawnAt) -> Option<DrawnItem> {
        let sheet = Subject::Sheet(self.board, self.sheet);
        let of = self.selected.snapshot.item(sheet)?;
        let Named::Sheet(sheet) = of.item else {
            return None;
        };
        let drawn = at.name(self.geometry);
        let item = Named::Drawn { sheet, drawn };
        Some(DrawnItem {
            item: ItemRef { item, ..of },
            at,
        })
    }

    /// What is drawn beside the scene's items: that is what lies in nobody's way, and the cells of a table
    fn beside_scene(&self, scene: &Scene<'_>, nets: &[Net], title: Option<Rect>) -> Vec<SheetItem> {
        let g = self.geometry;
        let around = |at: Pt, reach| Rect::of(at, at).grown(reach);
        let plain = |kind, at, name: &str, rect| SheetItem {
            kind,
            name: name.to_owned(),
            rect,
            line: None,
            outline: Vec::new(),
            items: self.none.clone(),
            drawn: self.drawn(at),
            net: self.none.clone(),
            symbol: None,
            pin: None,
            child: None,
            field: None,
            uuid: String::new(),
        };
        let mut out = Vec::new();
        for (i, entry) in g.bus_entries.iter().enumerate() {
            out.push(SheetItem {
                line: Some(entry.segment()),
                uuid: entry.uuid.clone(),
                ..plain(
                    ItemKind::Bus,
                    DrawnAt::BusEntry(i),
                    "bus entry",
                    entry.bbox(),
                )
            });
        }
        for (i, at) in g.junctions.iter().enumerate() {
            let is_on = |t: &Tie| t.wires.iter().any(|w| g.wires[*w].segment().contains(*at));
            let net = scene.ties.iter().position(is_on).map(|t| &nets[t]);
            let members = net.map_or(&self.none, |n| &n.members);
            let name = net.and_then(|n| n.name.as_deref()).unwrap_or("junction");
            let rect = around(*at, JUNCTION);
            out.push(SheetItem {
                items: members.clone(),
                net: members.clone(),
                ..plain(ItemKind::Junction, DrawnAt::Junction(i), name, rect)
            });
        }
        for (i, at) in g.no_connects.iter().enumerate() {
            let (kind, at) = (ItemKind::NoConnect, (DrawnAt::NoConnect(i), *at));
            out.push(plain(
                kind,
                at.0,
                "no-connect flag",
                around(at.1, NO_CONNECT),
            ));
        }
        for (table, t) in g.tables.iter().enumerate() {
            for (cell, c) in t.cells.iter().enumerate() {
                let at = DrawnAt::Cell { table, cell };
                out.push(SheetItem {
                    uuid: c.uuid.clone(),
                    ..plain(ItemKind::Table, at, "table cell", c.rect)
                });
            }
        }
        for (i, graphic) in g.graphics.iter().enumerate() {
            let outline = match graphic.fill {
                Some(_) => Vec::new(),
                None => outline::of(graphic),
            };
            out.push(SheetItem {
                outline,
                uuid: graphic.uuid.clone(),
                ..plain(
                    ItemKind::Graphic,
                    DrawnAt::Graphic(i),
                    &graphic.kind,
                    graphic.bbox,
                )
            });
        }
        let block = |rect| plain(ItemKind::Title, DrawnAt::Title, "title block", rect);
        out.extend(title.map(block));
        out
    }

    pub(super) fn design_board(&self) -> &Board {
        self.selected.snapshot.design.board(self.board)
    }

    fn part(&self, symbol: usize) -> Option<PartId> {
        let uuid = self.geometry.symbols[symbol].uuid.as_str();
        self.parts.get(uuid).copied()
    }

    /// The design's pins behind a drawn one: several for a stacked pin
    pub(super) fn pins(&self, at: PinRef) -> Vec<PinId> {
        let Some(part) = self.part(at.symbol) else {
            return Vec::new();
        };
        let b = self.design_board();
        let numbers = self.geometry.symbols[at.symbol].pins[at.pin].numbers();
        let pins = numbers.iter().flat_map(|n| b.pins_by_number(part, n));
        pins.collect()
    }

    /// The net that joined wires are; `None` where the design knows none
    pub(super) fn net_id(&self, tie: &Tie) -> Option<NetId> {
        let b = self.design_board();
        let g = self.geometry;
        let by_pin = tie.pins.iter().flat_map(|p| self.pins(*p));
        let at_pins = tie.pins.iter().map(|p| g.symbols[p.symbol].pins[p.pin].at);
        let at_labels = tie.labels.iter().map(|l| g.labels[*l].at);
        let sheet_pins = tie.sheet_pins.iter();
        let at_sheet_pins = sheet_pins.map(|p| g.sheets[p.sheet].pins[p.pin].at);
        let mut named = at_labels.chain(at_sheet_pins).chain(at_pins);
        { by_pin }
            .find_map(|p| b.pin(p).net)
            .or_else(|| named.find_map(|at| self.labels.get(&at).copied()))
    }

    fn net_of(&self, tie: &Tie) -> Net {
        let net = self.net_id(tie);
        Net {
            name: net.map(|n| self.design_board().net(n).name.clone()),
            members: net.map_or(self.none.clone(), |n| self.members(n)),
        }
    }

    pub(super) fn members(&self, net: NetId) -> Arc<[ItemRef]> {
        let snapshot = &self.selected.snapshot;
        let own = [(self.board, net)];
        let circuit = snapshot.circuit(self.board);
        let joined = circuit.and_then(|c| Some(c.members(c.net(self.board, net)?)));
        let members = joined.filter(|m| !m.is_empty()).unwrap_or(&own);
        let items = members.iter().map(|(b, n)| Subject::Net(*b, *n));
        items.filter_map(|s| snapshot.item(s)).collect()
    }

    /// The sheet a sheet symbol stands for in this place
    pub(super) fn child(&self, symbol: &DrawnSheet) -> Option<SheetId> {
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
            outline: Vec::new(),
            items: self.none.clone(),
            drawn: None,
            net: of_net.clone(),
            symbol: None,
            pin: None,
            child: None,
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
                out.pin = item.pin;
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
                out.child = item.owner;
                let symbol = item.owner.map(|s| &self.geometry.sheets[s]);
                if let Some(child) = symbol.and_then(|s| self.child(s)) {
                    out.items = self.refs([Subject::Sheet(self.board, child)]);
                    out.name = b.sheet(child).name.clone();
                }
            }
            _ => {}
        }
        out
    }
}
