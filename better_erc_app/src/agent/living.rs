//! How many programs are not gone yet: the app waits for them when it closes, as their threads kill what does not end.

use super::lock;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

/// The count of the leases that are out
#[derive(Default)]
pub(super) struct Living {
    count: Mutex<usize>,
    fewer: Condvar,
}

/// Held for a program, from before its start until it and its children are gone
pub(super) struct Lease(Arc<Living>);

impl Living {
    pub(super) fn lease(self: &Arc<Self>) -> Lease {
        *lock(&self.count) += 1;
        Lease(self.clone())
    }

    /// Waits until no lease is out, at most `patience`; whether none is
    pub(super) fn wait(&self, patience: Duration) -> bool {
        let waited = self
            .fewer
            .wait_timeout_while(lock(&self.count), patience, |count| *count > 0);
        *waited.unwrap_or_else(PoisonError::into_inner).0 == 0
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        *lock(&self.0.count) -= 1;
        self.0.fewer.notify_all();
    }
}
