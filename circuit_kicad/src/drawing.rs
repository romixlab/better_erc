//! What the sheets show: symbols, wires, labels, texts and figures.
//!
//! KiCad's geometry holds everything as it lies on the sheet. A symbol is taken back to where it stands at the origin,
//! without a turn, so that all of its kind share one.

use crate::{Assembly, place};
use circuit_model::*;
use erc_model::geometry::{
    Dir, DrawnField, DrawnGraphic, DrawnLabel, DrawnShape, DrawnSheetPin, DrawnSymbol, DrawnText,
    DrawnTextBox, DrawnWire, HAlign, Outline, Rect, ShapeFill, SheetGeometry, Stroke, Text, VAlign,
};
use erc_model::layout::Pt;
use erc_model::{Board, LabelKind, NetId, PartId, PinId, Placement, SheetId};
use std::collections::{BTreeMap, HashMap, HashSet};

/// A part's symbol on a sheet, by the sheet and the symbol's UUID.
type OnSheet<'a> = (usize, &'a str);

/// The drawing of every sheet, with what the parts and the wires need to find in it.
pub(crate) struct Drawing<'a> {
    /// The geometry of each sheet: sheets of one file share it.
    sheets: Vec<Option<&'a SheetGeometry>>,
    symbols: HashMap<OnSheet<'a>, &'a DrawnSymbol>,
    parts: HashMap<OnSheet<'a>, PartId>,
    /// Those that belong to an object already.
    done: HashSet<OnSheet<'a>>,
    /// The symbols made so far by the name in KiCad's library, each with its id.
    made: HashMap<String, Vec<(Symbol, ObjectId)>>,
    names: HashSet<String>,
}

impl<'a> Drawing<'a> {
    pub(crate) fn new(board: &'a Board) -> Drawing<'a> {
        let of_file = |file: &str| {
            let mut all = board.geometry.iter().flat_map(|g| &g.sheets);
            all.find(|g| g.file == file && g.linked_board.is_empty())
        };
        let sheets: Vec<_> = board.sheets.iter().map(|s| of_file(&s.file)).collect();
        let symbols = sheets.iter().enumerate().flat_map(|(i, g)| {
            let symbols = g.iter().flat_map(|g| &g.symbols);
            symbols.map(move |s| ((i, s.uuid.as_str()), s))
        });
        let parts = board.parts.iter().enumerate().flat_map(|(i, p)| {
            let id = PartId::from_index(i);
            let units = p.units.iter();
            units.map(move |u| ((u.sheet.index(), u.uuid.as_str()), id))
        });
        Drawing {
            symbols: symbols.collect(),
            parts: parts.collect(),
            sheets,
            done: HashSet::new(),
            made: HashMap::new(),
            names: HashSet::new(),
        }
    }
}

impl Drawing<'_> {
    /// The sheet files that have groups, each with how many.
    pub(crate) fn groups(&self) -> BTreeMap<&str, usize> {
        let drawn = self.sheets.iter().flatten();
        let some = drawn.filter(|g| !g.groups.is_empty());
        some.map(|g| (g.file.as_str(), g.groups.len())).collect()
    }
}

/// The terminal that a pin of a symbol is, by the pin's number.
pub(crate) type Terminals = HashMap<String, String>;

impl<'a> Assembly<'a> {
    /// Draws a device where the first unit of its part stands, and gives its id. The other units follow as objects of
    /// their own.
    pub(crate) fn drawn(&mut self, id: PartId, mut device: Object, terminals: &Terminals) {
        let board = self.board;
        let part = board.part(id);
        let units: Vec<OnSheet<'a>> = part
            .units
            .iter()
            .map(|u| (u.sheet.index(), u.uuid.as_str()))
            .collect();
        let place = part.units.first().and_then(|u| place(u.at.as_ref()?));
        device.sheet = self.sheets.get(part.sheet.index()).copied();
        device.place = place;
        if let Some(first) = units.first() {
            device.symbol = self.symbol_of(*first, place, &|n| terminals.get(n).cloned());
        }
        let device = Some((self.builder.add(device), part.designator.as_str()));
        for (i, (at, unit)) in units.iter().zip(&part.units).enumerate() {
            if i > 0 {
                let mut object = Object::new(PartUnit {
                    of: device.map(|(id, _)| Ref::Id(id)),
                    unit: unit.unit.to_string(),
                    pins: Vec::new(),
                });
                object.sheet = self.sheets.get(at.0).copied();
                object.place = unit.at.as_ref().and_then(crate::place);
                object.symbol = self.symbol_of(*at, object.place, &|n| terminals.get(n).cloned());
                self.builder.add(object);
            }
            self.captions(*at, device);
            self.drawing.done.insert(*at);
        }
    }

