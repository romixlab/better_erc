//! What of a sheet is near a place, on a tie or of a symbol, without a walk over the whole sheet: a [`Grid`] of boxes
//! and the [`Index`] the `DRAW` checks look a scene up in

use erc_analysis::scene::{Item, ItemKind, PinRef, Scene};
use erc_model::Pt;
use erc_model::geometry::{Dir, DrawnLabel, DrawnWire, Rect};
use std::collections::HashMap;
use std::ops::Deref;
use std::sync::OnceLock;

/// The side of a grid cell, nm: about a small part with its pins
const CELL: i64 = 12_700_000;

/// Most cells one box is filed under; a larger one is looked at in every query
const CELLS_MAX: i64 = 64;

/// Boxes filed by the cells of the sheet they cover
pub(super) struct Grid {
    boxes: Vec<Rect>,
    cells: HashMap<(i64, i64), Vec<usize>>,
    /// The boxes over more than [`CELLS_MAX`] cells
    big: Vec<usize>,
    /// The box around all of them, `None` for no boxes
    extent: Option<Rect>,
}

/// The columns and rows of cells a box covers, first and last
fn span(r: Rect) -> ((i64, i64), (i64, i64)) {
    let r = Rect::of(r.min, r.max);
    let cell = |v: i64| v.div_euclid(CELL);
    (
        (cell(r.min.x), cell(r.max.x)),
        (cell(r.min.y), cell(r.max.y)),
    )
}

/// How many cells a span holds
fn count(((left, right), (top, bottom)): ((i64, i64), (i64, i64))) -> i64 {
    (right - left + 1).saturating_mul(bottom - top + 1)
}

impl Grid {
    pub fn new(boxes: Vec<Rect>) -> Grid {
        let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        let mut big = Vec::new();
        for (i, r) in boxes.iter().enumerate() {
            let s = span(*r);
            if count(s) > CELLS_MAX {
                big.push(i);
                continue;
            }
            for x in s.0.0..=s.0.1 {
                for y in s.1.0..=s.1.1 {
                    cells.entry((x, y)).or_default().push(i);
                }
            }
        }
        let extent = Rect::around(boxes.iter().flat_map(|r| [r.min, r.max]));
        Grid {
            boxes,
            cells,
            big,
            extent,
        }
    }

    /// The boxes that share area or an edge with `r`, in ascending order
    pub fn near(&self, r: Rect) -> Vec<usize> {
        let Some(extent) = self.extent.filter(|e| e.touches(Rect::of(r.min, r.max))) else {
            return Vec::new();
        };
        // No cell past the outermost boxes holds anything
        let ((left, right), (top, bottom)) = span(r);
        let ((first, last), (upper, lower)) = span(extent);
        let s = (
            (left.max(first), right.min(last)),
            (top.max(upper), bottom.min(lower)),
        );
        let mut out: Vec<usize> = if count(s) > self.cells.len() as i64 {
            (0..self.boxes.len()).collect()
        } else {
            let columns = s.0.0..=s.0.1;
            let cells = columns.flat_map(|x| (s.1.0..=s.1.1).map(move |y| (x, y)));
            let filed = cells.filter_map(|c| self.cells.get(&c)).flatten();
            filed.chain(&self.big).copied().collect()
        };
        #[cfg(test)]
        work::add(out.len());
        out.retain(|i| self.boxes[*i].touches(r));
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// A count of the boxes looked at, for the tests that hold a check's work to the size of its sheet
#[cfg(test)]
pub(super) mod work {
    use std::cell::Cell;

    // Per thread, so tests that run side by side do not count each other's work
    thread_local!(static LOOKED: Cell<usize> = const { Cell::new(0) });

    pub fn add(n: usize) {
        LOOKED.with(|c| c.set(c.get() + n));
    }

    /// The boxes `f` looks at; what it hands to rayon stays on one thread
    pub fn of(f: impl FnOnce() + Send) -> usize {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build();
        pool.unwrap().install(|| {
            LOOKED.with(|c| c.set(0));
            f();
            LOOKED.with(Cell::get)
        })
    }
}

/// A pin of the sheet with its tie
#[derive(Clone, Copy, Debug)]
pub(super) struct TiedPin {
    pub pin: PinRef,
    pub tie: usize,
    pub at: Pt,
}

/// Things of the sheet, filed by place
struct Placed<T> {
    grid: Grid,
    all: Vec<T>,
}

impl<T: Copy> Placed<T> {
    fn new(all: Vec<T>, place: impl Fn(&T) -> Rect) -> Placed<T> {
        let grid = Grid::new(all.iter().map(place).collect());
        Placed { grid, all }
    }

    fn near(&self, r: Rect) -> impl Iterator<Item = T> {
        self.grid.near(r).into_iter().map(|i| self.all[i])
    }
}

/// A scene with its items, wires, pins and points filed by place, by tie, by symbol and by UUID. Each file is made on
/// its first use.
pub(super) struct Index<'s, 'a> {
    scene: &'s Scene<'a>,
    items: OnceLock<Grid>,
    wires: OnceLock<Grid>,
    buses: OnceLock<Grid>,
    pins: OnceLock<Placed<TiedPin>>,
    stubs: OnceLock<Placed<TiedPin>>,
    every_pin: OnceLock<Placed<Pt>>,
    junctions: OnceLock<Placed<Pt>>,
    no_connects: OnceLock<Placed<Pt>>,
    sheet_pins: OnceLock<Placed<Pt>>,
    labels: OnceLock<Placed<(usize, Option<usize>)>>,
    powers: OnceLock<Placed<(usize, Pt)>>,
    ties_of: OnceLock<HashMap<usize, Vec<usize>>>,
    wire_named: OnceLock<HashMap<&'s str, Vec<usize>>>,
    owned: OnceLock<HashMap<usize, Vec<usize>>>,
    tied: OnceLock<HashMap<usize, Vec<usize>>>,
    named: OnceLock<HashMap<&'s str, Vec<usize>>>,
    labelled: OnceLock<HashMap<&'s str, Vec<usize>>>,
    wire_ties: OnceLock<Vec<Option<usize>>>,
}

impl<'a> Deref for Index<'_, 'a> {
    type Target = Scene<'a>;

    fn deref(&self) -> &Scene<'a> {
        self.scene
    }
}

