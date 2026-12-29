//! References of an app that a message keeps past the call that brought it.
use std::sync::{Arc, Mutex, PoisonError};

/// The references that nobody keeps any more, for their owner to release.
#[derive(Clone, Default)]
pub(crate) struct Released(Arc<Mutex<Vec<u32>>>);

impl Released {
    pub(crate) fn take(&self) -> Vec<u32> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Shared by every copy of one message. The last copy lets the references go.
pub(crate) struct Kept {
    handles: Vec<u32>,
    released: Released,
}

impl Kept {
    /// The owner already holds each of these once.
    pub(crate) fn new(handles: Vec<u32>, released: &Released) -> Arc<Self> {
        Arc::new(Self {
            handles,
            released: released.clone(),
        })
    }
}

impl PartialEq for Kept {
    fn eq(&self, other: &Self) -> bool {
        self.handles == other.handles
    }
}

impl Eq for Kept {}

impl Drop for Kept {
    fn drop(&mut self) {
        if self.handles.is_empty() {
            return;
        }
        let mut released = self.released.0.lock().unwrap_or_else(PoisonError::into_inner);
        // The authority drains between calls. Hand over the first batch
        // intact and append any later batches in the order they arrive.
        if released.is_empty() {
            *released = std::mem::take(&mut self.handles);
        } else {
            released.append(&mut self.handles);
        }
    }
}
