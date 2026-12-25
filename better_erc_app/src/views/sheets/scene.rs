//! A sheet ready to be shown: its drawing, the picture of it, and where its items are. It is made on a worker thread,
//! once for each sheet and theme.

use super::inks::Inks;
use super::picture;
use super::shapes::boxed;
use crate::session::Query;
use better_erc::workspace::query::SheetDrawing;
use better_erc::workspace::{ItemRef, Selection};
use paint_list::{Index, Layer};
use std::sync::Arc;

/// One sheet as drawn, in the colours of a theme; `None` when it is gone or has no drawing
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct SceneQuery {
    pub(super) sheet: ItemRef,
    pub(super) inks: Inks,
}

impl Query for SceneQuery {
    type Answer = Option<Arc<SheetScene>>;

    fn run(&self, on: &Selection) -> Option<Arc<SheetScene>> {
        let drawing = on.sheet(&self.sheet)?;
        Some(Arc::new(SheetScene::new(drawing, self.inks)))
    }
}

/// A sheet with everything a frame needs of it. It never changes: another drawing or theme is another scene.
#[derive(Debug)]
pub(super) struct SheetScene {
    pub(super) drawing: SheetDrawing,
    pub(super) inks: Inks,
    /// The sheet itself, the lowest layer
    pub(super) picture: Arc<Layer>,
    /// What of its drawing sheet is not as the template has it, for a notice
    pub(super) problem: Option<String>,
    /// The boxes of the drawing's items, by their place among them
    pub(super) index: Index,
}

impl SheetScene {
    pub(super) fn new(drawing: SheetDrawing, inks: Inks) -> SheetScene {
        let drawn = picture::of(&drawing, &inks).expect("the app has its fonts in the binary");
        SheetScene {
            index: Index::new(drawing.items().iter().map(|i| boxed(i.rect))),
            picture: Arc::new(drawn.layer),
            problem: drawn.problem,
            drawing,
            inks,
        }
    }

    /// The paper
    pub(super) fn bounds(&self) -> paint_list::kurbo::Rect {
        let (width, height) = self.drawing.geometry().paper_size;
        paint_list::kurbo::Rect::new(0.0, 0.0, width as f64, height as f64)
    }
}
