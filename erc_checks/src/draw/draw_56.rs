//! `DRAW-56` Net in pieces where a wire would do: a small part joined by a label to another piece of its net on the
//! same sheet, where a wire, with the part moved if need be, would join them

use super::draw_52;
use super::links::{Placed, groups, placed};
use super::near::Index;
use super::wiring::{Away, GRID, Wiring, stays, window};
use super::{
    CLEARANCE_PART, CLEARANCE_POWER, CLEARANCE_TEXT, STEP, W_BEND, W_CROSS, W_CROSS_NEAR, W_LEN,
    location, sheet_subject,
};
use crate::meta::*;
use crate::units::Units;
use crate::{Ctx, Finding};
use draw_check::{End, Route, Score, Segment};
use erc_analysis::power::{NameRole, read_name};
use erc_analysis::scene::{Item, ItemKind, PinRef, Scene};
use erc_model::design::{EcadPinType, LabelKind};
use erc_model::geometry::{Dir, DrawnSymbol, Rect};
use erc_model::{NetId, PartId, Pt};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub struct Draw56;

const PLACES_MAX: Param = Param {
    name: "places_max",
    default: 3.0,
    unit: "",
    doc: "most places a net joins on its sheet and still wants wires; more is a bus or a shared line, a label by right",
    choices: &[],
};

const CAPS_MAX: Param = Param {
    name: "caps_max",
    default: 3.0,
    unit: "",
    doc: "most capacitors from a rail to ground on a sheet that are always wired to the supply pin; more are wired \
          only where a route is free as drawn, else they may stand as a block of their own",
    choices: &[],
};

const COST_MAX: Param = Param {
    name: "cost_max",
    default: 20.0,
    unit: "",
    doc: "routing cost above which the part is moved to its partner rather than wired where it stands",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-56",
    category: "DRAW",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[Need::Geometry, Need::PartClasses],
    overlaps: &["DRAW-52", "DRAW-54"],
    params: &[
        PLACES_MAX,
        CAPS_MAX,
        COST_MAX,
        W_LEN,
        W_BEND,
        W_CROSS,
        W_CROSS_NEAR,
        STEP,
        CLEARANCE_PART,
        CLEARANCE_POWER,
        CLEARANCE_TEXT,
    ],
};

/// The settings of one run
struct Limits {
    parts_max: usize,
    pins_max: usize,
    places_max: usize,
    caps_max: usize,
    cost_max: f64,
}

/// What every join of a run reads
struct Run<'r, 's, 'a> {
    sheet: &'r Sheet<'s, 'a>,
    wiring: &'r Wiring,
    limits: &'r Limits,
    units: Units,
}

/// What a tie is joined to
#[derive(Clone, Copy, PartialEq, Eq)]
enum Want {
    /// Any pin or wire of a piece of its net
    Piece,
    /// A supply pin of the rail; `routed`: only where a route is free as drawn
    Supply { routed: bool },
}

/// A sheet with its parts sorted into groups and its ties by name
struct Sheet<'s, 'a> {
    scene: &'s Index<'s, 'a>,
    parts: Vec<Placed>,
    groups: Vec<Vec<usize>>,
    /// The ties each signal label name or power symbol name is on
    by_name: BTreeMap<String, Vec<usize>>,
    /// Those of them with a supply pin of a part
    supplies: BTreeMap<String, Vec<usize>>,
    /// The placed symbols of each reference, by index into `parts`
    by_reference: BTreeMap<&'a str, Vec<usize>>,
    /// Which place each tie is: the group of a part on it, or the tie itself for a label or a port alone
    place: Vec<usize>,
    /// Whether each tie has a power or ground symbol
    powered: Vec<bool>,
}

impl<'s, 'a> Sheet<'s, 'a> {
    fn of(cx: &Ctx, scene: &'s Index<'s, 'a>) -> Self {
        let parts = placed(cx, scene);
        let groups = groups(&parts);
        let mut group_of = BTreeMap::new();
        for (k, g) in groups.iter().enumerate() {
            for i in g {
                group_of.insert(parts[*i].symbol, k);
            }
        }
        let mut by_name: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut supplies: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for t in 0..scene.ties.len() {
            let supplied = supplied(scene, t);
            for name in names(scene, t) {
                if supplied {
                    supplies.entry(name.clone()).or_default().push(t);
                }
                by_name.entry(name).or_default().push(t);
            }
        }
        let g = scene.geometry;
        let mut by_reference: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (i, p) in parts.iter().enumerate() {
            let reference = g.symbols[p.symbol].reference.as_str();
            by_reference.entry(reference).or_default().push(i);
        }
        let place = scene.ties.iter().enumerate().map(|(t, tie)| {
            let parts = tie.pins.iter().filter(|p| !g.symbols[p.symbol].power);
            let on = parts.filter_map(|p| group_of.get(&p.symbol));
            on.min().copied().unwrap_or(groups.len() + t)
        });
        Sheet {
            place: place.collect(),
            powered: (0..scene.ties.len()).map(|t| powered(scene, t)).collect(),
            supplies,
            by_reference,
            scene,
            parts,
            groups,
            by_name,
        }
    }

    /// The other ties without a power symbol that carry one of `tie`'s names; `None` when they and `tie` are more than
    /// `places_max` places
    fn pieces(&self, tie: usize, places_max: usize) -> Option<Vec<usize>> {
        let names = names(self.scene, tie);
        let on = names.iter().filter_map(|n| self.by_name.get(n)).flatten();
        let mut out: BTreeSet<usize> = BTreeSet::new();
        let mut places = BTreeSet::from([self.place[tie]]);
        for t in on.filter(|t| **t != tie && !self.powered[**t]) {
            places.insert(self.place[*t]);
            if places.len() > places_max {
                return None;
            }
            out.insert(*t);
        }
        Some(out.into_iter().collect())
    }

    /// The other ties on this sheet that carry one of `tie`'s names and a supply pin of a part
    fn supplies(&self, tie: usize) -> Vec<usize> {
        let names = names(self.scene, tie);
        let on = names.iter().filter_map(|n| self.supplies.get(n)).flatten();
        let out: BTreeSet<usize> = on.copied().filter(|t| *t != tie).collect();
        out.into_iter().collect()
    }
}