    /// The fields of a symbol that are drawn.
    fn captions(&mut self, at: OnSheet<'a>, device: Option<(ObjectId, &str)>) {
        let Some(symbol) = self.drawing.symbols.get(&at) else {
            return;
        };
        for f in symbol.fields.iter().filter(|f| shows(f)) {
            let mut writing = written(&f.text, f.text_colour);
            if device.is_some_and(|(_, name)| name == writing.text) {
                writing.text.clear();
            }
            let mut object = Object::new(Caption {
                of: device.map(|(id, _)| Ref::Id(id)),
                field: match f.name.as_str() {
                    "Reference" => "name".into(),
                    "Value" => "value".into(),
                    other => other.into(),
                },
                writing: Some(writing),
            });
            object.sheet = self.sheets.get(at.0).copied();
            self.builder.add(object);
        }
    }

    /// The id of the symbol as it is drawn there; `terminal` names what a pin is by its number.
    fn symbol_of(
        &mut self,
        at: OnSheet<'a>,
        place: Option<Place>,
        terminal: &dyn Fn(&str) -> Option<String>,
    ) -> Option<ObjectId> {
        let drawn = *self.drawing.symbols.get(&at)?;
        let symbol = symbol(drawn, &place?, terminal);
        let made = self.drawing.made.entry(drawn.lib_id.clone()).or_default();
        if let Some((_, id)) = made.iter().find(|(s, _)| *s == symbol) {
            return Some(*id);
        }
        let mut nth = made.len() + 1;
        let mut name = drawn.lib_id.clone();
        while name.is_empty() || !self.drawing.names.insert(name.clone()) {
            name = format!("{} ({nth})", drawn.lib_id).trim_start().to_owned();
            nth += 1;
        }
        let id = self.builder.add(Object::new(symbol.clone()).named(name));
        made.push((symbol, id));
        Some(id)
    }

    /// Everything drawn that is no device.
    pub(crate) fn drawing(&mut self) {
        let board = self.board;
        for i in 0..board.sheets.len() {
            let Some(g) = self.drawing.sheets.get(i).copied().flatten() else {
                continue;
            };
            if let Some(sheet) = self.builder.circuit().sheets.get_mut(i) {
                sheet.paper = Some([g.paper_size.0, g.paper_size.1]);
                sheet.title_block = title_block(g);
            }
            self.labels(i, g);
            self.other_symbols(i, g);
            self.wires(i, g);
            self.graphics(i, g);
            self.sheet_boxes(i, g);
        }
    }

    fn add_on(&mut self, sheet: usize, body: impl Into<Body>, place: Option<Place>) {
        let mut object = Object::new(body);
        object.sheet = self.sheets.get(sheet).copied();
        object.place = place;
        self.builder.add(object);
    }