/// Indices filed under a key, ascending
fn filed<K: std::hash::Hash + Eq>(keys: impl Iterator<Item = Option<K>>) -> HashMap<K, Vec<usize>> {
    let mut out: HashMap<K, Vec<usize>> = HashMap::new();
    for (i, key) in keys.enumerate() {
        if let Some(key) = key {
            out.entry(key).or_default().push(i);
        }
    }
    out
}

/// A point as the box to look it up by
pub(super) fn point(p: Pt) -> Rect {
    Rect::of(p, p)
}

impl<'s, 'a> Index<'s, 'a> {
    pub fn new(scene: &'s Scene<'a>) -> Self {
        Index {
            scene,
            items: OnceLock::new(),
            wires: OnceLock::new(),
            buses: OnceLock::new(),
            pins: OnceLock::new(),
            stubs: OnceLock::new(),
            every_pin: OnceLock::new(),
            junctions: OnceLock::new(),
            no_connects: OnceLock::new(),
            sheet_pins: OnceLock::new(),
            labels: OnceLock::new(),
            powers: OnceLock::new(),
            ties_of: OnceLock::new(),
            wire_named: OnceLock::new(),
            owned: OnceLock::new(),
            tied: OnceLock::new(),
            named: OnceLock::new(),
            labelled: OnceLock::new(),
            wire_ties: OnceLock::new(),
        }
    }

    /// The scene itself, for what outlives the index
    pub fn scene(&self) -> &'s Scene<'a> {
        self.scene
    }

    /// The items whose boxes share area or an edge with `r`, by index, in the scene's order; a text box also where only
    /// its text does
    pub fn items_near(&self, r: Rect) -> Vec<usize> {
        let place = |i: &Item| i.text.map_or(i.rect, |t| t.union(i.rect));
        let boxes = || Grid::new(self.scene.items.iter().map(place).collect());
        self.items.get_or_init(boxes).near(r)
    }

    /// The wires whose boxes share a point with `r`, by index, in the geometry's order
    pub fn wires_near(&self, r: Rect) -> Vec<usize> {
        let boxes = |w: &[DrawnWire]| Grid::new(w.iter().map(DrawnWire::bbox).collect());
        let all = &self.scene.geometry.wires;
        self.wires.get_or_init(|| boxes(all)).near(r)
    }