/// The names a tie carries: its signal labels and its power symbols
fn names(scene: &Scene, tie: usize) -> BTreeSet<String> {
    let g = scene.geometry;
    let t = &scene.ties[tie];
    let labels = t.labels.iter().map(|l| &g.labels[*l]).filter(|l| {
        matches!(
            l.kind,
            LabelKind::Local | LabelKind::Global | LabelKind::Hierarchical
        )
    });
    let power = t
        .pins
        .iter()
        .map(|p| &g.symbols[p.symbol])
        .filter(|s| s.power);
    labels
        .map(|l| l.text.text.clone())
        .chain(power.map(|s| s.value.clone()))
        .collect()
}

/// Whether a tie has a power or ground symbol
fn powered(scene: &Scene, tie: usize) -> bool {
    let g = scene.geometry;
    scene.ties[tie]
        .pins
        .iter()
        .any(|p| g.symbols[p.symbol].power)
}

fn role(name: &str) -> NameRole {
    read_name(name, false).role
}

/// A net of a group to join: its tie, the name it is joined by, the pieces it may join and what it wants of them
#[derive(Clone)]
struct Ask {
    tie: usize,
    name: String,
    partners: Vec<usize>,
    want: Want,
}

/// What a group of small parts needs, one entry per tie joined by a label
struct Join {
    tie: usize,
    name: String,
    /// The piece it joins, named for a person
    partner: String,
    how: How,
}

enum How {
    /// A free route as drawn, ending on this pin or wire
    Wire { route: Route, to: String },
    /// The wire from the pin once the group is moved to its [`Place`]
    Moved {
        pin: String,
        route: Route,
        to: String,
    },
    /// No route and no place beside the partner that keeps the margins: room to make beside these pins
    Room { to: String },
}

/// Where one symbol of the group goes, the rest of the group with it
struct Place {
    symbol: usize,
    at: Pt,
    rotation: i32,
}

/// A route where the group stands: the route, what it lands on, whom it reaches
type Wired = (Route, String, String);

/// The wire from a moved pin: the pin's symbol and number, the route, what it lands on
type Lead = (usize, String, Route, String);

/// The ends a wire from `tie` may start at: its small parts' pins, leaving outward, and its wires
fn starts(scene: &Scene, tie: usize) -> Vec<End> {
    let g = scene.geometry;
    let t = &scene.ties[tie];
    let pins = t.pins.iter().map(|p| &g.symbols[p.symbol].pins[p.pin]);
    let wires = t.wires.iter().map(|w| End::On(g.wires[*w].segment()));
    pins.map(|p| End::Point(p.at, Some(p.outward)))
        .chain(wires)
        .collect()
}

/// The ends a wire to `tie` may reach: the pins of parts on it (or only its supply pins), arriving against the pin;
/// its wires; a label or port alone, from its wire side
fn goals(scene: &Scene, tie: usize, supply_only: bool) -> Vec<End> {
    let g = scene.geometry;
    let t = &scene.ties[tie];
    let mut out: Vec<End> = Vec::new();
    for p in &t.pins {
        let s = &g.symbols[p.symbol];
        let pin = &s.pins[p.pin];
        if !s.power && (!supply_only || pin.etype == EcadPinType::PowerIn) {
            out.push(End::Point(pin.at, Some(pin.outward.opposite())));
        }
    }
    out.extend(t.wires.iter().map(|w| End::On(g.wires[*w].segment())));
    if t.pins.is_empty() && t.wires.is_empty() {
        out.extend(t.labels.iter().map(|l| {
            let l = &g.labels[*l];
            End::Point(l.at, Some(l.runs))
        }));
    }
    out
}

/// What a route's end lands on, named for a person: a pin, or a wire of the piece it joins
fn landing(scene: &Scene, ties: &[usize], end: Pt, units: Units) -> String {
    let g = scene.geometry;
    for t in ties {
        for p in &scene.ties[*t].pins {
            let s = &g.symbols[p.symbol];
            if !s.power && s.pins[p.pin].at == end {
                return format!("{}.{}", s.reference, s.pins[p.pin].number);
            }
        }
    }
    let on = |t: &&usize| {
        scene.ties[**t]
            .wires
            .iter()
            .any(|w| g.wires[*w].segment().contains(end))
    };
    let whose = ties
        .iter()
        .find(on)
        .map_or_else(String::new, |t| format!(" of {}", piece_name(scene, *t)));
    format!("the wire{whose} at {}", units.xy(end.x, end.y))
}

/// A partner piece, named for a person: its largest part, else the sheet pin its wire ends on, else its port
fn piece_name(scene: &Scene, tie: usize) -> String {
    let g = scene.geometry;
    let t = &scene.ties[tie];
    let mut parts: Vec<&DrawnSymbol> = t
        .pins
        .iter()
        .map(|p| &g.symbols[p.symbol])
        .filter(|s| !s.power)
        .collect();
    parts.sort_by(|a, b| {
        (b.pins.len().cmp(&a.pins.len()))
            .then_with(|| erc_model::natural_cmp(&a.reference, &b.reference))
    });
    if let Some(first) = parts.first() {
        return first.reference.clone();
    }
    let ends: Vec<Pt> = t
        .wires
        .iter()
        .flat_map(|w| [g.wires[*w].a, g.wires[*w].b])
        .collect();
    let sheet_pin = g
        .sheets
        .iter()
        .flat_map(|s| s.pins.iter().map(move |p| (s, p)))
        .find(|(_, p)| ends.contains(&p.at));
    if let Some((s, p)) = sheet_pin {
        return format!("sheet {} pin {}", s.name, p.name);
    }
    t.labels
        .iter()
        .map(|l| &g.labels[*l])
        .find(|l| l.kind == LabelKind::Hierarchical)
        .map_or_else(
            || "its label".to_owned(),
            |l| format!("port {}", l.text.text),
        )
}