    fn labels(&mut self, sheet: usize, g: &'a SheetGeometry) {
        let board = self.board;
        let here = |l: &&erc_model::Label| l.sheet.index() == sheet;
        for l in board.labels.iter().filter(here) {
            let Some(at) = l.at else { continue };
            let style = match l.kind {
                LabelKind::Local | LabelKind::LocalPower => LabelStyle::Local,
                LabelKind::Global | LabelKind::Power => LabelStyle::Global,
                LabelKind::Hierarchical | LabelKind::SheetPin => LabelStyle::Sheet,
                LabelKind::Directive => LabelStyle::Directive,
            };
            let node = l.net.map(|n| self.node(Some(n), &l.text));
            let mut object = Object::new(Body::Repeat(Repeat {}));
            object.sheet = self.sheets.get(sheet).copied();
            let mut place = Place {
                x: at.x,
                y: at.y,
                ..Place::default()
            };
            let text = match l.kind {
                LabelKind::Power | LabelKind::LocalPower => {
                    let mut symbols = g.symbols.iter();
                    let symbol = symbols.find(|s| s.power && s.at == at && s.value == l.text);
                    let turned = symbol.and_then(placed);
                    symbol.zip(turned).and_then(|(s, turned)| {
                        place = turned;
                        let key = (sheet, s.uuid.as_str());
                        let terminal = |_: &str| Some("node".to_owned());
                        object.symbol = self.symbol_of(key, Some(turned), &terminal);
                        self.drawing.done.insert(key);
                        let value = s.fields.iter().find(|f| f.name == "Value" && shows(f))?;
                        Some(written(&value.text, value.text_colour))
                    })
                }
                LabelKind::SheetPin => {
                    let pin = sheet_pins(g).find(|p| p.at == at && p.name == l.text);
                    pin.map(|p| {
                        // The text runs from the edge into the box
                        place.quarter_turns = turns(opposite(p.side));
                        written(&p.text, p.text_colour)
                    })
                }
                _ => {
                    let label = drawn_label(g, l.kind, at, &l.text);
                    label.map(|d| {
                        place.quarter_turns = turns(d.runs);
                        written(&d.text, d.text_colour)
                    })
                }
            };
            let writing = text.map(|w| {
                let mut w = w.from_sheet(&place);
                if w.text == l.text {
                    w.text.clear();
                }
                w
            });
            object.place = Some(place);
            object.body = Body::Label(Label {
                text: l.text.clone(),
                node,
                style,
                direction: l.shape.as_deref().and_then(crate::direction),
                writing,
            });
            self.builder.add(object);
        }
    }

    /// Symbols that stand for no device: parts that are not fitted, holes, logos, flags.
    fn other_symbols(&mut self, sheet: usize, g: &'a SheetGeometry) {
        let board = self.board;
        for s in &g.symbols {
            let key = (sheet, s.uuid.as_str());
            if self.drawing.done.contains(&key) {
                continue;
            }
            let part = self.drawing.parts.get(&key).copied();
            let mut pins: Vec<(String, Ref)> = Vec::new();
            for number in s.pins.iter().flat_map(|p| p.numbers()) {
                let net = part
                    .and_then(|p| pin(board, p, &number))
                    .and_then(|p| board.pin(p).net);
                if net.is_some() && !pins.iter().any(|(n, _)| *n == number) {
                    let to = self.node(net, &number);
                    pins.push((number, to));
                }
            }
            let name = part.map_or(s.reference.as_str(), |p| board.part(p).designator.as_str());
            let mut object = Object::new(PartUnit {
                of: None,
                unit: s.unit.to_string(),
                pins,
            })
            .named(name);
            object.sheet = self.sheets.get(sheet).copied();
            object.place = placed(s);
            object.symbol = self.symbol_of(key, object.place, &|n| Some(n.to_owned()));
            self.builder.add(object);
            self.captions(key, None);
        }
    }

    /// The net at every point of a sheet where a pin, a label or a sheet pin is, and where a label or a sheet pin is.
    fn known_nets(&self, sheet: usize, g: &SheetGeometry) -> [BTreeMap<Pt, NetId>; 2] {
        let board = self.board;
        let mut labels = BTreeMap::new();
        let mut powers = BTreeMap::new();
        for l in board.labels.iter().filter(|l| l.sheet.index() == sheet) {
            if let (Some(at), Some(net)) = (l.at, l.net) {
                let power = matches!(l.kind, LabelKind::Power | LabelKind::LocalPower);
                let to = if power { &mut powers } else { &mut labels };
                to.insert(at, net);
            }
        }
        let mut all = labels.clone();
        for s in &g.symbols {
            let part = self.drawing.parts.get(&(sheet, s.uuid.as_str()));
            for p in &s.pins {
                let net = if s.power {
                    powers.get(&s.at).copied()
                } else {
                    let number = p.numbers().into_iter().next();
                    let pin = part.zip(number).and_then(|(id, n)| pin(board, *id, &n));
                    pin.and_then(|p| board.pin(p).net)
                };
                if let Some(net) = net {
                    all.insert(p.at, net);
                }
            }
        }
        [all, labels]
    }