    /// The buses whose boxes share a point with `r`, by index, in the geometry's order
    pub fn buses_near(&self, r: Rect) -> Vec<usize> {
        let boxes = |w: &[DrawnWire]| Grid::new(w.iter().map(DrawnWire::bbox).collect());
        let all = &self.scene.geometry.buses;
        self.buses.get_or_init(|| boxes(all)).near(r)
    }

    /// The wires `p` lies on, by index, in the geometry's order
    pub fn wires_at(&self, p: Pt) -> impl Iterator<Item = usize> {
        let wires = &self.scene.geometry.wires;
        let near = self.wires_near(point(p)).into_iter();
        near.filter(move |w| wires[*w].segment().contains(p))
    }

    /// Every pin on a tie, tie by tie
    fn tied_pins(&self) -> Vec<TiedPin> {
        let g = self.scene.geometry;
        let ties = self.scene.ties.iter().enumerate();
        let pins = ties.flat_map(|(tie, t)| {
            t.pins.iter().map(move |pin| TiedPin {
                pin: *pin,
                tie,
                at: g.symbols[pin.symbol].pins[pin.pin].at,
            })
        });
        pins.collect()
    }

    /// The pins on ties that end in `r`, tie by tie
    pub fn pins_near(&self, r: Rect) -> impl Iterator<Item = TiedPin> {
        let all = || Placed::new(self.tied_pins(), |p| point(p.at));
        self.pins.get_or_init(all).near(r)
    }

    /// The pins on ties whose stubs, from the end to the body, share a point with `r`, tie by tie
    pub fn stubs_near(&self, r: Rect) -> impl Iterator<Item = TiedPin> {
        let stub = |p: &TiedPin| {
            let pin = &self.scene.geometry.symbols[p.pin.symbol].pins[p.pin.pin];
            let (dx, dy) = pin.outward.step();
            let back = Pt::new(p.at.x - dx * pin.length, p.at.y - dy * pin.length);
            Rect::of(p.at, back)
        };
        let all = || Placed::new(self.tied_pins(), stub);
        self.stubs.get_or_init(all).near(r)
    }

    /// The ends of every pin in `r`, the hidden ones too, and the junctions
    pub fn joints_near(&self, r: Rect) -> impl Iterator<Item = Pt> {
        let all = || {
            let symbols = self.scene.geometry.symbols.iter();
            let pins = symbols.flat_map(|s| s.pins.iter().map(|p| p.at));
            Placed::new(pins.collect(), |p| point(*p))
        };
        let pins = self.every_pin.get_or_init(all).near(r);
        pins.chain(self.junctions_near(r))
    }

    /// The pins on ties that end at `p`
    pub fn pins_at(&self, p: Pt) -> impl Iterator<Item = TiedPin> {
        self.pins_near(point(p))
    }

    /// The junctions in `r`
    pub fn junctions_near(&self, r: Rect) -> impl Iterator<Item = Pt> {
        let all = || Placed::new(self.scene.geometry.junctions.clone(), |p| point(*p));
        self.junctions.get_or_init(all).near(r)
    }

    /// The no-connect flags in `r`
    pub fn no_connects_near(&self, r: Rect) -> impl Iterator<Item = Pt> {
        let all = || Placed::new(self.scene.geometry.no_connects.clone(), |p| point(*p));
        self.no_connects.get_or_init(all).near(r)
    }

    /// The sheet symbols' pins in `r`
    pub fn sheet_pins_near(&self, r: Rect) -> impl Iterator<Item = Pt> {
        let all = || {
            let sheets = self.scene.geometry.sheets.iter();
            let pins = sheets.flat_map(|s| s.pins.iter().map(|p| p.at));
            Placed::new(pins.collect(), |p| point(*p))
        };
        self.sheet_pins.get_or_init(all).near(r)
    }

    /// The labels anchored in `r`, each with its tie, in the geometry's order
    pub fn labels_near(&self, r: Rect) -> impl Iterator<Item = (&'a DrawnLabel, Option<usize>)> {
        let labels = &self.scene.geometry.labels;
        let all = || {
            let mut on: Vec<_> = (0..labels.len()).map(|l| (l, None)).collect();
            for (t, tie) in self.scene.ties.iter().enumerate() {
                for l in &tie.labels {
                    on[*l].1 = Some(t);
                }
            }
            Placed::new(on, |(l, _)| point(labels[*l].at))
        };
        let near = self.labels.get_or_init(all).near(r);
        near.map(|(l, tie)| (&labels[l], tie))
    }

