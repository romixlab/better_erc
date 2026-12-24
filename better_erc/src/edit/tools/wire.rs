//! The tool that draws wires.

use crate::edit::{
    Addition, Effect, Event, ItemId, Key, Operation, Pointer, Preview, SnapKind, SnapPoint,
    SnapSource, Surroundings, Tool, snap,
};
use erc_model::Pt;
use erc_model::geometry::Segment;
use std::collections::BTreeSet;

/// Draws wires from click to click, right-angled, and adds them all at once with Enter or a double click.
///
/// - Junctions are added with them where a wire or a pin ends in the middle of a wire: without one they do not connect.
///   What is on the sheet is looked at when the wires are added, so it may have changed since the clicks.
/// - `R` puts the corner on the other side.
/// - Backspace takes the last click back.
/// - Escape drops the wires in hand; with none in hand the tool is done.
#[derive(Clone, Debug, Default)]
pub struct WireTool {
    /// The first click
    start: Option<Pt>,
    /// What each further click added: one wire, or two with a corner between them
    legs: Vec<Vec<Segment>>,
    /// Where the next click would be
    pointer: Option<SnapPoint>,
    /// Which way a leg leaves the last click
    first: Axis,
}

/// The way of the first wire of a leg
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Axis {
    #[default]
    Horizontal,
    Vertical,
}

impl Axis {
    fn other(self) -> Axis {
        match self {
            Axis::Horizontal => Axis::Vertical,
            Axis::Vertical => Axis::Horizontal,
        }
    }

    /// The wires between two places, the first one this way; none when they are the same place
    fn route(self, from: Pt, to: Pt) -> Vec<Segment> {
        let corner = match self {
            Axis::Horizontal => Pt::new(to.x, from.y),
            Axis::Vertical => Pt::new(from.x, to.y),
        };
        let both = [Segment::new(from, corner), Segment::new(corner, to)];
        both.into_iter().filter(|s| !s.is_empty()).collect()
    }
}

impl WireTool {
    fn drawn(&self) -> impl Iterator<Item = Segment> + '_ {
        self.legs.iter().flatten().copied()
    }

    /// The last click
    fn end(&self) -> Option<Pt> {
        self.drawn().last().map(|w| w.b).or(self.start)
    }

    /// Where the wires in hand need a junction: where something ends in the middle of a wire, and where more than two
    /// wires end
    fn junctions(&self, sheet: &dyn SnapSource) -> BTreeSet<Pt> {
        let ends = self.drawn().flat_map(|w| [w.a, w.b]);
        let passed = self.drawn().flat_map(|w| ends_on(w, sheet));
        let is_needed = |at: &Pt| {
            let there = Meeting::on(sheet, *at);
            let own = self.drawn().filter(|w| w.contains(*at));
            let (ending, through): (Vec<_>, Vec<_>) = own.partition(|w| w.a == *at || w.b == *at);
            let ends = there.ends + ending.len();
            let is_through = there.through + through.len() > 0;
            ends > 2 || (is_through && ends + there.pins > 0)
        };
        ends.chain(passed).filter(is_needed).collect()
    }

    /// The wires from the last click to a place. The corner changes its side where they would else lie on a wire in
    /// hand; `None` when they do so on both sides.
    fn leg(&self, from: Pt, to: Pt) -> Option<Vec<Segment>> {
        let mut routes = [self.first, self.first.other()].map(|axis| axis.route(from, to));
        let is_free = |route: &[Segment]| {
            let mut wires = route.iter();
            wires.all(|new| self.drawn().all(|old| !overlap(*new, old)))
        };
        let free = routes.iter().position(|r| is_free(r))?;
        Some(std::mem::take(&mut routes[free]))
    }

    fn click(&mut self, to: SnapPoint) -> Vec<Effect> {
        // The second click of a double click is at the end already
        if self.end() == Some(to.at) {
            return Vec::new();
        }
        let Some(from) = self.end() else {
            self.start = Some(to.at);
            return Vec::new();
        };
        match self.leg(from, to.at) {
            Some(leg) => {
                self.legs.push(leg);
                Vec::new()
            }
            None => vec![Effect::Refuse(
                "The wire would lie on one that is being drawn".into(),
            )],
        }
    }

    /// Adds the wires in hand; the next click starts anew
    fn add(&mut self, sheet: &dyn SnapSource) -> Vec<Effect> {
        let wire = |s: Segment| Addition::Wire {
            id: ItemId::random(),
            a: s.a,
            b: s.b,
        };
        let junction = |at| Addition::Junction {
            id: ItemId::random(),
            at,
        };
        let junctions = self.junctions(sheet).into_iter().map(junction);
        let items: Vec<Addition> = self.drawn().map(wire).chain(junctions).collect();
        if items.is_empty() {
            return Vec::new();
        }
        self.drop_wires();
        vec![Effect::Apply {
            name: "Add wire".into(),
            operation: Operation::Add(items),
        }]
    }

    fn drop_wires(&mut self) {
        self.start = None;
        self.legs.clear();
    }

    fn key(&mut self, key: Key, sheet: &dyn SnapSource) -> Vec<Effect> {
        match key {
            Key::Enter if self.start.is_some() && self.legs.is_empty() => {
                vec![Effect::Refuse("Click where the wire ends first".into())]
            }
            Key::Enter => self.add(sheet),
            Key::Escape if self.start.is_none() => vec![Effect::Finish],
            Key::Escape => {
                self.drop_wires();
                Vec::new()
            }
            Key::Backspace => {
                if self.legs.pop().is_none() {
                    self.start = None;
                }
                Vec::new()
            }
            Key::Letter('r') => {
                self.first = self.first.other();
                Vec::new()
            }
            Key::Letter(_) | Key::Delete => Vec::new(),
        }
    }
}