    /// The net of each wire of a sheet.
    ///
    /// Wires join where their ends meet and at a junction. A label joins a wire that runs through its point, a pin only
    /// one that ends there.
    fn wire_nets(&self, sheet: usize, g: &SheetGeometry) -> Vec<Option<NetId>> {
        let [at_end, on_wire] = self.known_nets(sheet, g);
        let mut nets: Vec<Option<NetId>> = Vec::with_capacity(g.wires.len());
        let mut meeting: HashMap<Pt, Vec<usize>> = HashMap::new();
        for (i, w) in g.wires.iter().enumerate() {
            let mut through = on_wire.iter().filter(|(p, _)| w.segment().contains(**p));
            let end = at_end.get(&w.a).or_else(|| at_end.get(&w.b));
            nets.push(end.or_else(|| through.next().map(|(_, n)| n)).copied());
            meeting.entry(w.a).or_default().push(i);
            meeting.entry(w.b).or_default().push(i);
        }
        for j in &g.junctions {
            let on = g.wires.iter().enumerate();
            let on = on.filter(|(_, w)| w.segment().contains(*j)).map(|(i, _)| i);
            meeting.insert(*j, on.collect());
        }
        // What is known spreads from wire to wire
        let mut open: Vec<usize> = (0..nets.len()).filter(|i| nets[*i].is_some()).collect();
        while let Some(i) = open.pop() {
            let w = &g.wires[i];
            let junctions = g.junctions.iter().filter(|j| w.segment().contains(**j));
            for at in junctions.chain([&w.a, &w.b]) {
                for next in meeting.get(at).into_iter().flatten() {
                    if nets[*next].is_none() {
                        nets[*next] = nets[i];
                        open.push(*next);
                    }
                }
            }
        }
        nets
    }

    fn wires(&mut self, sheet: usize, g: &SheetGeometry) {
        let nets = self.wire_nets(sheet, g);
        let at_end = |p: Pt| g.wires.iter().position(|w| w.a == p || w.b == p);
        let mut lines: Vec<(&DrawnWire, Option<NetId>, bool)> = Vec::new();
        lines.extend(g.wires.iter().zip(&nets).map(|(w, n)| (w, *n, false)));
        lines.extend(g.buses.iter().map(|w| (w, None, true)));
        for e in &g.bus_entries {
            // One end is on the bus, the other on a wire
            let wire = at_end(e.a).or_else(|| at_end(e.b));
            lines.push((e, wire.and_then(|w| nets.get(w).copied().flatten()), false));
        }
        for (w, net, bus) in lines {
            let node = net.map(|n| self.node(Some(n), ""));
            let pen = pen(&w.stroke).filter(|p| *p != Pen::default());
            let points = vec![[w.a.x, w.a.y], [w.b.x, w.b.y]];
            let wire = Wire {
                node,
                points,
                bus,
                pen,
            };
            self.add_on(sheet, wire, None);
        }
        for j in &g.junctions {
            let on = g.wires.iter().position(|w| w.segment().contains(*j));
            let net = on.and_then(|w| nets.get(w).copied().flatten());
            let node = net.map(|n| self.node(Some(n), ""));
            self.add_on(sheet, Junction { node }, Some(standing(*j)));
        }
        let board = self.board;
        let here = |n: &&erc_model::NoConnect| n.sheet == SheetId::from_index(sheet);
        for n in board.no_connects.iter().filter(here) {
            let pin = n.pin.map(|p| board.pin(p));
            let node = pin.map(|p| {
                let alone = format!("{}.{}", board.part(p.part).designator, p.number);
                self.node(p.net, &alone)
            });
            self.add_on(sheet, NoConnect { node }, Some(standing(n.at)));
        }
    }

    fn graphics(&mut self, sheet: usize, g: &SheetGeometry) {
        let texts = g.texts.iter().map(|t| vec![text_mark(t)]);
        let boxes = g.text_boxes.iter().map(|b| text_box(b).to_vec());
        let tables = g
            .tables
            .iter()
            .map(|t| t.cells.iter().flat_map(text_box).collect());
        let shapes = g.graphics.iter().chain(&g.rule_areas);
        let shapes = shapes.map(|s| figure(s).into_iter().collect());
        let all: Vec<Vec<Mark>> = texts.chain(boxes).chain(tables).chain(shapes).collect();
        for marks in all.into_iter().filter(|m| !m.is_empty()) {
            self.add_on(sheet, Graphic { marks }, None);
        }
    }