/// A direction turned clockwise on the sheet, `k` quarter turns
fn turned(d: Dir, k: u8) -> Dir {
    (0..k).fold(d, |d, _| match d {
        Dir::Right => Dir::Down,
        Dir::Down => Dir::Left,
        Dir::Left => Dir::Up,
        Dir::Up => Dir::Right,
    })
}

/// A move: quarter turns clockwise about `from`, then `from` onto `to`
#[derive(Clone, Copy)]
struct Shift {
    from: Pt,
    to: Pt,
    k: u8,
}

impl Shift {
    fn pt(self, p: Pt) -> Pt {
        let (mut x, mut y) = (p.x - self.from.x, p.y - self.from.y);
        for _ in 0..self.k {
            (x, y) = (-y, x);
        }
        Pt::new(self.to.x + x, self.to.y + y)
    }

    /// A drawn box turned and moved; a text keeps its size and turns about its centre
    fn rect(self, item: &Item) -> Rect {
        if item.kind.is_text() {
            let c = self.pt(item.rect.center());
            let (hw, hh) = (item.rect.width() / 2, item.rect.height() / 2);
            Rect::of(Pt::new(c.x - hw, c.y - hh), Pt::new(c.x + hw, c.y + hh))
        } else {
            Rect::of(self.pt(item.rect.min), self.pt(item.rect.max))
        }
    }
}

/// How far from the partner's pin or label a moved pin may stand, in grid steps
const RING: i64 = 8;

/// Most moves that fit whose wire is routed before the group is given up
const ROUTES_MAX: usize = 24;

/// Most supply pins a capacitor is tried beside, nearest first
const SERVES_MAX: usize = 3;

/// Moves that fit tried after the first that routes, for a cheaper wire
const RIVALS: usize = 8;

/// A place to try for the moved pin
struct Try {
    /// Grid steps from the contact, the moved distance: nearest first
    key: (i64, i64),
    pin: PinRef,
    shift: Shift,
}

/// Where the group could move so that short wires join all its nets: positions around each of `contacts`, a pin or
/// label of a partner, with the group's pin on a net that partner takes there, in each quarter turn, nearest first.
/// Of the first that keep their margins and route every net under the cost limit, the cheapest wires in all
fn movement(
    run: &Run,
    members: &[usize],
    asks: &[Ask],
    contacts: &[(Pt, usize)],
) -> Option<(Place, Vec<Lead>)> {
    let sheet = run.sheet;
    let scene = sheet.scene;
    let g = scene.geometry;
    let symbols: Vec<usize> = members.iter().map(|i| sheet.parts[*i].symbol).collect();
    let ties: Vec<usize> = asks.iter().map(|a| a.tie).collect();
    let partners: Vec<usize> = asks
        .iter()
        .flat_map(|a| a.partners.iter().copied())
        .collect();
    let carried: Vec<usize> = members
        .iter()
        .flat_map(|i| sheet.parts[*i].pins.iter().map(|(t, _)| *t))
        .filter(|t| !ties.contains(t) && sheet.powered[*t])
        .collect();
    let away = Away {
        ties: &carried,
        symbols: &symbols,
        gone: &[],
    };
    let group = away.items(scene);
    let span = Rect::around(group.iter().flat_map(|i| [i.rect.min, i.rect.max]))?;
    let near = Rect::around(contacts.iter().map(|(p, _)| *p))?;
    let stays = Standing {
        run,
        away: &away,
        ties: &ties,
        partners: &partners,
        extent: span.width().max(span.height()),
        near,
    };
    let mut tries: Vec<Try> = Vec::new();
    for (c, at) in contacts {
        let leads = asks.iter().filter(|a| a.partners.contains(at));
        let mine = leads.flat_map(|a| &scene.ties[a.tie].pins);
        let mut fixed: Option<Vec<&Item>> = None;
        for p in mine.filter(|p| symbols.contains(&p.symbol)) {
            let fixed = fixed.get_or_insert_with(|| stays.about(*c));
            for k in 0..4u8 {
                tries.extend(stays.free(&group, fixed, *c, *p, k));
            }
        }
    }
    tries.sort_by_key(|t| (t.key, t.pin, t.shift.k, t.shift.to.x, t.shift.to.y));
    let mut fitted = 0;
    let mut best: Option<(usize, f64, &Try, Vec<Lead>)> = None;
    for t in &tries {
        let solid = group.iter().filter(|i| !i.kind.is_text());
        let moved: Vec<Rect> = solid.map(|i| t.shift.rect(i)).collect();
        fitted += 1;
        let done = best.as_ref().is_some_and(|(at, ..)| fitted > at + RIVALS);
        if fitted > ROUTES_MAX || done {
            break;
        }
        let Some(leads) = wire_moved(run, &away, &moved, asks, &t.shift) else {
            continue;
        };
        let cost: f64 = leads.iter().map(|(_, _, r, _)| r.score.cost).sum();
        if best.as_ref().is_none_or(|(_, c, ..)| cost < *c) {
            best = Some((fitted, cost, t, leads));
        }
        if cost == 0.0 {
            break;
        }
    }
    let (_, _, t, leads) = best?;
    // Named by the symbol the first wire starts from
    let symbol = leads.first().map_or(t.pin.symbol, |l| l.0);
    let s = &g.symbols[symbol];
    let place = Place {
        symbol,
        at: t.shift.pt(s.at),
        rotation: (s.rotation - 90 * t.shift.k as i32).rem_euclid(360),
    };
    Some((place, leads))
}

/// What stays on the sheet while a group moves
struct Standing<'r, 's, 'a> {
    run: &'r Run<'r, 's, 'a>,
    away: &'r Away<'r>,
    /// The group's ties to join, and the pieces they join
    ties: &'r [usize],
    partners: &'r [usize],
    /// The longer side of the group's box
    extent: i64,
    /// The box around every contact
    near: Rect,
}

