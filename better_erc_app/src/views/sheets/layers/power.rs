//! Parts without power in the shown power state (VIEW-14).

use super::{Overlay, Showing};
use crate::views::sheets::scene::SheetScene;

use paint_list::Item;

pub(super) struct Power;

impl Overlay for Power {
    const NAME: &'static str = "power";
    /// The chosen power state; `None` is everything on
    type Key = Option<String>;

    fn key(on: &Showing<'_>) -> Self::Key {
        let project = on.scope.project()?;
        on.session.workspace().power_state(project)
    }

    /// No part is greyed so far.
    fn build(_key: &Self::Key, _scene: &SheetScene) -> Vec<Item> {
        Vec::new()
    }
}