    fn sheet_boxes(&mut self, sheet: usize, g: &SheetGeometry) {
        let board = self.board;
        for s in &g.sheets {
            let child = board.sheets.iter().position(|c| {
                c.parent == Some(SheetId::from_index(sheet))
                    && c.uuid_path.rsplit('/').next() == Some(s.uuid.as_str())
            });
            let opens = child.and_then(|i| self.sheets.get(i)).copied();
            let mut marks = vec![Mark {
                figure: Figure::Rect(corners(&s.rect)),
                pen: Some(Pen::default()),
                fill: Fill::Empty,
            }];
            let fields = s.fields.iter().filter(|f| shows(f));
            marks.extend(fields.map(|f| written(&f.text, f.text_colour)).map(plain));
            let body = SheetBox {
                opens: opens.map(SheetRef::Id),
                marks,
            };
            self.add_on(sheet, body, None);
        }
    }
}

fn pin(board: &Board, part: PartId, number: &str) -> Option<PinId> {
    let mut pins = board.part(part).pins.iter();
    pins.find(|p| board.pin(**p).number == number).copied()
}

fn drawn_label<'a>(
    g: &'a SheetGeometry,
    kind: LabelKind,
    at: Pt,
    text: &str,
) -> Option<&'a DrawnLabel> {
    let here = |l: &&DrawnLabel| l.kind == kind && l.at == at;
    let mut all = g.labels.iter().filter(here);
    all.clone().find(|l| l.text.text == text).or(all.next())
}

fn sheet_pins(g: &SheetGeometry) -> impl Iterator<Item = &DrawnSheetPin> {
    g.sheets.iter().flat_map(|s| &s.pins)
}

fn shows(f: &DrawnField) -> bool {
    !f.hidden && !f.text.text.is_empty()
}

fn standing(at: Pt) -> Place {
    Place {
        x: at.x,
        y: at.y,
        ..Place::default()
    }
}

/// Where a symbol of the geometry stands.
fn placed(s: &DrawnSymbol) -> Option<Place> {
    place(&Placement {
        at: s.at,
        rotation: s.rotation.into(),
        mirror: s.mirror,
    })
}

/// The quarter turns that take a text from rightwards to this direction.
fn turns(d: Dir) -> u8 {
    match d {
        Dir::Right => 0,
        Dir::Up => 1,
        Dir::Left => 2,
        Dir::Down => 3,
    }
}

fn opposite(d: Dir) -> Dir {
    match d {
        Dir::Right => Dir::Left,
        Dir::Up => Dir::Down,
        Dir::Left => Dir::Right,
        Dir::Down => Dir::Up,
    }
}

/// What the title block says, without its empty entries.
fn title_block(g: &SheetGeometry) -> Vec<(String, String)> {
    let t = &g.title_block;
    let named = [
        ("title", &t.title),
        ("date", &t.date),
        ("rev", &t.rev),
        ("company", &t.company),
    ];
    let named = named.map(|(name, text)| (name.to_owned(), text.clone()));
    let comments = t.comments.iter();
    let comments = comments.map(|(n, text)| (format!("comment{n}"), text.clone()));
    let all = named.into_iter().chain(comments);
    all.filter(|(_, text)| !text.is_empty()).collect()
}

fn point(p: Pt) -> Point {
    [p.x, p.y]
}

fn corners(r: &Rect) -> [Point; 2] {
    [point(r.min), point(r.max)]
}

fn colour(c: erc_model::geometry::Colour) -> Colour {
    Colour([c.r, c.g, c.b, (c.a.clamp(0.0, 1.0) * 255.0).round() as u8])
}

/// `None` for a shape without a line.
fn pen(s: &Stroke) -> Option<Pen> {
    let named = Dash::ALL.iter().find(|(w, _)| *w == s.style);
    (s.width >= 0).then(|| Pen {
        width: s.width,
        dash: named.map(|(_, d)| *d).unwrap_or_default(),
        colour: s.colour.map(colour),
    })
}