impl<'s> Standing<'_, 's, '_> {
    /// The items in the way of the group at a place around the contact `c`: all but its own, and the partners' local
    /// labels, which give way to it
    fn about(&self, c: Pt) -> Vec<&'s Item> {
        let scene = self.run.sheet.scene;
        let wiring = self.run.wiring;
        let reach = self.extent + RING * GRID + wiring.margin(ItemKind::Body);
        let near = self.near.grown(reach * 2);
        // A moved item ends no farther from the group's pin than twice the group's longer side
        let around = 2 * self.extent + (RING + 1) * GRID + wiring.margin_max();
        let items = scene.items_near(Rect::of(c, c).grown(around)).into_iter();
        items
            .map(|i| &scene.scene().items[i])
            .filter(|i| i.rect.overlaps(near) && !self.away.has(i))
            .filter(|i| !i.tie.is_some_and(|t| self.ties.contains(&t)))
            .filter(|i| !(self.partner(i) && i.kind == ItemKind::Label && !stays(scene, i)))
            .collect()
    }

    fn partner(&self, item: &Item) -> bool {
        item.tie.is_some_and(|t| self.partners.contains(&t))
    }

    /// The places around the contact `c` where the group, turned `k` times about its pin, keeps its margins to
    /// everything in `fixed`; the partners' wires may meet the moved pins on the nets joined
    fn free(&self, group: &[&Item], fixed: &[&Item], c: Pt, pin: PinRef, k: u8) -> Vec<Try> {
        let g = self.run.sheet.scene.geometry;
        let wiring = self.run.wiring;
        let drawn = &g.symbols[pin.symbol].pins[pin.pin];
        let from = drawn.at;
        // As the group would stand with its pin on the contact
        let on = Shift { from, to: c, k };
        let rects: Vec<Rect> = group.iter().map(|i| on.rect(i)).collect();
        let (dx, dy) = turned(drawn.outward, k).step();
        let lead = Rect::of(c, Pt::new(c.x + dx * GRID, c.y + dy * GRID));
        let mut blocked = Ring::default();
        for f in fixed {
            let partner = self.partner(f);
            if !partner && !f.kind.is_text() {
                blocked.meet(lead, f.rect);
            }
            for (r, i) in rects.iter().zip(group) {
                let joins = i.tie.is_some_and(|t| self.ties.contains(&t));
                if partner && f.kind.is_wire() && joins {
                    continue;
                }
                let m = wiring.margin(i.kind).max(wiring.margin(f.kind));
                blocked.meet(r.grown(m), f.rect);
            }
        }
        let places = blocked.open().map(|(dx, dy)| {
            let to = Pt::new(c.x + dx * GRID, c.y + dy * GRID);
            let moved = (to.x - from.x).abs() + (to.y - from.y).abs();
            Try {
                key: (dx.abs() + dy.abs(), moved),
                pin,
                shift: Shift { from, to, k },
            }
        });
        places.collect()
    }
}

/// The grid points up to [`RING`] steps from a contact each way, and which of them are taken
struct Ring([[bool; Ring::SIDE]; Ring::SIDE]);

impl Default for Ring {
    fn default() -> Self {
        Ring([[false; Ring::SIDE]; Ring::SIDE])
    }
}

impl Ring {
    const SIDE: usize = 2 * RING as usize + 1;

    /// Takes the points where the box `r`, moved from the contact to them, overlaps `fixed`
    fn meet(&mut self, r: Rect, fixed: Rect) {
        // The steps s with lo < s * GRID < hi, as places in the ring
        let steps = |lo: i64, hi: i64| {
            let first = lo.div_euclid(GRID) + 1;
            let last = -(-hi).div_euclid(GRID) - 1;
            let clip = |s: i64| (s.clamp(-RING - 1, RING + 1) + RING) as isize;
            (clip(first).max(0) as usize)..((clip(last) + 1).clamp(0, Self::SIDE as isize) as usize)
        };
        let rows = steps(fixed.min.y - r.max.y, fixed.max.y - r.min.y);
        for column in steps(fixed.min.x - r.max.x, fixed.max.x - r.min.x) {
            for row in rows.clone() {
                self.0[column][row] = true;
            }
        }
    }

    /// The points not taken, in grid steps from the contact
    fn open(&self) -> impl Iterator<Item = (i64, i64)> {
        let columns = (-RING..=RING).zip(&self.0);
        columns.flat_map(|(dx, column)| {
            let rows = (-RING..=RING).zip(column).filter(|(_, taken)| !**taken);
            rows.map(move |(dy, _)| (dx, dy))
        })
    }
}

/// The wires from the moved group's pins to each net's partners, on the sheet with the group at its new place, each
/// crossing those routed before it at a cost, and none running through a `moved` box; `None` when one has no route
fn wire_moved(
    run: &Run,
    away: &Away,
    moved: &[Rect],
    asks: &[Ask],
    shift: &Shift,
) -> Option<Vec<Lead>> {
    let scene = run.sheet.scene;
    let g = scene.geometry;
    let mut drawn: Vec<Route> = Vec::new();
    let mut out = Vec::new();
    for a in asks {
        let pins: Vec<(PinRef, Pt, Dir)> = scene.ties[a.tie]
            .pins
            .iter()
            .filter(|p| away.symbols.contains(&p.symbol))
            .map(|p| {
                let pin = &g.symbols[p.symbol].pins[p.pin];
                (*p, shift.pt(pin.at), turned(pin.outward, shift.k))
            })
            .collect();
        let to: Vec<End> = a
            .partners
            .iter()
            .flat_map(|p| goals(scene, *p, a.want != Want::Piece))
            .collect();
        let meets = |(_, at, out): &(PinRef, Pt, Dir)| {
            let (dx, dy) = out.step();
            let ahead = |q: Pt| (q.x - at.x) * dx + (q.y - at.y) * dy > 0;
            to.iter().any(|e| match e {
                End::On(s) => (s.a == *at && ahead(s.b)) || (s.b == *at && ahead(s.a)),
                End::Point(..) => false,
            })
        };
        let route = match pins.iter().find(|p| meets(p)) {
            Some((_, at, _)) => Route {
                points: vec![*at],
                score: Score::default(),
            },
            None => {
                let from: Vec<End> = pins
                    .iter()
                    .map(|(_, at, d)| End::Point(*at, Some(*d)))
                    .collect();
                let points = to.iter().flat_map(|e| match e {
                    End::Point(p, _) => vec![*p],
                    End::On(s) => vec![s.a, s.b],
                });
                let anchor = pins.first()?.1;
                let w = window(scene, points.chain(pins.iter().map(|p| p.1)))?;
                let area = run.wiring.reached(w, &from, &to, run.limits.cost_max)?;
                let mut ties = vec![a.tie];
                ties.extend(&a.partners);
                let mut map = run.wiring.map(scene, &ties, away, area, anchor)?;
                for r in moved {
                    map.block(*r);
                }
                for r in &drawn {
                    for s in r.points.windows(2) {
                        map.wire(Segment::new(s[0], s[1]));
                    }
                }
                map.route(&run.wiring.weights, &from, &to, run.limits.cost_max)?
            }
        };
        let start = *route.points.first()?;
        let pin = pins.iter().find(|p| p.1 == start).or(pins.first())?.0;
        let number = g.symbols[pin.symbol].pins[pin.pin].number.clone();
        let end = *route.points.last()?;
        let lands = landing(scene, &a.partners, end, run.units);
        drawn.push(route.clone());
        out.push((pin.symbol, number, route, lands));
    }
    Some(out)
}

