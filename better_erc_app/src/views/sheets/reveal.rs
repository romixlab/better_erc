//! Brings what another page selected into view.

use super::scene::SheetScene;
use super::shapes::boxed;
use crate::session::Focus;
use better_erc::workspace::ItemRef;
use egui::Vec2;
use paint_canvas::Canvas;
use paint_list::kurbo::Rect;
use std::collections::BTreeSet;

/// Remembers which selection the canvas has already gone to
#[derive(Debug, Default)]
pub(super) struct Reveal {
    /// [`Focus::selected`] of the last frame
    selected: u64,
    /// The sheets that went to it already, or that it was made on: each goes once, when it first shows
    done: BTreeSet<ItemRef>,
    /// The sheet of the last frame, where a selection of the canvas's own was made
    shown: Option<ItemRef>,
    is_own: bool,
}

impl Reveal {
    /// Moves the canvas to the selected items of the sheet when the selection was made elsewhere, on another page or
    /// another sheet. `size` is the canvas's on the screen. It stays where it is when all of them are in view.
    pub(super) fn follow(
        &mut self,
        canvas: &mut Canvas,
        size: Vec2,
        (scene, focus): (&SheetScene, &Focus),
    ) {
        let is_own = std::mem::take(&mut self.is_own);
        if self.selected != focus.selected {
            self.selected = focus.selected;
            self.done.clear();
            if is_own {
                self.done.extend(self.shown.take());
            }
        }
        let sheet = &scene.drawing.sheet.item;
        if self.shown.as_ref() != Some(sheet) {
            self.shown = Some(sheet.clone());
        }
        if self.done.contains(sheet) {
            return;
        }
        self.done.insert(sheet.clone());
        if let Some(target) = selected(scene, focus)
            && !canvas.shows(target, scene.bounds(), size)
        {
            canvas.reveal(target, scene.bounds(), size);
        }
    }

    /// The canvas looks at `sheet` as it did at this place of the history: the selection moves it nowhere
    pub(super) fn is_return(&mut self, sheet: &ItemRef, focus: &Focus) {
        self.selected = focus.selected;
        self.done = [sheet.clone()].into();
        self.shown = Some(sheet.clone());
        self.is_own = false;
    }

    /// The selection was made on this sheet: there is no need to go to it
    pub(super) fn is_own(&mut self) {
        self.is_own = true;
    }
}

/// The box around all the selected items of a sheet; `None` when it has none
fn selected(scene: &SheetScene, focus: &Focus) -> Option<Rect> {
    let items = scene.drawing.items().iter();
    let selected = items.filter(|i| i.is_one_of(&focus.selection));
    selected.map(|i| boxed(i.rect)).reduce(|a, b| a.union(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::sheets::support::{REPEATED, scene};
    use better_erc::analysis::scene::ItemKind;
    use std::sync::Arc;

    const SIZE: Vec2 = Vec2::new(800.0, 600.0);

    /// A canvas that looks at a place beside the paper
    fn astray() -> Canvas {
        let mut canvas = Canvas::new(264_583.0, 0.02..=40.0);
        let beside = Rect::new(-9e9, -9e9, -8.99e9, -8.99e9);
        canvas.reveal(beside, Rect::new(0.0, 0.0, 1e9, 1e9), SIZE);
        canvas
    }

    /// A net selected on one sheet is gone to on the next one that has it, and once only
    #[test]
    fn a_selection_moves_every_sheet_but_its_own() {
        let sheets = ["Clamp A", "Clamp B"].map(|s| scene(REPEATED, s, egui::Theme::Dark));
        let [here, there] = &sheets;
        let items = here.drawing.items();
        let is_ground = |i: &&better_erc::workspace::query::SheetItem| {
            i.kind == ItemKind::Power && i.name == "GND"
        };
        let ground = items.iter().find(is_ground).expect("the sheet has a GND");
        let selection = Arc::new(ground.items.iter().cloned().collect());
        // The net selected for the first time, the second and so on
        let nth = |selected| Focus {
            selection: Arc::clone(&selection),
            selected,
            ..Focus::default()
        };
        let focus = nth(1);
        let mut reveal = Reveal::default();
        // Whether the sheet has the net in view after a frame on a canvas that did not
        let goes = |reveal: &mut Reveal, on: &SheetScene, focus: &Focus| {
            let mut canvas = astray();
            reveal.follow(&mut canvas, SIZE, (on, focus));
            let target = selected(on, focus);
            target.is_some_and(|t| canvas.shows(t, on.bounds(), SIZE))
        };
        assert!(!goes(&mut reveal, here, &Focus::default()));
        reveal.is_own();
        assert!(!goes(&mut reveal, here, &focus), "its own sheet moved");
        assert!(goes(&mut reveal, there, &focus));
        assert!(!goes(&mut reveal, there, &focus), "it went twice");
        assert!(!goes(&mut reveal, here, &focus), "its own sheet moved");

        // The same net selected again on another page moves this sheet too
        assert!(goes(&mut reveal, here, &nth(2)));
        assert!(!goes(&mut reveal, here, &nth(2)), "it went twice");

        // A step of the history has a look of its own
        reveal.is_return(&here.drawing.sheet.item, &nth(3));
        assert!(!goes(&mut reveal, here, &nth(3)), "it left its look");
        assert!(goes(&mut reveal, there, &nth(3)));
    }
}
