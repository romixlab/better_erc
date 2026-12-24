//! The tool that places labels.

use crate::edit::{
    Addition, Effect, Event, ItemId, Key, Operation, Pointer, Preview, SnapPoint, Surroundings,
    Tool, snap,
};
use erc_model::LabelKind;
use erc_model::geometry::Dir;

/// Places a local label: its text is typed, and a click puts it where the pointer snapped to.
///
/// - Backspace takes the last character.
/// - Escape drops the text; without a text the tool is done.
#[derive(Clone, Debug, Default)]
pub struct LabelTool {
    /// The text so far, as typed
    text: String,
    /// Where a click would put the label
    pointer: Option<SnapPoint>,
}

impl LabelTool {
    /// Adds the label; the next one starts with an empty text
    fn add(&mut self, to: SnapPoint) -> Vec<Effect> {
        if self.text.trim().is_empty() {
            return vec![Effect::Refuse("Type the text of the label first".into())];
        }
        let text = std::mem::take(&mut self.text);
        vec![Effect::Apply {
            name: format!("Add label {text}"),
            operation: Operation::Add(vec![Addition::Label {
                id: ItemId::random(),
                kind: LabelKind::Local,
                text,
                at: to.at,
                runs: Dir::Right,
            }]),
        }]
    }

    fn key(&mut self, key: Key) -> Vec<Effect> {
        match key {
            Key::Escape if self.text.is_empty() => vec![Effect::Finish],
            Key::Escape => {
                self.text.clear();
                Vec::new()
            }
            Key::Backspace => {
                self.text.pop();
                Vec::new()
            }
            Key::Enter | Key::Delete | Key::Letter(_) => Vec::new(),
        }
    }
}

impl Tool for LabelTool {
    fn name(&self) -> &'static str {
        "Label"
    }

    fn takes_text(&self) -> bool {
        true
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
                self.add(to)
            }
            Event::Typed(c) => {
                if !c.is_control() {
                    self.text.push(c);
                }
                Vec::new()
            }
            Event::Key(key, _) => self.key(key),
            Event::DoubleClick(_) | Event::DragStart(_) | Event::Drag(_) | Event::DragEnd(_) => {
                Vec::new()
            }
        }
    }

    fn preview(&self) -> Preview {
        let at = self.pointer.filter(|_| !self.text.is_empty());
        Preview {
            texts: at.map(|p| (p.at, self.text.clone())).into_iter().collect(),
            snapped: self.pointer,
            ..Preview::default()
        }
    }

    fn cancel(&mut self) {
        *self = LabelTool::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{Grid, Hit, HitTest, Modifiers, SnapKind, SnapSource};
    use erc_model::Pt;
    use erc_model::geometry::Rect;
    use std::collections::BTreeSet;

    /// The end of a wire, off the grid of 100
    const END: SnapPoint = SnapPoint {
        at: Pt::new(103, 204),
        kind: SnapKind::WireEnd,
    };

    /// A sheet with one wire end on it
    struct OneEnd;

    impl SnapSource for OneEnd {
        fn near(&self, _at: Pt, _reach: i64) -> Vec<SnapPoint> {
            vec![END]
        }
    }

    impl HitTest for OneEnd {
        fn hit(&self, _at: Pt, _reach: i64) -> Option<Hit> {
            None
        }

        fn inside(&self, _frame: Rect) -> Vec<Hit> {
            Vec::new()
        }
    }

    fn pointer() -> Pointer {
        Pointer {
            at: Pt::new(100, 200),
            reach: 10,
            modifiers: Modifiers::default(),
        }
    }

    fn does(tool: &mut LabelTool, event: Event) -> Vec<Effect> {
        let on = Surroundings {
            hits: &OneEnd,
            snaps: &OneEnd,
            grid: Grid(100),
            selection: &BTreeSet::new(),
        };
        tool.event(event, &on)
    }

    fn types(tool: &mut LabelTool, text: &str) {
        for c in text.chars() {
            assert_eq!(does(tool, Event::Typed(c)), []);
        }
    }

    fn press(tool: &mut LabelTool, key: Key) -> Vec<Effect> {
        does(tool, Event::Key(key, Modifiers::default()))
    }

    /// The one label that a click adds: its UUID and its text
    fn placed(tool: &mut LabelTool) -> (ItemId, String) {
        let effects = does(tool, Event::Click(pointer()));
        let [
            Effect::Apply {
                operation: Operation::Add(items),
                ..
            },
        ] = &effects[..]
        else {
            panic!("not one addition: {effects:?}");
        };
        let [
            Addition::Label {
                id,
                kind: LabelKind::Local,
                text,
                at,
                ..
            },
        ] = &items[..]
        else {
            panic!("not one local label: {items:?}");
        };
        assert_eq!(*at, END.at, "it snaps");
        (id.clone(), text.clone())
    }

    #[test]
    fn typed_text_and_a_click_place_one_label_as_typed() {
        let mut tool = LabelTool::default();
        assert!(tool.takes_text());
        types(&mut tool, "Usb_D+ r");
        does(&mut tool, Event::Move(pointer()));
        let preview = tool.preview();
        assert_eq!(preview.texts, [(END.at, "Usb_D+ r".to_owned())]);
        assert_eq!(preview.snapped, Some(END));
        let (first, text) = placed(&mut tool);
        assert_eq!(text, "Usb_D+ r");
        assert_eq!(tool.preview().texts, [], "the next label starts anew");
        types(&mut tool, "SDA");
        let (second, text) = placed(&mut tool);
        assert_eq!(text, "SDA");
        assert_ne!(first, second);
    }

    #[test]
    fn backspace_takes_the_last_character() {
        let mut tool = LabelTool::default();
        types(&mut tool, "SDAµ");
        press(&mut tool, Key::Backspace);
        assert_eq!(placed(&mut tool).1, "SDA");
        assert_eq!(press(&mut tool, Key::Backspace), [], "nothing to take");
    }

    #[test]
    fn an_empty_text_adds_nothing_and_says_why() {
        let mut tool = LabelTool::default();
        let why = Effect::Refuse("Type the text of the label first".into());
        let click = Event::Click(pointer());
        assert_eq!(does(&mut tool, click), std::slice::from_ref(&why));
        types(&mut tool, " ");
        assert_eq!(does(&mut tool, click), [why]);
    }

    #[test]
    fn escape_drops_the_text_and_then_ends_the_tool() {
        let mut tool = LabelTool::default();
        types(&mut tool, "SDA");
        assert_eq!(press(&mut tool, Key::Escape), []);
        assert_eq!(tool.preview().texts, []);
        assert_eq!(press(&mut tool, Key::Escape), [Effect::Finish]);
    }
}
