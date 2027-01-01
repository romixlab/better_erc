//! What the canvas drew: for the debug window, the frame times, and the tests of what is not drawn again.

use crate::Sight;
use egui::{Context, Id};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// How often a layer was drawn into its texture
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    pub count: u64,
    /// The CPU's part of the last time: encoding, and handing the commands to the GPU
    pub last: Duration,
}

/// Shared by the compositor, which writes it, and the context, where it is read
#[derive(Clone, Debug, Default)]
pub(crate) struct Meter(Arc<Mutex<BTreeMap<&'static str, Drawn>>>);

fn place() -> Id {
    Id::unique("paint_canvas meter")
}

impl Meter {
    pub(crate) fn store(&self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(place(), self.clone()));
    }

    pub(crate) fn add(&self, layer: &'static str, took: Duration) {
        let mut layers = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let drawn = layers.entry(layer).or_default();
        drawn.count += 1;
        drawn.last = took;
    }
}

fn sight_place() -> Id {
    Id::unique("paint_canvas sight")
}

pub(crate) fn keep_sight(ctx: &Context, sight: Sight) {
    ctx.data_mut(|d| d.insert_temp(sight_place(), sight));
}

/// The canvas that was drawn last, as it was in that frame: for a test that points at a place of the drawing
pub fn last_sight(ctx: &Context) -> Option<Sight> {
    ctx.data(|d| d.get_temp(sight_place()))
}

/// How often each layer was drawn since the start, by its name; empty before [`crate::install`]
pub fn drawn(ctx: &Context) -> BTreeMap<&'static str, Drawn> {
    let meter = ctx.data(|d| d.get_temp::<Meter>(place()));
    meter.map_or_else(BTreeMap::new, |m| {
        m.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    })
}
