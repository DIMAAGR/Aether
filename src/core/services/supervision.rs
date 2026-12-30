//! A child belongs to one supervisor from spawn until collection. The
//! runner and Binder evaluator interpret exit status differently, but
//! neither can leave a live child behind on a failed handoff.
use std::{io, process::Child};

pub(in crate::core) struct Running(pub(in crate::core) Child);

impl Running {
    /// Forced cleanup is not an acknowledgment of an orderly stop. Callers
    /// that expect a particular signal must check it through their backend.
    pub(in crate::core) fn cancel_and_wait(&mut self) -> io::Result<()> {
        if self.try_wait()?.is_none() {
            // On refusal return immediately. The runner must release its
            // pipe readers before the last attempt in Drop, or a child
            // blocked on a full pipe may never reach its own exit.
            self.0.kill()?;
            self.0.wait()?;
        }
        Ok(())
    }

    /// Only Ok(None) establishes liveness. Preserve a cached exit and
    /// propagate ownership errors such as ECHILD without sending a signal.
    pub(in crate::core) fn try_wait(&mut self) -> io::Result<Option<std::process::ExitStatus>> {
        loop {
            match self.0.try_wait() {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                status => return status,
            }
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Ok(None) = self.try_wait() {
            // No later owner can reap this child. Even if the signal fails
            // again, wait for natural exit. This final wait has no deadline.
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}