    /// The power symbols whose boxes, or pins, share a point with `r`: each by its item's index with where its pin
    /// is, in the scene's order
    pub fn powers_near(&self, r: Rect) -> impl Iterator<Item = (usize, Pt)> {
        let all = || {
            let items = self.scene.items.iter().enumerate();
            let powers = items.filter(|(_, i)| i.kind == ItemKind::Power);
            let on = powers.map(|(k, i)| (k, self.power_at(i)));
            Placed::new(on.collect(), |(k, at)| {
                self.scene.items[*k].rect.union(point(*at))
            })
        };
        self.powers.get_or_init(all).near(r)
    }

    /// Where the pin of a power symbol's item is
    pub fn power_at(&self, item: &Item) -> Pt {
        let symbol = item.owner.map(|o| &self.scene.geometry.symbols[o]);
        let pin = symbol.and_then(|s| s.pins.first());
        pin.map_or(item.rect.center(), |p| p.at)
    }

    /// The ties a symbol's pins are on, ascending
    pub fn ties_of(&self, symbol: usize) -> &[usize] {
        let all = || {
            let mut out: HashMap<usize, Vec<usize>> = HashMap::new();
            for (t, tie) in self.scene.ties.iter().enumerate() {
                for p in &tie.pins {
                    let on = out.entry(p.symbol).or_default();
                    if on.last() != Some(&t) {
                        on.push(t);
                    }
                }
            }
            out
        };
        let found = self.ties_of.get_or_init(all).get(&symbol);
        found.map_or(&[], Vec::as_slice)
    }

    /// The first wire with this UUID, by index
    pub fn wire(&self, uuid: &str) -> Option<usize> {
        let wires = &self.scene.geometry.wires;
        let all = || filed(wires.iter().map(|w| Some(w.uuid.as_str())));
        let found = self.wire_named.get_or_init(all).get(uuid);
        found.and_then(|w| w.first()).copied()
    }

    /// The items with this owner, by index, in the scene's order: those of the symbol and those of the sheet symbol
    /// of the same index
    pub fn owned(&self, owner: usize) -> &[usize] {
        let all = || filed(self.scene.items.iter().map(|i| i.owner));
        let found = self.owned.get_or_init(all).get(&owner);
        found.map_or(&[], Vec::as_slice)
    }

