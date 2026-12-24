//! The tool that draws wires.

use crate::edit::{
    Addition, Effect, Event, ItemId, Key, Operation, Pointer, Preview, SnapKind, SnapPoint,
    Surroundings, Tool, snap,
};
use erc_model::Pt;
use erc_model::geometry::Segment;
use std::collections::BTreeSet;

/// Draws wires from click to click, right-angled, and adds them all at once with Enter or a double click.
///
/// - A junction is added with them where one ends in the middle of another wire: without it the two do not connect.
/// - `R` puts the corner on the other side.
/// - Backspace takes the last click back.
/// - Escape drops the wires in hand; with none in hand the tool is done.
#[derive(Clone, Debug, Default)]
pub struct WireTool {
    /// The first click
    start: Option<SnapPoint>,
    /// What each further click added
    legs: Vec<Leg>,
    /// Where the next click would be
    pointer: Option<SnapPoint>,
    /// Which way a leg leaves the last click
    first: Axis,
}

/// The wires from one click to the next
#[derive(Clone, Debug)]
struct Leg {
    /// One wire, or two with a corner between them
    wires: Vec<Segment>,
    /// The click it ends at
    to: SnapPoint,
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
        self.legs.iter().flat_map(|l| l.wires.iter().copied())
    }

    /// The last click
    fn end(&self) -> Option<Pt> {
        self.clicks().last().map(|c| c.at)
    }

    fn clicks(&self) -> impl Iterator<Item = SnapPoint> + '_ {
        self.start.into_iter().chain(self.legs.iter().map(|l| l.to))
    }

    /// Where the wires in hand need a junction: in the middle of a wire, and where more than two ends meet. Of a wire
    /// end on the sheet it is not known how many wires end there, so it counts as one.
    fn junctions(&self) -> BTreeSet<Pt> {
        let on_sheet = |kind: SnapKind, at: Pt| self.clicks().any(|c| c.kind == kind && c.at == at);
        let is_needed = |at: &Pt| {
            let ends = self.drawn().flat_map(|w| [w.a, w.b]);
            let ends = ends.filter(|end| end == at).count();
            let ends = ends + usize::from(on_sheet(SnapKind::WireEnd, *at));
            let is_inside = |w: Segment| w.contains(*at) && w.a != *at && w.b != *at;
            on_sheet(SnapKind::Wire, *at) || ends > 2 || self.drawn().any(is_inside)
        };
        let places = self.drawn().flat_map(|w| [w.a, w.b]);
        places.filter(is_needed).collect()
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
            self.start = Some(to);
            return Vec::new();
        };
        match self.leg(from, to.at) {
            Some(wires) => {
                self.legs.push(Leg { wires, to });
                Vec::new()
            }
            None => vec![Effect::Refuse(
                "The wire would lie on one that is being drawn".into(),
            )],
        }
    }

    /// Adds the wires in hand; the next click starts anew
    fn add(&mut self) -> Vec<Effect> {
        let wire = |s: Segment| Addition::Wire {
            id: ItemId::random(),
            a: s.a,
            b: s.b,
        };
        let junction = |at| Addition::Junction {
            id: ItemId::random(),
            at,
        };
        let junctions = self.junctions().into_iter().map(junction);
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

    fn key(&mut self, key: Key) -> Vec<Effect> {
        match key {
            Key::Enter if self.start.is_some() && self.legs.is_empty() => {
                vec![Effect::Refuse("Click where the wire ends first".into())]
            }
            Key::Enter => self.add(),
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
            Event::DoubleClick(_) => self.add(),
            Event::Key(key, _) => self.key(key),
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
    use crate::edit::{Grid, Hit, HitTest, Modifiers, SnapSource};
    use erc_model::geometry::Rect;
    use std::collections::{BTreeSet, HashSet};

    /// A sheet with nothing on it but places to snap to
    struct Places(Vec<SnapPoint>);

    impl SnapSource for Places {
        fn near(&self, at: Pt, reach: i64) -> Vec<SnapPoint> {
            let near =
                |p: &&SnapPoint| (p.at.x - at.x).abs() <= reach && (p.at.y - at.y).abs() <= reach;
            self.0.iter().filter(near).copied().collect()
        }
    }

    impl HitTest for Places {
        fn hit(&self, _at: Pt, _reach: i64) -> Option<Hit> {
            None
        }

        fn inside(&self, _frame: Rect) -> Vec<Hit> {
            Vec::new()
        }
    }

    /// Two pins off the grid of 100, and a place on a wire
    fn places() -> Places {
        let place = |x, y, kind| SnapPoint {
            at: Pt::new(x, y),
            kind,
        };
        Places(vec![
            place(103, 204, SnapKind::Pin),
            place(507, 408, SnapKind::Pin),
            place(900, 900, SnapKind::Wire),
        ])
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
        let places = places();
        let on = Surroundings {
            hits: &places,
            snaps: &places,
            grid: Grid(100),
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
        does(&mut tool, &[Event::Move(pointer(100, 200))]);
        let around = [
            wire((0, 0), (300, 0)),
            wire((300, 0), (300, 200)),
            wire((300, 200), (100, 200)),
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

    #[test]
    fn a_wire_without_an_end_is_refused() {
        let mut tool = WireTool::default();
        let open = does(&mut tool, &[click(0, 0), press(Key::Enter)]);
        assert!(matches!(open[..], [Effect::Refuse(_)]), "{open:?}");
    }
}
