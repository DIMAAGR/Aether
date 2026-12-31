//! Ownership transfers shared by participants in one launch generation.

use std::sync::{Mutex, OnceLock};

/// A generation can bind one resource and hand it to one participant.
/// Taking it, even for a failed operation, never reopens registration.
/// A new launch gets a fresh slot. Consumers do their I/O after `take`.
pub(crate) struct LaunchSlot<T>(OnceLock<Mutex<Option<T>>>);

impl<T> Default for LaunchSlot<T> {
    fn default() -> Self {
        Self(OnceLock::new())
    }
}

impl<T> LaunchSlot<T> {
    pub(crate) fn bind(&self, value: T) -> Result<(), ()> {
        self.0.set(Mutex::new(Some(value))).map_err(|_| ())
    }

    /// Unbound, consumed and poisoned slots all deny the transfer.
    pub(crate) fn take(&self) -> Option<T> {
        self.0.get()?.lock().ok()?.take()
    }
}

#[cfg(test)]
mod reconstrucao {
    use super::*;
    use std::sync::Barrier;
    use std::thread;

    #[test]
    fn one_binding_and_one_consumer_per_generation() {
        for _ in 0..2 {
            let slot = LaunchSlot::default();
            assert_eq!(slot.take(), None);
            let start = Barrier::new(4);
            let bound = Barrier::new(4);
            let (mut sent, mut received) = (Vec::new(), Vec::new());
            thread::scope(|scope| {
                let workers: Vec<_> = (0..4)
                    .map(|id| {
                        let (slot, start, bound) = (&slot, &start, &bound);
                        scope.spawn(move || {
                            start.wait();
                            let won = slot.bind(id).is_ok();
                            bound.wait();
                            (won.then_some(id), slot.take())
                        })
                    })
                    .collect();
                for worker in workers {
                    let (winner, value) = worker.join().unwrap();
                    sent.extend(winner);
                    received.extend(value);
                }
            });
            assert_eq!(sent.len(), 1);
            assert_eq!(received, sent);
            assert!(slot.bind(5).is_err());
            assert_eq!(slot.take(), None);
        }
    }
}
