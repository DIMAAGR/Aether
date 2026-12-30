//! A child and the threads whose readers reach EOF when that child exits.
//! The caller closes its copies of the writing endpoints before observing.
use crate::core::services::supervision::Running;
use std::{io, thread::JoinHandle};

pub(in crate::core) struct ObservedChild<const N: usize> {
    child: Option<Running>,
    monitors: [Option<JoinHandle<io::Result<()>>>; N],
}

impl<const N: usize> ObservedChild<N> {
    pub(in crate::core) fn new(child: std::process::Child) -> Self {
        Self {
            child: Some(Running(child)),
            monitors: [const { None }; N],
        }
    }

    /// Register each handle before attempting the next spawn. Partial startup
    /// leaves the already running observers under the same cleanup guard.
    pub(in crate::core) fn observe(
        &mut self,
        task: impl FnOnce() -> io::Result<()> + Send + 'static,
    ) -> io::Result<()> {
        let slot = self
            .monitors
            .iter_mut()
            .find(|slot| slot.is_none())
            .ok_or(io::ErrorKind::InvalidInput)?;
        *slot = Some(std::thread::Builder::new().spawn(task)?);
        Ok(())
    }

    /// Preserve exit and observer evidence separately. Only the session
    /// owner can decide whether to publish a terminal event or a receipt.
    pub(in crate::core) fn collect(
        mut self,
    ) -> io::Result<(std::process::ExitStatus, io::Result<()>)> {
        let mut child = self.child.take().expect("owned until collection");
        // On wait failure the local guard drops before self joins readers.
        let status = child.0.wait()?;
        Ok((status, self.join_all()))
    }

    fn join_all(&mut self) -> io::Result<()> {
        let mut first = Ok(());
        for monitor in self.monitors.iter_mut().filter_map(Option::take) {
            let outcome = monitor
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("session monitor failed")));
            first = first.and(outcome);
        }
        first
    }
}

impl<const N: usize> Drop for ObservedChild<N> {
    fn drop(&mut self) {
        // Running verifies ownership before cancellation. Waiting on a
        // reader first could deadlock if its child still holds the writer.
        drop(self.child.take());
        let _ = self.join_all();
    }
}