    /// The items with this owner, in the scene's order
    pub fn owned_items(&self, owner: usize) -> impl Iterator<Item = &'s Item> {
        let scene = self.scene;
        self.owned(owner).iter().map(move |i| &scene.items[*i])
    }

    /// The body of a symbol, when it is drawn
    pub fn body(&self, symbol: usize) -> Option<&'s Item> {
        self.owned_items(symbol).find(|i| i.kind == ItemKind::Body)
    }

    /// The body of a symbol, or the first item of it
    pub fn symbol_item(&self, symbol: usize) -> Option<&'s Item> {
        let first = || self.owned_items(symbol).find(|i| !i.kind.is_wire());
        self.body(symbol).or_else(first)
    }

    /// The item of a pin, as [`Scene::pin_item`] gives it
    pub fn pin_item(&self, pin: PinRef) -> Option<&'s Item> {
        let s = &self.scene.geometry.symbols[pin.symbol];
        if s.power {
            return self
                .owned_items(pin.symbol)
                .find(|i| i.kind == ItemKind::Power);
        }
        let name = format!("{}.{} pin", s.reference, s.pins[pin.pin].number);
        self.owned_items(pin.symbol)
            .find(|i| i.kind == ItemKind::Pin && i.name == name)
    }

    /// The items on a tie, by index, in the scene's order
    pub fn on_tie(&self, tie: usize) -> &[usize] {
        let all = || filed(self.scene.items.iter().map(|i| i.tie));
        let found = self.tied.get_or_init(all).get(&tie);
        found.map_or(&[], Vec::as_slice)
    }

    /// The items with this UUID, by index, in the scene's order
    pub fn named(&self, uuid: &str) -> &[usize] {
        let all = || filed(self.scene.items.iter().map(|i| Some(i.uuid.as_str())));
        let found = self.named.get_or_init(all).get(uuid);
        found.map_or(&[], Vec::as_slice)
    }

    /// The first item with this UUID
    pub fn item(&self, uuid: &str) -> Option<&'s Item> {
        self.named(uuid).first().map(|i| &self.scene.items[*i])
    }

    /// The labels with this UUID, in the geometry's order: one, but in a file damaged by hand
    pub fn labels(&self, uuid: &str) -> impl Iterator<Item = &'a DrawnLabel> {
        let labels = &self.scene.geometry.labels;
        let all = || filed(labels.iter().map(|l| Some(l.uuid.as_str())));
        let found = self.labelled.get_or_init(all).get(uuid);
        found.into_iter().flatten().map(|i| &labels[*i])
    }

    /// The tie of a wire, by the wire's index
    pub fn wire_tie(&self, wire: usize) -> Option<usize> {
        let all = || {
            let mut out = vec![None; self.scene.geometry.wires.len()];
            for (t, tie) in self.scene.ties.iter().enumerate() {
                for w in &tie.wires {
                    out[*w] = Some(t);
                }
            }
            out
        };
        self.wire_ties.get_or_init(all)[wire]
    }

    /// How far wire runs straight on from `from` in `dir`, as [`Scene::run_end`] follows it
    pub fn run_end(&self, from: Pt, dir: Dir) -> Pt {
        let (dx, dy) = dir.step();
        let wires = &self.scene.geometry.wires;
        let beyond = |p: Pt, q: Pt| (q.x - p.x) * dx + (q.y - p.y) * dy;
        let mut end = from;
        loop {
            let on = self.wires_at(end).map(|w| &wires[w]);
            let along = on.filter(|w| !w.segment().is_empty() && (w.a.x == w.b.x) == (dx == 0));
            let next = along
                .flat_map(|w| [w.a, w.b])
                .filter(|q| beyond(end, *q) > 0)
                .max_by_key(|q| beyond(end, *q));
            match next {
                Some(q) => end = q,
                None => return end,
            }
        }
    }

    /// Whether a wire leaves `p` across `dir`, as [`Scene::bends_at`] tells it
    pub fn bends_at(&self, p: Pt, dir: Dir) -> bool {
        let wires = &self.scene.geometry.wires;
        let mut on = self.wires_at(p).map(|w| &wires[w]);
        on.any(|w| !w.segment().is_empty() && (w.a.x == w.b.x) == dir.is_horizontal())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Boxes of many sizes, some far off the paper, some without width, in a fixed order
    fn boxes(n: i64) -> Vec<Rect> {
        let mix = |i: i64, by: i64, range: i64| (i * by).rem_euclid(range);
        (0..n)
            .map(|i| {
                let at = Pt::new(
                    mix(i, 7_919_001, 600_000_000) - 150_000_000,
                    mix(i, 104_729_003, 400_000_000) - 90_000_000,
                );
                let size = if i % 50 == 0 { 300_000_000 } else { 9_000_000 };
                let (w, h) = (mix(i, 1_299_709, size), mix(i, 15_485_863, size));
                Rect::of(at, Pt::new(at.x + w * (i % 3).min(1), at.y + h))
            })
            .collect()
    }

    #[test]
    fn the_grid_finds_what_a_walk_over_all_boxes_finds() {
        let all = boxes(400);
        let grid = Grid::new(all.clone());
        let turned = Rect {
            min: Pt::new(80_000_000, 60_000_000),
            max: Pt::new(20_000_000, 10_000_000),
        };
        let everything = Rect::of(Pt::new(-1 << 50, -1 << 50), Pt::new(1 << 50, 1 << 50));
        for r in all.iter().copied().chain([turned, everything]) {
            let walked: Vec<usize> = (0..all.len()).filter(|i| all[*i].touches(r)).collect();
            assert_eq!(grid.near(r), walked, "{r:?}");
        }
    }

    #[test]
    fn a_query_looks_at_its_own_neighbourhood_only() {
        // A row of boxes one cell apart: a query meets the few beside it however long the row is
        let row = |n: i64| {
            let at = |i: i64| Pt::new(i * CELL, 0);
            Grid::new((0..n).map(|i| point(at(i))).collect())
        };
        let looked = |n: i64| {
            let grid = row(n);
            work::of(|| assert_eq!(grid.near(point(Pt::new(5 * CELL, 0))), [5]))
        };
        assert_eq!(looked(100), 1);
        assert_eq!(looked(10_000), 1);
    }
}