impl Tool for WireTool {
    fn name(&self) -> &'static str {
        "Wire"
    }

    fn event(&mut self, event: Event, on: &Surroundings<'_>) -> Vec<Effect> {
        let snapped = |p: Pointer| snap(p.at, p.reach, on.snaps, on.grid);
        match event {
            Event::Move(p) => {
                self.pointer = Some(snapped(p));
                Vec::new()
            }
            Event::Leave => {
                self.pointer = None;
                Vec::new()
            }
            Event::Click(p) => {
                let to = snapped(p);
                self.pointer = Some(to);
                self.click(to)
            }
            Event::DoubleClick(_) => self.add(on.snaps),
            Event::Key(key, _) => self.key(key, on.snaps),
            Event::Typed(_) | Event::DragStart(_) | Event::Drag(_) | Event::DragEnd(_) => {
                Vec::new()
            }
        }
    }

    fn preview(&self) -> Preview {
        let next = self.end().zip(self.pointer);
        let next = next.and_then(|(from, to)| self.leg(from, to.at));
        Preview {
            wires: self.drawn().chain(next.into_iter().flatten()).collect(),
            snapped: self.pointer,
            ..Preview::default()
        }
    }

    fn cancel(&mut self) {
        *self = WireTool::default();
    }
}

/// What of the sheet meets at a place
struct Meeting {
    pins: usize,
    /// Wires that end there
    ends: usize,
    /// Wires that run through
    through: usize,
}

impl Meeting {
    fn on(sheet: &dyn SnapSource, at: Pt) -> Meeting {
        // 1 nm, as the distance to a slanted wire is rounded
        let near = sheet.near(at, 1);
        let count = |is: &dyn Fn(&SnapPoint) -> bool| near.iter().filter(|p| is(p)).count();
        let ends = count(&|p| p.kind == SnapKind::WireEnd && p.at == at);
        // The place a wire gives is on the grid and can be another one. A wire that ends here gives one too.
        let wires = count(&|p| p.kind == SnapKind::Wire);
        Meeting {
            pins: count(&|p| matches!(p.kind, SnapKind::Pin | SnapKind::SheetPin) && p.at == at),
            ends,
            through: wires.saturating_sub(ends),
        }
    }
}