/// The free route from the ask's tie to its partners as drawn, with what it lands on and whose that is
fn in_place(run: &Run, a: &Ask) -> Option<Wired> {
    let scene = run.sheet.scene;
    let from = starts(scene, a.tie);
    let to: Vec<End> = a
        .partners
        .iter()
        .flat_map(|p| goals(scene, *p, a.want != Want::Piece))
        .collect();
    let point = |e: &End| match e {
        End::Point(p, _) => vec![*p],
        End::On(s) => vec![s.a, s.b],
    };
    let anchor = from.iter().flat_map(point).next()?;
    let w = window(scene, from.iter().chain(&to).flat_map(point))?;
    let area = run.wiring.reached(w, &from, &to, run.limits.cost_max)?;
    let mut ties = vec![a.tie];
    ties.extend(&a.partners);
    let map = run
        .wiring
        .map(scene, &ties, &Away::default(), area, anchor)?;
    let route = map.route(&run.wiring.weights, &from, &to, run.limits.cost_max)?;
    let end = *route.points.last()?;
    let lands = landing(scene, &a.partners, end, run.units);
    Some((route, lands, whom(scene, &a.partners, end)))
}

/// How a group's nets are best joined: each by a free route where every one has one; else the group moved once,
/// beside the block that all its nets reach where one does, with a wire for each; else the routes there are and
/// room to make for the rest. A net that wants a route as drawn and has none is left out.
fn plan(run: &Run, members: &[usize], asks: Vec<Ask>) -> (Vec<Join>, Option<Place>) {
    let sheet = run.sheet;
    let scene = sheet.scene;
    let g = scene.geometry;
    let mut asks_wired: Vec<(Ask, Option<Wired>)> = Vec::new();
    for a in asks {
        let wired = in_place(run, &a);
        if wired.is_some() || a.want != (Want::Supply { routed: true }) {
            asks_wired.push((a, wired));
        }
    }
    if asks_wired.iter().all(|(_, w)| w.is_some()) {
        let joins = asks_wired.into_iter().filter_map(|(a, w)| {
            let (route, to, partner) = w?;
            Some(Join {
                tie: a.tie,
                name: a.name,
                partner,
                how: How::Wire { route, to },
            })
        });
        return (joins.collect(), None);
    }
    // The block every net reaches, the nearest of them; else the pieces of the nets with no route
    let places =
        |a: &Ask| -> BTreeSet<usize> { a.partners.iter().map(|t| sheet.place[*t]).collect() };
    let mut common: Option<BTreeSet<usize>> = None;
    for (a, _) in &asks_wired {
        let p = places(a);
        common = Some(common.map_or(p.clone(), |c| c.intersection(&p).copied().collect()));
    }
    let common = common.unwrap_or_default();
    let at_common: Vec<usize> = asks_wired
        .iter()
        .flat_map(|(a, _)| a.partners.iter().copied())
        .filter(|t| common.contains(&sheet.place[*t]))
        .collect();
    let block = nearest(sheet, members, &at_common)
        .first()
        .map(|t| sheet.place[*t]);
    let moving: Vec<Ask> = asks_wired
        .iter()
        .map(|(a, _)| Ask {
            tie: a.tie,
            name: a.name.clone(),
            partners: a
                .partners
                .iter()
                .copied()
                .filter(|t| block.is_none_or(|b| sheet.place[*t] == b))
                .collect(),
            want: a.want,
        })
        .collect();
    let mut contacts: Vec<(Pt, usize)> = Vec::new();
    for (a, (_, wired)) in moving.iter().zip(&asks_wired) {
        if block.is_none() && wired.is_some() {
            continue;
        }
        for t in &a.partners {
            let on = &scene.ties[*t];
            let pins = on.pins.iter().filter(|p| !g.symbols[p.symbol].power);
            contacts.extend(pins.map(|p| (g.symbols[p.symbol].pins[p.pin].at, *t)));
            contacts.extend(on.labels.iter().map(|l| (g.labels[*l].at, *t)));
        }
    }
    if let Some((place, leads)) = movement(run, members, &moving, &contacts) {
        let joins = moving
            .into_iter()
            .zip(leads)
            .map(|(a, (_, pin, route, to))| {
                let end = *route.points.last().unwrap_or(&place.at);
                Join {
                    tie: a.tie,
                    partner: whom(scene, &a.partners, end),
                    name: a.name,
                    how: How::Moved { pin, route, to },
                }
            });
        return (joins.collect(), Some(place));
    }
    let joins = asks_wired.into_iter().map(|(a, wired)| match wired {
        Some((route, to, partner)) => Join {
            tie: a.tie,
            name: a.name,
            partner,
            how: How::Wire { route, to },
        },
        None => {
            let pins = partner_pins(scene, &a.partners, a.want != Want::Piece);
            let partner = piece_name(scene, a.partners[0]);
            let to = if pins.is_empty() {
                partner.clone()
            } else {
                pins.join(", ")
            };
            Join {
                tie: a.tie,
                name: a.name,
                partner,
                how: How::Room { to },
            }
        }
    });
    (joins.collect(), None)
}

