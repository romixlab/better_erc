//! What the Trace page's panel and its views tell each other: the start that was asked for, and the net that is traced.

use super::{Session, lock};
use better_erc::workspace::ItemRef;
use std::sync::Arc;

/// The start asked for last, and the net the views show
#[derive(Debug, Default)]
pub(super) struct State {
    /// How many starts were asked for, so that the same one can be asked for again
    asked: u64,
    start: Option<ItemRef>,
    /// Where the trace starts that the views show
    shown: Option<ItemRef>,
    /// The net of the trace with all its members; empty without one
    net: Arc<Vec<ItemRef>>,
}

impl Session {
    pub(super) fn ask_trace(&self, start: ItemRef) {
        let mut state = lock(&self.0.trace);
        state.asked += 1;
        state.shown = Some(start.clone());
        state.start = Some(start);
    }

    /// Where the trace starts that the views show, or go to in the next frame
    pub(super) fn trace_start(&self) -> Option<ItemRef> {
        lock(&self.0.trace).shown.clone()
    }

    /// A view shows the trace from this start
    pub(crate) fn set_trace_start(&self, start: Option<&ItemRef>) {
        let mut state = lock(&self.0.trace);
        if state.shown.as_ref() != start {
            state.shown = start.cloned();
        }
    }

    /// The start asked for since `seen`, the view's own mark. A new view starts at none that was asked for before it.
    pub(crate) fn trace_asked(&self, seen: &mut Option<u64>) -> Option<ItemRef> {
        let state = lock(&self.0.trace);
        let before = seen.replace(state.asked)?;
        state.start.clone().filter(|_| before != state.asked)
    }

    /// The net that is traced, with all its members; empty without a trace
    pub(crate) fn traced_net(&self) -> Arc<Vec<ItemRef>> {
        lock(&self.0.trace).net.clone()
    }

    /// A view shows the trace of another net now
    pub(crate) fn set_traced_net(&self, net: Vec<ItemRef>) {
        lock(&self.0.trace).net = Arc::new(net);
    }
}
