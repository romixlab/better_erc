//! The tool that is there from the start: it points, selects and opens, and changes nothing.

use crate::edit::{
    Again, Effect, Event, Hit, Key, Pointer, Preview, Surroundings, Taking, Target, Tool,
};
use crate::workspace::ItemRef;
use erc_model::Pt;
use erc_model::geometry::Rect;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Lights what the pointer is on, selects it with a click, opens a sheet symbol with a double click.
///
/// - A click where several things lie on each other selects the first, the next click there the one under it. A double
///   click is one click for this: it goes no further down.
/// - A drag with Shift draws a frame that selects: from left to right what is whole in it, from right to left also what
///   it touches. With Ctrl too it adds to the selection.
/// - Escape drops the frame; without one it clears the selection.
#[derive(Clone, Debug, Default)]
pub struct SelectTool {
    /// Where the last click was, and what it selected
    last: Option<(Pt, Arc<[ItemRef]>)>,
    /// What `last` was before a click that went one further down
    before: Option<(Pt, Arc<[ItemRef]>)>,
    /// The corners of the frame that is being drawn, the first one first
    frame: Option<(Pt, Pt)>,
}

impl SelectTool {
    /// [`Tool::name`]
    pub const NAME: &'static str = "Select";

    /// What clicks at the pointer select in turn, the place of the next one in it, and whether one was made
    fn turns(&self, p: Pointer, on: &Surroundings<'_>) -> (Vec<Hit>, usize, bool) {
        let mut pile = on.hits.pile(p.at, p.reach);
        // The mark of a finding on a part stands for the same as the part under it
        let mut seen: BTreeSet<Arc<[ItemRef]>> = BTreeSet::new();
        pile.retain(|h| !h.items.is_empty() && seen.insert(Arc::clone(&h.items)));
        let near = |a: i64, b: i64| (a - b).abs() <= p.reach;
        let last = self.last.as_ref();
        let last = last.filter(|(at, items)| {
            near(at.x, p.at.x) && near(at.y, p.at.y) && is_selected(items, on.selection)
        });
        let last = last.and_then(|(_, items)| pile.iter().position(|h| h.items == *items));
        let next = last.map_or(0, |at| (at + 1) % pile.len());
        (pile, next, last.is_some())
    }

    fn click(&mut self, p: Pointer, on: &Surroundings<'_>) -> Vec<Effect> {
        let (pile, next, is_further) = self.turns(p, on);
        let last = self.last.take();
        self.before = last.filter(|_| is_further);
        if p.modifiers.ctrl || p.modifiers.shift {
            self.before = None;
            // A click beside the parts with the key held keeps the selection
            let first = pile.into_iter().next();
            return first.map(|h| Effect::Toggle(h.items)).into_iter().collect();
        }
        let hit = pile.into_iter().nth(next);
        let items = hit.map_or_else(|| Arc::from([]), |h| h.items);
        self.last = Some((p.at, Arc::clone(&items)));
        vec![Effect::Select(items)]
    }

    /// Ends the frame at the pointer
    fn take(&mut self, p: Pointer, on: &Surroundings<'_>) -> Vec<Effect> {
        let Some((from, _)) = self.frame.take() else {
            return Vec::new();
        };
        self.last = None;
        self.before = None;
        let (frame, taking) = frame((from, p.at));
        let framed = on.hits.framed(frame, taking);
        let mut items: BTreeSet<ItemRef> = match p.modifiers.ctrl {
            true => on.selection.clone(),
            false => BTreeSet::new(),
        };
        items.extend(framed.iter().flat_map(|h| h.items.iter().cloned()));
        vec![Effect::Select(items.into_iter().collect())]
    }
}

/// Whether the selection is these items and nothing else
fn is_selected(items: &[ItemRef], selection: &BTreeSet<ItemRef>) -> bool {
    items.iter().all(|i| selection.contains(i)) && selection.iter().all(|i| items.contains(i))
}

/// The box between the corners of a frame, and what it takes by the way it was drawn
fn frame((from, to): (Pt, Pt)) -> (Rect, Taking) {
    let taking = match to.x < from.x {
        true => Taking::Touched,
        false => Taking::Whole,
    };
    (Rect::of(from, to), taking)
}

impl Tool for SelectTool {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn uses_shift_drag(&self) -> bool {
        true
    }