/// The board's net of a tie, through a part's pin on it
fn tie_net(cx: &Ctx, sheet: &Sheet, tie: usize) -> Option<NetId> {
    let b = cx.board();
    let g = sheet.scene.geometry;
    sheet.scene.ties[tie].pins.iter().find_map(|p| {
        let symbol = &g.symbols[p.symbol];
        let mut parts = sheet.by_reference.get(symbol.reference.as_str())?.iter();
        let part = parts.find(|i| sheet.parts[**i].symbol == p.symbol)?;
        let part = sheet.parts[*part].part;
        let number = &symbol.pins[p.pin].number;
        let pins = b.part(part).pins.iter().map(|q| b.pin(*q));
        pins.filter(|q| &q.number == number).find_map(|q| q.net)
    })
}

/// What a route ends on, named for a person: the part whose pin it is, else the piece whose wire or label it is
fn whom(scene: &Scene, partners: &[usize], end: Pt) -> String {
    let g = scene.geometry;
    let pins = partners.iter().flat_map(|t| &scene.ties[*t].pins);
    if let Some(p) = pins
        .filter(|p| !g.symbols[p.symbol].power)
        .find(|p| g.symbols[p.symbol].pins[p.pin].at == end)
    {
        return g.symbols[p.symbol].reference.clone();
    }
    let on = |t: &usize| {
        let tie = &scene.ties[*t];
        tie.wires
            .iter()
            .any(|w| g.wires[*w].segment().contains(end))
            || tie.labels.iter().any(|l| g.labels[*l].at == end)
    };
    let t = partners.iter().copied().find(on).unwrap_or(partners[0]);
    piece_name(scene, t)
}

/// The partners' pins a wire would end on, as `U1.4`: the supply pins alone for a supply
fn partner_pins(scene: &Scene, partners: &[usize], supply_only: bool) -> Vec<String> {
    let g = scene.geometry;
    let mut pins: Vec<String> = partners
        .iter()
        .flat_map(|t| &scene.ties[*t].pins)
        .filter(|p| !g.symbols[p.symbol].power)
        .filter(|p| !supply_only || g.symbols[p.symbol].pins[p.pin].etype == EcadPinType::PowerIn)
        .map(|p| {
            format!(
                "{}.{}",
                g.symbols[p.symbol].reference, g.symbols[p.symbol].pins[p.pin].number
            )
        })
        .collect();
    pins.sort_by(|a, b| erc_model::natural_cmp(a, b));
    pins.dedup();
    pins
}

/// Whether a tie has a supply pin of a part
fn supplied(scene: &Scene, tie: usize) -> bool {
    let g = scene.geometry;
    scene.ties[tie].pins.iter().any(|p| {
        let s = &g.symbols[p.symbol];
        !s.power && s.pins[p.pin].etype == EcadPinType::PowerIn
    })
}

/// The pieces, those whose parts' bodies stand nearest the group's first: the part a capacitor is drawn beside is the
/// one it serves
fn nearest(sheet: &Sheet, members: &[usize], pieces: &[usize]) -> Vec<usize> {
    let scene = sheet.scene;
    let g = scene.geometry;
    let body = |symbol: usize| {
        let items = scene.owned_items(symbol);
        items.filter(|i| i.kind == ItemKind::Body).map(|i| i.rect)
    };
    let symbols = members.iter().map(|i| sheet.parts[*i].symbol);
    let Some(group) = Rect::around(symbols.flat_map(body).flat_map(|r| [r.min, r.max])) else {
        return pieces.to_vec();
    };
    let gap = |r: Rect| {
        let dx = (r.min.x - group.max.x).max(group.min.x - r.max.x).max(0);
        let dy = (r.min.y - group.max.y).max(group.min.y - r.max.y).max(0);
        dx + dy
    };
    let distance = |t: &usize| {
        let pins = scene.ties[*t].pins.iter();
        let parts = pins
            .filter(|p| !g.symbols[p.symbol].power)
            .map(|p| p.symbol);
        parts.flat_map(body).map(gap).min().unwrap_or(i64::MAX)
    };
    let mut out = pieces.to_vec();
    out.sort_by_cached_key(|t| (distance(t), *t));
    out
}

/// Whether a group is small: few parts, each with few pins, none a connector or a test point
fn small(sheet: &Sheet, members: &[usize], limits: &Limits) -> bool {
    let parts: BTreeSet<PartId> = members.iter().map(|i| sheet.parts[*i].part).collect();
    parts.len() <= limits.parts_max
        && members.iter().all(|i| {
            let p = &sheet.parts[*i];
            p.pins.len() <= limits.pins_max && !p.expected
        })
}

/// A lone capacitor from a rail to ground, or capacitors side by side across the same two: the rail's tie and name
fn rail_cap(cx: &Ctx, sheet: &Sheet, members: &[usize]) -> Option<(usize, String)> {
    let first = &sheet.parts[*members.first()?];
    let across = |i: &usize| {
        let p = &sheet.parts[*i];
        let ties: BTreeSet<usize> = p.pins.iter().map(|(t, _)| *t).collect();
        let first: BTreeSet<usize> = first.pins.iter().map(|(t, _)| *t).collect();
        cx.classes().get(p.part).is_capacitor() && p.pins.len() == 2 && ties == first
    };
    if !members.iter().all(across) {
        return None;
    }
    let p = first;
    let scene = sheet.scene;
    let g = scene.geometry;
    let power_of = |t: usize| {
        let on = scene.ties[t].pins.iter().map(|r| &g.symbols[r.symbol]);
        on.filter(|s| s.power).map(|s| s.value.clone()).next()
    };
    let (a, b) = (p.pins[0].0, p.pins[1].0);
    let (na, nb) = (power_of(a)?, power_of(b)?);
    match (role(&na), role(&nb)) {
        (NameRole::Ground(_), r) if !matches!(r, NameRole::Ground(_)) => Some((b, nb)),
        (r, NameRole::Ground(_)) if !matches!(r, NameRole::Ground(_)) => Some((a, na)),
        _ => None,
    }
}

