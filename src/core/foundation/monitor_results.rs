//! Completion policy for scoped supervision. No handle, scheduler or I/O.
use std::io;

/// Callers submit results in protocol order. A panic invalidates even an
/// earlier I/O verdict. Only a static role name may cross that boundary.
#[must_use]
pub(crate) struct MonitorResults {
    failure: Option<io::Error>,
    panicked: Option<&'static str>,
}

impl MonitorResults {
    pub(crate) fn new(operation: io::Result<()>) -> Self {
        Self {
            failure: operation.err(),
            panicked: None,
        }
    }

    pub(crate) fn record(
        &mut self,
        role: &'static str,
        result: std::thread::Result<io::Result<()>>,
    ) {
        match result {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                self.failure.get_or_insert(error);
            }
            Err(_) => {
                self.panicked.get_or_insert(role);
            }
        }
    }

    pub(crate) fn finish(self) -> io::Result<()> {
        match self.panicked {
            Some(role) => Err(io::Error::other(role)),
            None => self.failure.map_or(Ok(()), Err),
        }
    }
}