fn written(t: &Text, own: Option<erc_model::geometry::Colour>) -> Writing {
    let (height, width) = t.size;
    Writing {
        text: if t.markup.is_empty() {
            t.text.clone()
        } else {
            t.markup.clone()
        },
        at: point(t.at),
        upwards: t.vertical,
        size: [width, height],
        bold: t.bold,
        italic: t.italic,
        along: match t.halign {
            HAlign::Left => Along::Left,
            HAlign::Center => Along::Middle,
            HAlign::Right => Along::Right,
        },
        across: match t.valign {
            VAlign::Top => Across::Top,
            VAlign::Center => Across::Middle,
            VAlign::Bottom => Across::Bottom,
        },
        colour: own.map(colour),
    }
}

/// A text as a figure.
fn plain(w: Writing) -> Mark {
    Mark {
        figure: Figure::Text(w),
        pen: Some(Pen::default()),
        fill: Fill::Empty,
    }
}

fn text_mark(t: &DrawnText) -> Mark {
    plain(written(&t.text, t.text_colour))
}

fn text_box(b: &DrawnTextBox) -> [Mark; 2] {
    let frame = Mark {
        figure: Figure::Rect(corners(&b.rect)),
        pen: pen(&b.stroke),
        fill: b.fill.map_or(Fill::Empty, |c| Fill::Colour(colour(c))),
    };
    [frame, plain(written(&b.text, b.text_colour))]
}

/// A figure of a sheet; `None` for one with too few points.
fn figure(g: &DrawnGraphic) -> Option<Mark> {
    let points: Vec<Point> = g.points.iter().map(|p| point(*p)).collect();
    let figure = match (g.kind.as_str(), points.as_slice()) {
        ("rectangle", _) => Figure::Rect(corners(&g.bbox)),
        ("circle", _) => {
            let [[x0, y0], [x1, y1]] = corners(&g.bbox);
            Figure::Circle {
                centre: [x0.midpoint(x1), y0.midpoint(y1)],
                radius: (x1 - x0) / 2,
            }
        }
        ("arc", &[start, middle, end]) => Figure::Arc([start, middle, end]),
        ("bezier", &[start, first, second, end]) => Figure::Curve([start, first, second, end]),
        (_, []) => return None,
        _ => Figure::Path(points),
    };
    Some(Mark {
        figure,
        pen: pen(&g.stroke),
        fill: g.fill.map_or(Fill::Empty, |c| Fill::Colour(colour(c))),
    })
}

fn shape(s: &DrawnShape) -> Mark {
    let figure = match &s.outline {
        Outline::Rect(r) => Figure::Rect(corners(r)),
        Outline::Circle { centre, radius } => Figure::Circle {
            centre: point(*centre),
            radius: *radius,
        },
        Outline::Arc { start, mid, end } => Figure::Arc([*start, *mid, *end].map(point)),
        Outline::Polyline(p) => Figure::Path(p.iter().map(|p| point(*p)).collect()),
        Outline::Bezier(p) => Figure::Curve(p.map(point)),
    };
    Mark {
        figure,
        pen: pen(&s.stroke),
        fill: match s.fill {
            ShapeFill::None => Fill::Empty,
            ShapeFill::Outline => Fill::Line,
            ShapeFill::Background => Fill::Ground,
            ShapeFill::Colour(c) => Fill::Colour(colour(c)),
        },
    }
}

/// The symbol as it stands at the origin, without a turn and a mirror.
fn symbol(s: &DrawnSymbol, place: &Place, terminal: &dyn Fn(&str) -> Option<String>) -> Symbol {
    let mut contacts = Vec::new();
    for p in &s.pins {
        let text = |t: &Option<Text>, shown: bool| {
            let t = t.as_ref().filter(|_| shown && !p.hidden)?;
            Some(written(t, None))
        };
        // A stacked pin has several numbers and is drawn once
        for (i, number) in p.numbers().iter().enumerate() {
            let contact = Contact {
                terminal: terminal(number).unwrap_or_default(),
                at: point(p.at),
                root: point(p.root()),
                hidden: p.hidden,
                name: text(&p.name_text, i == 0 && p.name_box.is_some()),
                number: text(&p.number_text, i == 0 && p.number_box.is_some()),
            };
            contacts.push(contact.from_sheet(place));
        }
    }
    let shapes = s.graphics.iter().map(shape);
    let texts = s.texts.iter().map(text_mark);
    let marks = shapes.chain(texts).map(|m| Mark {
        figure: m.figure.from_sheet(place),
        ..m
    });
    Symbol {
        contacts,
        marks: marks.collect(),
    }
}
