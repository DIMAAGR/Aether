//! Named partial suspend blockers, owned by one authenticated endpoint.
use crate::platforms::idle_sleep::IdleSleepAssertion;
use std::{collections::BTreeSet, io};

pub(crate) const MAX_NAME: usize = 255;

#[derive(Default)]
pub(super) struct SuspendBlockers {
    names: BTreeSet<Vec<u8>>,
    assertion: Option<IdleSleepAssertion>,
}

impl SuspendBlockers {
    pub(super) fn change(&mut self, acquire: bool, name: &[u8]) -> io::Result<()> {
        // The authority reserves the empty key for its separate autosuspend
        // lockout. Ordinary JNI names can never select it.
        if name.len() > MAX_NAME || name.contains(&0) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if acquire {
            if self.names.contains(name) {
                return Ok(());
            }
            if self.names.len() >= 64 {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            if self.assertion.is_none() {
                self.assertion = Some(IdleSleepAssertion::acquire()?);
            }
            self.names.insert(name.to_vec());
        } else {
            // With other keys, removal itself proves membership. Keep the
            // sole key until IOKit confirms release so a failed call can retry.
            let last = self.names.len() == 1;
            let found = if last {
                self.names.first().map(Vec::as_slice) == Some(name)
            } else {
                self.names.remove(name)
            };
            // Enabling autosuspend again is idempotent.
            if !found && !name.is_empty() {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            if last && found {
                self.assertion
                    .as_mut()
                    .expect("active suspend blocker")
                    .release()?;
                self.assertion = None;
                self.names.pop_first();
                self.trim();
            }
        }
        Ok(())
    }

    /// A still-connected endpoint has no idle storage budget. pop_first
    /// releases the key, but an empty tree can retain its root allocation.
    /// Decide from the owner after a confirmed native release. A failed
    /// release keeps both the assertion and the key for the next attempt.
    fn trim(&mut self) -> bool {
        if self.assertion.is_some() || !self.names.is_empty() {
            return false;
        }
        self.names = Default::default();
        true
    }
}

/// A broker endpoint reports only its own holdings, never names or host IDs.
/// Closed distinguishes teardown from an empty endpoint able to acquire again.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Observation {
    pub generation: u64,
    pub consumers: usize,
    pub resources: usize,
    pub closed: bool,
}

/// Construct only for an observed endpoint. The callback must contain its own
/// diagnostic errors, including when the transport exits through an error.
pub(super) struct ObservedBlockers<F: FnMut(Observation)> {
    owner: SuspendBlockers,
    observe: F,
    generation: Option<u64>,
    consumers: usize,
}

impl<F: FnMut(Observation)> ObservedBlockers<F> {
    pub(super) fn new(observe: F) -> Self {
        let mut endpoint = Self {
            owner: SuspendBlockers::default(),
            observe,
            generation: Some(0),
            consumers: 0,
        };
        endpoint.publish(false);
        endpoint
    }

    pub(super) fn change(&mut self, acquire: bool, name: &[u8]) -> io::Result<()> {
        self.owner.change(acquire, name)?;
        let count = self.owner.names.len();
        if count != self.consumers {
            // Exhausting diagnostics must neither wrap an epoch nor reject a
            // successful host operation. Stop reporting on overflow.
            if self.consumers == 0 {
                self.generation = self.generation.and_then(|g| g.checked_add(1));
            }
            self.consumers = count;
            self.publish(false);
        }
        Ok(())
    }

    fn publish(&mut self, closed: bool) {
        if let Some(generation) = self.generation {
            (self.observe)(Observation {
                generation,
                consumers: self.consumers,
                resources: usize::from(self.owner.assertion.is_some()),
                closed,
            });
        }
    }
}

impl<F: FnMut(Observation)> Drop for ObservedBlockers<F> {
    fn drop(&mut self) {
        // The native destructor may abort on release failure. Only a returned
        // destructor can establish that this endpoint no longer holds anything.
        drop(std::mem::take(&mut self.owner));
        if !std::thread::panicking() {
            self.consumers = 0;
            self.publish(true);
        }
    }
}
