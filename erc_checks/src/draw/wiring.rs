//! What a new wire on a sheet must keep clear of, as a [`Map`] for `draw_check`'s router, and the weights it is
//! scored by: read by the checks that propose a wire (`DRAW-56`) or compare a drawn one with the best (`DRAW-40`)

use super::near::Index;
use super::{
    CLEARANCE_PART, CLEARANCE_POWER, CLEARANCE_TEXT, STEP, W_BEND, W_CROSS, W_CROSS_NEAR, W_LEN, nm,
};
use crate::Ctx;
use crate::meta::CheckMeta;
use draw_check::{End, Map, Weights};
use erc_analysis::scene::{Item, ItemKind, Scene};
use erc_model::Pt;
use erc_model::design::LabelKind;
use erc_model::geometry::{Dir, DrawnLabel, Rect};
use std::collections::{BTreeMap, BTreeSet};

/// The grid a wire is routed on: KiCad's default of 50 mil
pub(super) const GRID: i64 = 1_270_000;

/// How far past its ends a wire may stray to find its way: the window a route is searched in
pub(super) const REACH: i64 = 25_400_000;

/// The router's weights and the margins it keeps, read once per run
pub(super) struct Wiring {
    pub weights: Weights,
    part: i64,
    power: i64,
    text: i64,
}

impl Wiring {
    /// The settings as `meta` reads them: it lists the shared `drawing.route` and `drawing.clearance` settings
    pub fn of(cx: &Ctx, meta: &CheckMeta) -> Wiring {
        Wiring {
            weights: Weights {
                len: cx.param(meta, W_LEN.name),
                bend: cx.param(meta, W_BEND.name),
                cross: cx.param(meta, W_CROSS.name),
                cross_near: cx.param(meta, W_CROSS_NEAR.name),
                step: nm(cx, meta, &STEP),
            },
            part: nm(cx, meta, &CLEARANCE_PART),
            power: nm(cx, meta, &CLEARANCE_POWER),
            text: nm(cx, meta, &CLEARANCE_TEXT),
        }
    }

    /// The clearance margin `DRAW-34` gives an item's kind
    pub fn margin(&self, kind: ItemKind) -> i64 {
        match kind {
            ItemKind::Body | ItemKind::Pin | ItemKind::Sheet => self.part,
            ItemKind::Power => self.power,
            ItemKind::Wire | ItemKind::Bus => 0,
            _ => self.text,
        }
    }

    /// The widest margin of any kind
    pub fn margin_max(&self) -> i64 {
        self.part.max(self.power).max(self.text).max(0)
    }

    /// The part of `window` that a wire from one of `from` to one of `to` under the cost `limit` can run through;
    /// `None` when every goal is too far
    pub fn reached(&self, window: Rect, from: &[End], to: &[End], limit: f64) -> Option<Area> {
        let w = &self.weights;
        let far = limit / w.len * w.step.max(1) as f64;
        if !far.is_finite() || far > (1i64 << 50) as f64 {
            return Some(Area::from(window));
        }
        let far = far.max(0.0).ceil() as i64 + GRID;
        let around = from.iter().map(|e| e.bbox()).reduce(Rect::union)?;
        let shared = |e: &End| e.bbox().grown(far).intersection(around.grown(far));
        let part = to.iter().filter_map(shared).reduce(Rect::union)?;
        let part = part.intersection(window)?;
        Some(Area { window, part })
    }