/// The pins and the ends of wires of the sheet that lie on a new wire
fn ends_on(wire: Segment, sheet: &dyn SnapSource) -> Vec<Pt> {
    let half = |a: i64, b: i64| a + (b - a) / 2;
    let middle = Pt::new(half(wire.a.x, wire.b.x), half(wire.a.y, wire.b.y));
    let near = sheet.near(middle, wire.len() / 2 + 1).into_iter();
    let ends = near.filter(|p| {
        let is_end = matches!(
            p.kind,
            SnapKind::Pin | SnapKind::SheetPin | SnapKind::WireEnd
        );
        is_end && wire.contains(p.at)
    });
    ends.map(|p| p.at).collect()
}

/// Whether two right-angled wires share more than a point
fn overlap(a: Segment, b: Segment) -> bool {
    let (a, b) = (a.bbox(), b.bbox());
    let width = a.max.x.min(b.max.x) - a.min.x.max(b.min.x);
    let height = a.max.y.min(b.max.y) - a.min.y.max(b.min.y);
    // Of two that cross both are 0, and of two apart one is negative
    width.min(height) == 0 && width.max(height) > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{Grid, Hit, HitTest, Modifiers};
    use erc_model::geometry::Rect;
    use std::collections::{BTreeSet, HashSet};

    const GRID: Grid = Grid(100);

    /// A sheet with pins, and wires that are level or upright
    #[derive(Default)]
    struct Sheet {
        pins: Vec<Pt>,
        wires: Vec<Segment>,
    }

    impl SnapSource for Sheet {
        fn near(&self, at: Pt, reach: i64) -> Vec<SnapPoint> {
            let is_near = |p: &Pt| Segment::new(*p, *p).distance_to(at) <= reach as f64;
            let of_kind = |kind| move |at| SnapPoint { at, kind };
            let pins = self.pins.iter().copied().filter(is_near);
            let ends = self.wires.iter().flat_map(|w| [w.a, w.b]).filter(is_near);
            let wires = self.wires.iter().map(|w| (w.distance_to(at), w.bbox()));
            let wires = wires.filter(|(distance, _)| *distance <= reach as f64);
            // The point of the grid on the wire, as the sheets of the app give it
            let on_wires = wires.map(|(_, r)| {
                let nearest = GRID.nearest(at);
                let x = nearest.x.clamp(r.min.x, r.max.x);
                Pt::new(x, nearest.y.clamp(r.min.y, r.max.y))
            });
            let mut found: Vec<SnapPoint> = pins.map(of_kind(SnapKind::Pin)).collect();
            found.extend(ends.map(of_kind(SnapKind::WireEnd)));
            found.extend(on_wires.map(of_kind(SnapKind::Wire)));
            found
        }
    }

    impl HitTest for Sheet {
        fn hit(&self, _at: Pt, _reach: i64) -> Option<Hit> {
            None
        }

        fn inside(&self, _frame: Rect) -> Vec<Hit> {
            Vec::new()
        }
    }

    /// Two pins off the grid of 100, and a level wire
    fn places() -> Sheet {
        Sheet {
            pins: vec![Pt::new(103, 204), Pt::new(507, 408)],
            wires: vec![wire((700, 900), (1000, 900))],
        }
    }

    fn pointer(x: i64, y: i64) -> Pointer {
        Pointer {
            at: Pt::new(x, y),
            reach: 10,
            modifiers: Modifiers::default(),
        }
    }

    /// Gives the events to the tool, in their order; what it answers to all of them
    fn does(tool: &mut WireTool, events: &[Event]) -> Vec<Effect> {
        does_on(&places(), tool, events)
    }

    fn does_on(sheet: &Sheet, tool: &mut WireTool, events: &[Event]) -> Vec<Effect> {
        let on = Surroundings {
            hits: sheet,
            snaps: sheet,
            grid: GRID,
            selection: &BTreeSet::new(),
        };
        let answers = events.iter().flat_map(|e| tool.event(*e, &on));
        answers.collect()
    }

    fn click(x: i64, y: i64) -> Event {
        Event::Click(pointer(x, y))
    }

    fn press(key: Key) -> Event {
        Event::Key(key, Modifiers::default())
    }

    fn wire(a: (i64, i64), b: (i64, i64)) -> Segment {
        Segment::new(Pt::new(a.0, a.1), Pt::new(b.0, b.1))
    }

    /// The items of the one addition there is
    fn items(effects: &[Effect]) -> &[Addition] {
        let [
            Effect::Apply {
                operation: Operation::Add(items),
                ..
            },
        ] = effects
        else {
            panic!("not one addition: {effects:?}");
        };
        items
    }

    /// The wires and the UUIDs of the one addition there is
    fn added(effects: &[Effect]) -> (Vec<Segment>, Vec<String>) {
        let of = |item: &Addition| match item {
            Addition::Wire { id, a, b } => (Segment::new(*a, *b), id.0.clone()),
            other => panic!("not a wire: {other:?}"),
        };
        items(effects).iter().map(of).unzip()
    }

    /// The places of the junctions of the one addition there is
    fn junctions(effects: &[Effect]) -> Vec<(i64, i64)> {
        let of = |item: &Addition| match item {
            Addition::Junction { at, .. } => Some((at.x, at.y)),
            _ => None,
        };
        items(effects).iter().filter_map(of).collect()
    }

    #[test]
    fn two_clicks_and_enter_add_right_angled_wires_from_pin_to_pin() {
        let mut tool = WireTool::default();
        let events = [click(100, 200), click(510, 410), press(Key::Enter)];
        let (wires, _) = added(&does(&mut tool, &events));
        let corner = (507, 204);
        assert_eq!(wires, [wire((103, 204), corner), wire(corner, (507, 408))]);
        assert_eq!(does(&mut tool, &[press(Key::Enter)]), [], "added once");
    }

    #[test]
    fn each_wire_has_a_uuid_of_its_own_every_time() {
        let mut tool = WireTool::default();
        let events = [click(100, 200), click(510, 410), press(Key::Enter)];
        let mut ids = added(&does(&mut tool, &events)).1;
        ids.extend(added(&does(&mut tool, &events)).1);
        for id in &ids {
            let groups: Vec<usize> = id.split('-').map(str::len).collect();
            assert_eq!(groups, [8, 4, 4, 4, 12], "{id}");
            let is_hex = |c: char| c == '-' || c.is_ascii_hexdigit();
            assert!(id.chars().all(is_hex), "{id}");
        }
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), 4, "{ids:?}");
    }

    #[test]
    fn a_double_click_ends_the_wire_at_its_place() {
        let mut tool = WireTool::default();
        let twice = [
            click(0, 0),
            click(300, 0),
            click(300, 0),
            Event::DoubleClick(pointer(300, 0)),
        ];
        let (wires, _) = added(&does(&mut tool, &twice));
        assert_eq!(wires, [wire((0, 0), (300, 0))]);
    }

    #[test]
    fn escape_drops_the_wires_and_then_ends_the_tool() {
        let mut tool = WireTool::default();
        let events = [click(0, 0), click(300, 0), press(Key::Escape)];
        assert_eq!(does(&mut tool, &events), []);
        assert_eq!(tool.preview().wires, []);
        assert_eq!(does(&mut tool, &[press(Key::Enter)]), []);
        assert_eq!(does(&mut tool, &[press(Key::Escape)]), [Effect::Finish]);
    }

    #[test]
    fn backspace_takes_the_last_click_back() {
        let mut tool = WireTool::default();
        let events = [
            click(0, 0),
            click(300, 0),
            click(300, 200),
            press(Key::Backspace),
            press(Key::Enter),
        ];
        let (wires, _) = added(&does(&mut tool, &events));
        assert_eq!(wires, [wire((0, 0), (300, 0))]);
    }

    #[test]
    fn the_preview_goes_to_the_snapped_pointer_and_r_turns_the_corner() {
        let mut tool = WireTool::default();
        does(&mut tool, &[click(0, 0), Event::Move(pointer(510, 410))]);
        let preview = tool.preview();
        assert_eq!(preview.snapped.map(|s| s.kind), Some(SnapKind::Pin));
        let end = (507, 408);
        let across = [wire((0, 0), (507, 0)), wire((507, 0), end)];
        assert_eq!(preview.wires, across);
        does(&mut tool, &[press(Key::Letter('r'))]);
        let down = [wire((0, 0), (0, 408)), wire((0, 408), end)];
        assert_eq!(tool.preview().wires, down);
        does(&mut tool, &[Event::Leave]);
        assert_eq!(tool.preview(), Preview::default());
    }

    #[test]
    fn a_wire_does_not_run_back_over_itself() {
        let mut tool = WireTool::default();
        does(&mut tool, &[click(0, 0), click(300, 0)]);
        does(&mut tool, &[Event::Move(pointer(100, 300))]);
        let around = [
            wire((0, 0), (300, 0)),
            wire((300, 0), (300, 300)),
            wire((300, 300), (100, 300)),
        ];
        assert_eq!(tool.preview().wires, around);
        let back = does(&mut tool, &[click(100, 0)]);
        assert!(matches!(back[..], [Effect::Refuse(_)]), "{back:?}");
    }

    #[test]
    fn a_wire_that_ends_on_another_one_brings_one_junction() {
        let mut tool = WireTool::default();
        let on_the_sheet = [click(900, 700), click(900, 900), press(Key::Enter)];
        assert_eq!(junctions(&does(&mut tool, &on_the_sheet)), [(900, 900)]);
        let on_its_own = [
            click(0, 0),
            click(400, 0),
            click(400, 200),
            click(200, 200),
            click(200, 0),
            press(Key::Enter),
        ];
        assert_eq!(junctions(&does(&mut tool, &on_its_own)), [(200, 0)]);
        let taken_back = [
            click(0, 900),
            click(900, 900),
            press(Key::Backspace),
            click(300, 900),
            press(Key::Enter),
        ];
        assert_eq!(junctions(&does(&mut tool, &taken_back)), []);
    }

    /// The junctions of a wire from click to click on a sheet with these wires and pins
    fn joined(
        wires: &[Segment],
        pins: &[(i64, i64)],
        from: (i64, i64),
        to: (i64, i64),
    ) -> Vec<(i64, i64)> {
        let sheet = Sheet {
            pins: pins.iter().map(|p| Pt::new(p.0, p.1)).collect(),
            wires: wires.to_vec(),
        };
        let events = [click(from.0, from.1), click(to.0, to.1), press(Key::Enter)];
        junctions(&does_on(&sheet, &mut WireTool::default(), &events))
    }

    #[test]
    fn what_ends_in_the_middle_of_a_new_wire_gets_a_junction() {
        let upright = [wire((1000, 0), (1000, 1000))];
        let (from, to) = ((0, 1000), (2000, 1000));
        assert_eq!(joined(&upright, &[], from, to), [(1000, 1000)]);
        assert_eq!(joined(&[], &[(630, 1000)], from, to), [(630, 1000)]);
        let crossing = [wire((1000, 0), (1000, 2000))];
        assert_eq!(joined(&crossing, &[], from, to), [], "it only crosses");
    }

    #[test]
    fn a_corner_on_a_wire_gets_a_junction() {
        let level = [wire((0, 1000), (2000, 1000))];
        let found = joined(&level, &[], (-500, 1500), (1000, 1000));
        assert_eq!(found, [(1000, 1000)], "a click");
        let upright = [wire((1000, 0), (1000, 2000))];
        let found = joined(&upright, &[], (0, 1000), (1000, 1500));
        assert!(found.contains(&(1000, 1000)), "{found:?}");
    }

    #[test]
    fn a_junction_is_where_more_than_two_wires_end() {
        let one = [wire((0, 0), (1000, 0))];
        // The end is out of reach, and the wire gives it all the same
        assert_eq!(joined(&one, &[], (960, 0), (1000, 500)), []);
        let two = [one[0], wire((1000, 0), (2000, 0))];
        let found = joined(&two, &[], (1000, 0), (1000, 500));
        assert_eq!(found, [(1000, 0)]);
    }

    #[test]
    fn a_wire_that_moved_away_since_the_click_gets_no_junction() {
        let mut tool = WireTool::default();
        does(&mut tool, &[click(900, 900), click(900, 700)]);
        let moved = Sheet::default();
        let effects = does_on(&moved, &mut tool, &[press(Key::Enter)]);
        assert_eq!(junctions(&effects), []);
    }

    #[test]
    fn a_wire_without_an_end_is_refused() {
        let mut tool = WireTool::default();
        let open = does(&mut tool, &[click(0, 0), press(Key::Enter)]);
        assert!(matches!(open[..], [Effect::Refuse(_)]), "{open:?}");
    }
}
