//! A child belongs to one supervisor from spawn until collection. The
//! runner and Binder evaluator interpret exit status differently, but
//! neither can leave a live child behind on a failed handoff.
use std::{io, process::Child};

pub(in crate::core) struct Running(pub(in crate::core) Child);

impl Running {
    /// Forced cleanup is not an acknowledgment of an orderly stop. Callers
    /// that expect a particular signal must check it through their backend.
    pub(in crate::core) fn cancel_and_wait(&mut self) -> io::Result<()> {
        // A failed signal does not establish that the child has been
        // collected. Always wait for our own child, even in that race.
        let signal = self.0.kill();
        let collected = self.0.wait().map(|_| ());
        signal.and(collected)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // Child caches a collected status. Never signal a collected PID.
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.cancel_and_wait();
        }
    }
}