    /// The map for a wire that joins `ties`, over `area` on the grid through `anchor`. What is on those ties is the
    /// wire's own and left out, but for a port, which blocks with no margin. A body keeps one grid step of wire
    /// (`drawing.route.step`) from it, or its margin where that is wider. A symbol with a pin on them blocks with
    /// that cut to the nearest such pin's tip, so the wire may reach it, its other pins with their margin, and its
    /// texts with none. What `away` names is not drawn at all. Everything else blocks with its margin; other nets' wires
    /// are crossed at a cost; their pins, labels and wire ends are never touched. `None` when the window is too
    /// large to search.
    pub fn map(
        &self,
        scene: &Index,
        ties: &[usize],
        away: &Away,
        area: impl Into<Area>,
        anchor: Pt,
    ) -> Option<Map> {
        let g = scene.geometry;
        let area = area.into();
        let mut map = Map::new(GRID, anchor, area.part).ok()?;
        self.block_items(scene, ties, away, area, &mut map);
        // What stands within a step of the window still counts in it; a wire drawn off the paper is scored with it
        let near = past_paper(scene, area.part).grown(GRID.max(self.weights.step));
        for i in scene.wires_near(near) {
            let skip = scene
                .wire_tie(i)
                .is_some_and(|t| ties.contains(&t) || away.ties.contains(&t));
            if !skip && !away.gone.contains(&g.wires[i].uuid) {
                map.wire(g.wires[i].segment());
            }
        }
        for i in scene.buses_near(near) {
            map.wire(g.buses[i].segment());
        }
        let step = self.weights.step;
        for p in scene.pins_near(near) {
            if away.ties.contains(&p.tie) || away.symbols.contains(&p.pin.symbol) {
                continue;
            }
            map.mark(p.at, step);
            if !ties.contains(&p.tie) {
                map.point(p.at);
            }
        }
        for (l, tie) in scene.labels_near(near) {
            let other = tie.is_some_and(|t| !ties.contains(&t) && !away.ties.contains(&t));
            if other && !away.gone.contains(&l.uuid) {
                map.point(l.at);
            }
        }
        for j in scene.junctions_near(near) {
            map.mark(j, step);
        }
        for p in scene
            .no_connects_near(near)
            .chain(scene.sheet_pins_near(near))
        {
            map.point(p);
        }
        Some(map)
    }

    /// Blocks the items over the area's window that are neither the wire's own nor away, each with its margin
    fn block_items(&self, scene: &Index, ties: &[usize], away: &Away, area: Area, map: &mut Map) {
        let g = scene.geometry;
        // A symbol with a pin on them keeps its body's margin as far as the pin's tip stays clear of it
        let body = self.part.max(self.weights.step);
        let mut own: BTreeMap<usize, i64> = BTreeMap::new();
        for p in ties.iter().flat_map(|t| &scene.ties[*t].pins) {
            let pin = &g.symbols[p.symbol].pins[p.pin];
            let m = own.entry(p.symbol).or_insert(body);
            *m = (*m).min(tip(scene, p.symbol, pin.at, pin.outward));
        }
        let mine = |t: Option<usize>| t.is_some_and(|t| ties.contains(&t));
        for i in scene.items_near(area.part.grown(self.margin_max().max(body))) {
            let item = &scene.items[i];
            if (mine(item.tie) && !stays(scene, item))
                || away.has(item)
                || item.kind.is_wire()
                || !item.rect.overlaps(area.window)
            {
                continue;
            }
            let owned = item
                .owner
                .and_then(|o| own.get(&o))
                .filter(|_| of_symbol(item.kind));
            let margin = match (owned, item.kind) {
                (Some(m), ItemKind::Body) => *m,
                (Some(_), ItemKind::Pin) => self.part,
                (Some(_), _) => 0,
                (None, ItemKind::Body) => body,
                (None, kind) => self.margin(kind),
            };
            map.block(item.rect.grown(margin));
        }
    }
}

/// Where a [`Map`] is laid: what stands in `window` counts, the wire runs in the `part` of it
#[derive(Clone, Copy)]
pub(super) struct Area {
    window: Rect,
    part: Rect,
}

impl From<Rect> for Area {
    fn from(window: Rect) -> Area {
        Area {
            window,
            part: window,
        }
    }
}

/// The window, open past each edge of the paper it lies on: a [`window`] is cut off there, the wires it was made
/// around are not
fn past_paper(scene: &Scene, window: Rect) -> Rect {
    /// Farther than any sheet is drawn
    const FAR: i64 = 1 << 50;
    let (w, h) = scene.geometry.paper_size;
    let mut r = window;
    if r.min.x <= 0 {
        r.min.x = -FAR;
    }
    if r.min.y <= 0 {
        r.min.y = -FAR;
    }
    if r.max.x >= w {
        r.max.x = FAR;
    }
    if r.max.y >= h {
        r.max.y = FAR;
    }
    r
}

