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
            }
        }
        Ok(())
    }
}