/// The ties of a group joined by a label to other pieces of their net on the sheet, few enough places for wires
fn label_joins(
    sheet: &Sheet,
    members: &[usize],
    limits: &Limits,
) -> Vec<(usize, String, Vec<usize>)> {
    let scene = sheet.scene;
    let ties: BTreeSet<usize> = members
        .iter()
        .flat_map(|i| sheet.parts[*i].pins.iter().map(|(t, _)| *t))
        .collect();
    let mut out = Vec::new();
    for tie in ties {
        if sheet.powered[tie] {
            continue;
        }
        let signal: Vec<String> = names(scene, tie)
            .into_iter()
            .filter(|n| !matches!(role(n), NameRole::Ground(_)))
            .collect();
        let Some(name) = signal.first() else { continue };
        if let Some(partners) = sheet.pieces(tie, limits.places_max)
            && !partners.is_empty()
        {
            out.push((tie, name.clone(), partners));
        }
    }
    out
}

/// A wire to draw, corner by corner
fn along(units: Units, name: &str, to: &str, route: &Route) -> String {
    let corners: Vec<String> = route.points.iter().map(|p| units.xy(p.x, p.y)).collect();
    let bends = route.score.bends;
    format!(
        "wire {name} to {to} along {} ({}, {bends} bend{})",
        corners.join(", "),
        units.len(route.score.length),
        if bends == 1 { "" } else { "s" }
    )
}

/// How a join reads in the fix
fn advice(cx: &Ctx, j: &Join) -> String {
    let units = cx.units();
    match &j.how {
        How::Wire { route, to } => along(units, &j.name, to, route),
        How::Moved { pin, route, to } if route.points.len() < 2 => {
            format!("pin {pin} on the end of {to}")
        }
        How::Moved { route, to, .. } => along(units, &j.name, to, route),
        How::Room { to } => format!(
            "no place beside {to} keeps its margins as drawn: make room there and wire {}",
            j.name
        ),
    }
}

fn finding(
    cx: &Ctx,
    sheet: &Sheet,
    members: &[usize],
    (joins, place): (&[Join], Option<&Place>),
) -> Option<Finding> {
    let scene = sheet.scene;
    let subject = sheet_subject(cx, scene);
    let items: Vec<&Item> = members
        .iter()
        .filter_map(|i| scene.symbol_item(sheet.parts[*i].symbol))
        .collect();
    let first = items.first()?;
    let ids: BTreeSet<PartId> = members.iter().map(|i| sheet.parts[*i].part).collect();
    let who = crate::text::designators(cx, ids.iter().copied());
    let nets: Vec<String> = joins
        .iter()
        .map(|j| format!("{} to {}", j.name, j.partner))
        .collect();
    let joined = if ids.len() == 1 { "joins" } else { "join" };
    let message = format!(
        "{who} {joined} other parts of {} {} on this sheet by name, where a wire would do: {}",
        if ids.len() == 1 { "its" } else { "their" },
        if joins.len() == 1 { "net" } else { "nets" },
        nets.join("; ")
    );
    let fixes: Vec<String> = joins.iter().map(|j| advice(cx, j)).collect();
    let g = scene.geometry;
    let moved = place.map_or_else(String::new, |p| {
        let units = cx.units();
        let reference = &g.symbols[p.symbol].reference;
        let at = units.xy(p.at.x, p.at.y);
        let then = if fixes.first().is_some_and(|f| f.starts_with("pin ")) {
            ""
        } else {
            "then "
        };
        format!("move {reference} to {at} at {}°, {then}", p.rotation)
    });
    let named: BTreeSet<&str> = joins.iter().map(|j| j.partner.as_str()).collect();
    let partners = named.iter().filter_map(|n| sheet.by_reference.get(n));
    let partners: BTreeSet<usize> = partners.flatten().copied().collect();
    let related = partners
        .into_iter()
        .map(|i| sheet.parts[i].part)
        .filter(|p| !ids.contains(p));
    let nets = joins.iter().filter_map(|j| tie_net(cx, sheet, j.tie));
    let mut f = cx
        .finding(&META)
        .subject(subject)
        .parts(ids.iter().copied())
        .related_parts(related)
        .related_nets(nets)
        .location(location(scene, first, first.rect.center()));
    for i in &items {
        f = f.scene_item(subject, i);
    }
    Some(
        f.message(message)
            .fix(format!(
                "{moved}{}; then drop the labels the wires replace",
                fixes.join("; ")
            ))
            .build(),
    )
}

/// Whether the groups reported before this one tell all its joins from their side: one wire joins both, so the
/// second finding would ask for it again. A side that found no room does not count. `reported` holds the joins of each
/// group by each of its references.
fn told(
    sheet: &Sheet,
    reported: &BTreeMap<&str, Vec<Rc<Vec<Join>>>>,
    members: &[usize],
    joins: &[Join],
) -> bool {
    let symbols = &sheet.scene.geometry.symbols;
    let holds = |name: &str| {
        let mut own = members.iter().map(|i| sheet.parts[*i].symbol);
        own.any(|s| symbols[s].reference == name)
    };
    joins.iter().all(|j| {
        let groups = reported.get(j.partner.as_str());
        let mut theirs = groups.into_iter().flatten().flat_map(|g| g.iter());
        theirs.any(|t| t.name == j.name && holds(&t.partner) && !matches!(t.how, How::Room { .. }))
    })
}

