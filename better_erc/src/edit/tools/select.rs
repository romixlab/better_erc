//! The tool that is there from the start: it points, selects and opens, and changes nothing.

use crate::edit::{Effect, Event, Key, Surroundings, Target, Tool};
use std::sync::Arc;

/// Lights what the pointer is on, selects it with a click, opens a sheet symbol with a double click
#[derive(Clone, Copy, Debug, Default)]
pub struct SelectTool;

impl Tool for SelectTool {
    fn name(&self) -> &'static str {
        "Select"
    }

    fn event(&mut self, event: Event, on: &Surroundings<'_>) -> Vec<Effect> {
        match event {
            Event::Move(p) => {
                let hit = on.hits.hit(p.at, p.reach).filter(|h| !h.items.is_empty());
                hit.map(|h| Effect::Hover(h.items)).into_iter().collect()
            }
            Event::Click(p) => {
                let hit = on.hits.hit(p.at, p.reach);
                let items = hit.map_or_else(|| Arc::from([]), |h| h.items);
                match p.modifiers.ctrl || p.modifiers.shift {
                    // A click beside the parts with the key held keeps the selection
                    true if items.is_empty() => Vec::new(),
                    true => vec![Effect::Toggle(items)],
                    false => vec![Effect::Select(items)],
                }
            }
            Event::DoubleClick(p) => {
                let hit = on.hits.hit(p.at, p.reach);
                let sheet = hit.filter(|h| h.target == Target::Sheet);
                let sheet = sheet.and_then(|h| h.items.first().cloned());
                sheet.map(Effect::Open).into_iter().collect()
            }
            Event::Key(Key::Escape, _) => vec![Effect::Select(Arc::from([]))],
            Event::Key(..)
            | Event::Typed(_)
            | Event::Leave
            | Event::DragStart(_)
            | Event::Drag(_)
            | Event::DragEnd(_) => Vec::new(),
        }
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
        SelectTool.event(event, &on)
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
}