    fn event(&mut self, event: Event, on: &Surroundings<'_>) -> Vec<Effect> {
        match event {
            // Under a frame nothing is lit
            Event::Move(_) if self.frame.is_some() => Vec::new(),
            Event::Move(p) => {
                let hit = on.hits.hit(p.at, p.reach).filter(|h| !h.items.is_empty());
                hit.map(|h| Effect::Hover(h.items)).into_iter().collect()
            }
            Event::Click(p) => self.click(p, on),
            Event::DoubleClick(p) => {
                let hit = on.hits.hit(p.at, p.reach);
                let sheet = hit.filter(|h| h.target == Target::Sheet);
                let sheet = sheet.and_then(|h| h.items.first().cloned());
                // Its second click came as a click too
                let back = self.before.take().map(|(at, items)| {
                    self.last = Some((at, Arc::clone(&items)));
                    Effect::Select(items)
                });
                back.into_iter().chain(sheet.map(Effect::Open)).collect()
            }
            Event::DragStart(p) => {
                self.frame = Some((p.at, p.at));
                Vec::new()
            }
            Event::Drag(p) => {
                if let Some((_, to)) = &mut self.frame {
                    *to = p.at;
                }
                Vec::new()
            }
            Event::DragEnd(p) => self.take(p, on),
            Event::Key(Key::Escape, _) => match self.frame.take() {
                Some(_) => Vec::new(),
                None => vec![Effect::Select(Arc::from([]))],
            },
            Event::Key(..) | Event::Typed(_) | Event::Leave => Vec::new(),
        }
    }

    fn preview(&self) -> Preview {
        let Some(corners) = self.frame else {
            return Preview::default();
        };
        let (frame, taking) = frame(corners);
        Preview {
            frame: Some(frame),
            taking,
            ..Preview::default()
        }
    }

    fn again(&self, at: Pointer, on: &Surroundings<'_>) -> Option<Again> {
        let (mut pile, next, is_next) = self.turns(at, on);
        if pile.len() < 2 {
            return None;
        }
        // Before the first click it is the second that selects something else
        let at = if is_next { next } else { 1 };
        Some(Again {
            hit: pile.swap_remove(at),
            is_next,
        })
    }