impl Check for Draw56 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet, each group of small parts (`DRAW-52`'s groups and limits) whose ties reach other pieces of their
    /// nets on the sheet by a label (ground aside), each net joining no more than `places_max` places: a route from
    /// the group's pin to the other piece under `cost_max` for every net, else one place for the whole group beside
    /// the nearest part that holds a piece of every net, else the routes there are and room for the rest.
    /// Capacitors from a rail to ground, alone or side by side, are joined to the supply pin of the part they stand
    /// nearest the same way, always when the rail has at most `caps_max` of them on the sheet, else only where a
    /// route is free as drawn. Two groups that join each other are one finding.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let limits = Limits {
            parts_max: draw_52::parts_max(cx),
            pins_max: draw_52::pins_max(cx),
            places_max: cx.param(&META, PLACES_MAX.name) as usize,
            caps_max: cx.param(&META, CAPS_MAX.name) as usize,
            cost_max: cx.param(&META, COST_MAX.name),
        };
        let wiring = Wiring::of(cx, &META);
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let index = Index::new(scene);
            let sheet = Sheet::of(cx, &index);
            let run = Run {
                sheet: &sheet,
                wiring: &wiring,
                limits: &limits,
                units: cx.units(),
            };
            let caps: Vec<Option<(usize, String)>> = sheet
                .groups
                .iter()
                .map(|m| rail_cap(cx, &sheet, m))
                .collect();
            let mut per_rail: BTreeMap<&str, usize> = BTreeMap::new();
            for (cap, members) in caps.iter().zip(&sheet.groups) {
                if let Some((_, rail)) = cap {
                    *per_rail.entry(rail.as_str()).or_default() += members.len();
                }
            }
            let mut reported: BTreeMap<&str, Vec<Rc<Vec<Join>>>> = BTreeMap::new();
            for (k, members) in sheet.groups.iter().enumerate() {
                if !small(&sheet, members, &limits) {
                    continue;
                }
                let mut asks: Vec<Ask> = label_joins(&sheet, members, &limits)
                    .into_iter()
                    .map(|(tie, name, partners)| Ask {
                        tie,
                        name,
                        partners,
                        want: Want::Piece,
                    })
                    .collect();
                // A capacitor serves the supply pin it is drawn nearest; the next where that one has no room
                let mut serves: Vec<usize> = Vec::new();
                let mut cap: Option<Ask> = None;
                if let Some((tie, rail)) = &caps[k] {
                    serves = nearest(&sheet, members, &sheet.supplies(*tie));
                    let routed =
                        per_rail.get(rail.as_str()).copied().unwrap_or(0) > limits.caps_max;
                    cap = Some(Ask {
                        tie: *tie,
                        name: rail.clone(),
                        partners: Vec::new(),
                        want: Want::Supply { routed },
                    });
                }
                let mut planned = None;
                for t in serves.iter().take(SERVES_MAX) {
                    let mut all = asks.clone();
                    all.extend(cap.clone().map(|c| Ask {
                        partners: vec![*t],
                        ..c
                    }));
                    all.sort_by_key(|a| a.tie);
                    let p = plan(&run, members, all);
                    let room = p.0.iter().any(|j| matches!(j.how, How::Room { .. }));
                    if planned.is_none() || !room {
                        planned = Some(p);
                    }
                    if !room {
                        break;
                    }
                }
                asks.sort_by_key(|a| a.tie);
                let (joins, place) = match planned {
                    Some(p) => p,
                    None if asks.is_empty() => continue,
                    None => plan(&run, members, asks),
                };
                if !joins.is_empty() && !told(&sheet, &reported, members, &joins) {
                    out.extend(finding(cx, &sheet, members, (&joins, place.as_ref())));
                    let joins = Rc::new(joins);
                    for i in members {
                        let s = &scene.geometry.symbols[sheet.parts[*i].symbol];
                        let of = reported.entry(s.reference.as_str()).or_default();
                        of.push(Rc::clone(&joins));
                    }
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw56));

#[cfg(test)]
mod tests {
    use super::{Shift, turned};
    use crate::testing::{fingerprints, fingerprints_with, report_with};
    use erc_model::Pt;
    use erc_model::geometry::Dir;

    #[test]
    fn wired_moved_and_supplied() {
        assert_eq!(
            fingerprints(&super::Draw56, "draw-56_wire_would_do"),
            [
                "DRAW-56:item C1 body|part C1|sheet /",
                "DRAW-56:item R1 body|part R1|sheet /",
                "DRAW-56:item R2 body|part R2|sheet /",
            ]
        );
    }

    #[test]
    fn fixes_say_how() {
        let opts = crate::RunOptions::default();
        let report = report_with(&super::Draw56, "draw-56_wire_would_do", &opts);
        let fix = |part: &str| {
            let f = report.findings.iter().find(|f| f.message.starts_with(part));
            f.and_then(|f| f.fix.clone()).unwrap_or_default()
        };
        assert!(
            fix("R1 ").starts_with("wire SIG_A to the wire of U1"),
            "{}",
            fix("R1 ")
        );
        assert!(fix("R2 ").starts_with("move R2 to "), "{}", fix("R2 "));
        assert!(fix("C1 ").starts_with("wire +3V3 to"), "{}", fix("C1 "));
    }

    #[test]
    fn two_groups_that_join_each_other_are_one_finding() {
        let found = fingerprints(&super::Draw56, "i2c-2_multiple_pull_ups");
        let pair = |f: &&String| f.contains("part R508|") || f.contains("part R510|");
        assert_eq!(found.iter().filter(pair).count(), 1, "{found:?}");
    }

    #[test]
    fn more_places_keep_their_labels() {
        let mut opts = crate::RunOptions::default();
        opts.config.set("DRAW-56.places_max", 4.0).unwrap();
        let found = fingerprints_with(&super::Draw56, "draw-56_wire_would_do", &opts);
        assert!(found.iter().any(|f| f.contains("part R3|")), "{found:?}");
    }

    #[test]
    fn quarter_turns_are_clockwise() {
        assert_eq!(turned(Dir::Right, 1), Dir::Down);
        assert_eq!(turned(Dir::Up, 3), Dir::Left);
        assert_eq!(turned(Dir::Left, 4), Dir::Left);
        let s = Shift {
            from: Pt::new(0, 0),
            to: Pt::new(10, 10),
            k: 1,
        };
        assert_eq!(s.pt(Pt::new(2, 0)), Pt::new(10, 12));
    }
}