/// Whether the item is a port that a new wire leaves in place: a hierarchical or global label. A local label is
/// what the wire replaces.
pub(super) fn stays(scene: &Index, item: &Item) -> bool {
    let port = |l: &DrawnLabel| matches!(l.kind, LabelKind::Global | LabelKind::Hierarchical);
    item.kind == ItemKind::Label && scene.labels(&item.uuid).any(port)
}

/// Whether an item belongs to a symbol: its body, a pin with its texts, a field
pub(super) fn of_symbol(k: ItemKind) -> bool {
    matches!(
        k,
        ItemKind::Body | ItemKind::Pin | ItemKind::PinName | ItemKind::PinNumber | ItemKind::Field
    )
}

/// How far a pin's tip stands out of its symbol's body the way the pin points: its length where the body is not
/// drawn, nothing where the body reaches past it
fn tip(scene: &Index, symbol: usize, at: Pt, out: Dir) -> i64 {
    let bodies = scene
        .owned_items(symbol)
        .filter(|i| i.kind == ItemKind::Body);
    let Some(r) = Rect::around(bodies.flat_map(|i| [i.rect.min, i.rect.max])) else {
        return 0;
    };
    let d = match out {
        Dir::Right => at.x - r.max.x,
        Dir::Left => r.min.x - at.x,
        Dir::Down => at.y - r.max.y,
        Dir::Up => r.min.y - at.y,
    };
    d.max(0)
}

/// What a map leaves out as if it were not drawn: a part about to move, with the ties that move with it, and wires
/// and labels drawn again elsewhere, by UUID
#[derive(Default)]
pub(super) struct Away<'g> {
    pub ties: &'g [usize],
    pub symbols: &'g [usize],
    pub gone: &'g [String],
}

impl Away<'_> {
    /// Whether the item is left out
    pub fn has(&self, item: &Item) -> bool {
        item.tie.is_some_and(|t| self.ties.contains(&t))
            || self.gone.contains(&item.uuid)
            || (of_symbol(item.kind) && item.owner.is_some_and(|o| self.symbols.contains(&o)))
    }

    /// The items left out, in the scene's order
    pub fn items<'s>(&self, scene: &Index<'s, '_>) -> Vec<&'s Item> {
        let on = self.ties.iter().flat_map(|t| scene.on_tie(*t));
        let owned = self.symbols.iter().flat_map(|s| scene.owned(*s));
        let named = self.gone.iter().flat_map(|u| scene.named(u));
        let all: BTreeSet<usize> = on.chain(owned).chain(named).copied().collect();
        let items = &scene.scene().items;
        let left_out = all.into_iter().map(|i| &items[i]);
        left_out.filter(|i| self.has(i)).collect()
    }
}

/// The window a route between these points is searched in: their box and [`REACH`] around it, on the paper
pub(super) fn window(scene: &Scene, points: impl IntoIterator<Item = Pt>) -> Option<Rect> {
    let (w, h) = scene.geometry.paper_size;
    let paper = Rect::of(Pt::new(0, 0), Pt::new(w, h));
    let around = Rect::around(points)?.grown(REACH);
    around.intersection(paper)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_area_holds_what_the_limit_reaches() {
        let wiring = Wiring {
            weights: Weights {
                len: 1.0,
                bend: 2.0,
                cross: 4.0,
                cross_near: 8.0,
                step: 2 * GRID,
            },
            part: 0,
            power: 0,
            text: 0,
        };
        let at = |x: i64| End::Point(Pt::new(x * GRID, 0), None);
        let window = Rect::of(Pt::new(0, 0), Pt::new(400 * GRID, 0)).grown(REACH);
        let part = |goals: &[End]| {
            let area = wiring.reached(window, &[at(0)], goals, 20.0);
            area.map(|a| a.part)
        };
        // 20 steps of two grid pitches: 40 pitches
        assert!(part(&[at(100)]).is_none());
        let near = part(&[at(100), at(30)]).expect("30 pitches away");
        assert!(near.contains(Pt::new(0, 0)) && near.contains(Pt::new(30 * GRID, 0)));
        assert!(near.max.x < 50 * GRID);
        // Without a limit all of the window
        let open = wiring.reached(window, &[at(0)], &[at(100)], f64::INFINITY);
        assert_eq!(open.map(|a| a.part), Some(window));
    }
}