    fn cancel(&mut self) {
        *self = SelectTool::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{Grid, Hit, HitTest, Modifiers, NoSnaps, Pointer};
    use crate::workspace::ItemRef;
    use erc_model::Pt;
    use erc_model::geometry::Rect;
    use std::collections::BTreeSet;

    /// A part left of the origin, a sheet symbol right of it from 100 on
    struct Two;

    fn item(text: &str) -> ItemRef {
        text.parse().unwrap()
    }

    impl HitTest for Two {
        fn hit(&self, at: Pt, _reach: i64) -> Option<Hit> {
            let (target, name) = match at.x {
                ..0 => (Target::Part, "p:b/R1"),
                100.. => (Target::Sheet, "p:b/sheet:/A/"),
                _ => return None,
            };
            Some(Hit {
                target,
                name: name.into(),
                items: Arc::from([item(name)]),
                id: None,
                field: None,
                rect: Rect::of(at, at),
            })
        }

        fn inside(&self, _frame: Rect) -> Vec<Hit> {
            Vec::new()
        }
    }

    fn pointer(x: i64) -> Pointer {
        Pointer {
            at: Pt::new(x, 0),
            reach: 0,
            modifiers: Modifiers::default(),
        }
    }

    fn does(event: Event) -> Vec<Effect> {
        let on = Surroundings {
            hits: &Two,
            snaps: &NoSnaps,
            grid: Grid::default(),
            selection: &BTreeSet::new(),
        };
        SelectTool::default().event(event, &on)
    }

    #[test]
    fn a_click_selects_and_beside_the_parts_it_clears() {
        let part = Arc::from([item("p:b/R1")]);
        assert_eq!(does(Event::Click(pointer(-1))), [Effect::Select(part)]);
        let nothing = Effect::Select(Arc::from([]));
        assert_eq!(does(Event::Click(pointer(50))), [nothing]);
    }

    #[test]
    fn a_click_with_the_key_adds_and_beside_the_parts_keeps_the_selection() {
        let held = |x| Pointer {
            modifiers: Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
            ..pointer(x)
        };
        let part = Arc::from([item("p:b/R1")]);
        assert_eq!(does(Event::Click(held(-1))), [Effect::Toggle(part)]);
        assert_eq!(does(Event::Click(held(50))), []);
    }

    #[test]
    fn a_double_click_opens_a_sheet_and_not_a_part() {
        let sheet = Effect::Open(item("p:b/sheet:/A/"));
        assert_eq!(does(Event::DoubleClick(pointer(100))), [sheet]);
        assert_eq!(does(Event::DoubleClick(pointer(-1))), []);
    }

    #[test]
    fn the_pointer_lights_what_it_is_on() {
        let part = Arc::from([item("p:b/R1")]);
        assert_eq!(does(Event::Move(pointer(-1))), [Effect::Hover(part)]);
        assert_eq!(does(Event::Move(pointer(50))), []);
    }

    /// A pin on a part, under the mark of a finding on that part
    struct Pile;

    const PIN: &str = "p:b/R1.1";
    const PART: &str = "p:b/R1";

    impl HitTest for Pile {
        fn hit(&self, at: Pt, reach: i64) -> Option<Hit> {
            self.pile(at, reach).into_iter().next()
        }

        fn pile(&self, at: Pt, _reach: i64) -> Vec<Hit> {
            let all = [
                (Target::Finding, PART),
                (Target::Pin, PIN),
                (Target::Part, PART),
            ];
            let hit = |(target, name): (Target, &str)| Hit {
                target,
                name: name.into(),
                items: Arc::from([item(name)]),
                id: None,
                field: None,
                rect: Rect::of(at, at),
            };
            all.map(hit).into()
        }

        fn inside(&self, _frame: Rect) -> Vec<Hit> {
            Vec::new()
        }

        fn framed(&self, frame: Rect, taking: Taking) -> Vec<Hit> {
            let first = usize::from(taking == Taking::Touched);
            self.pile(frame.min, 0).into_iter().skip(first).collect()
        }
    }

    /// A tool on [`Pile`] with the selection its effects lead to
    #[derive(Default)]
    struct Used {
        tool: SelectTool,
        selection: BTreeSet<ItemRef>,
    }

    impl Used {
        /// What is selected after an event
        fn after(&mut self, event: Event) -> Vec<String> {
            let on = Surroundings {
                hits: &Pile,
                snaps: &NoSnaps,
                grid: Grid::default(),
                selection: &self.selection,
            };
            let effects = self.tool.event(event, &on);
            for effect in effects {
                if let Effect::Select(items) = effect {
                    self.selection = items.iter().cloned().collect();
                }
            }
            self.selection.iter().map(ToString::to_string).collect()
        }

        fn again(&self, at: Pointer) -> (String, bool) {
            let on = Surroundings {
                hits: &Pile,
                snaps: &NoSnaps,
                grid: Grid::default(),
                selection: &self.selection,
            };
            let again = self.tool.again(at, &on).expect("two things are there");
            (again.hit.name, again.is_next)
        }
    }

    #[test]
    fn the_next_click_at_a_place_selects_what_lies_under() {
        let mut used = Used::default();
        assert_eq!(used.again(pointer(0)), (PIN.into(), false));
        assert_eq!(used.after(Event::Click(pointer(0))), [PART]);
        assert_eq!(used.again(pointer(0)), (PIN.into(), true));
        assert_eq!(used.after(Event::Click(pointer(0))), [PIN]);
        // The mark and the part are the same, so it is the turn of the first
        assert_eq!(used.after(Event::Click(pointer(0))), [PART]);
        // Another place begins with its first
        assert_eq!(used.after(Event::Click(pointer(9))), [PART]);
    }

    #[test]
    fn a_double_click_goes_no_further_down() {
        let mut used = Used::default();
        used.after(Event::Click(pointer(0)));
        assert_eq!(used.after(Event::Click(pointer(0))), [PIN]);
        assert_eq!(used.after(Event::DoubleClick(pointer(0))), [PART]);
        assert_eq!(used.after(Event::Click(pointer(0))), [PIN]);
    }

    #[test]
    fn the_way_a_frame_is_drawn_says_what_it_takes() {
        let mut used = Used::default();
        used.after(Event::DragStart(pointer(0)));
        used.after(Event::Drag(pointer(5)));
        assert_eq!(used.tool.preview().taking, Taking::Whole);
        assert_eq!(used.after(Event::DragEnd(pointer(5))), [PART, PIN]);
        assert_eq!(used.tool.preview().frame, None);

        used.after(Event::DragStart(pointer(5)));
        used.after(Event::Drag(pointer(0)));
        assert_eq!(used.tool.preview().taking, Taking::Touched);
        // The first Escape is for the frame
        let escape = Event::Key(Key::Escape, Modifiers::default());
        assert_eq!(used.after(escape.clone()), [PART, PIN]);
        assert_eq!(used.tool.preview().frame, None);
        assert_eq!(used.after(escape), Vec::<String>::new());
    }
}
