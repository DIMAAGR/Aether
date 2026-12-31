//! Launch acknowledgement and scoped monitor completion guarantees.
//! Callers own scheduling, timeouts, participant ordering and teardown.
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

/// Consume one launch acknowledgement or result. Dropping the receiver on
/// timeout also closes the return path for a late producer. Each protocol
/// chooses its own disconnect error and retains responsibility for teardown.
pub(crate) fn receive_once<T>(
    receiver: std::sync::mpsc::Receiver<T>,
    timeout: std::time::Duration,
    disconnected: std::io::ErrorKind,
) -> std::io::Result<T> {
    use std::sync::mpsc::RecvTimeoutError;
    receiver.recv_timeout(timeout).map_err(|error| match error {
        RecvTimeoutError::Timeout => std::io::ErrorKind::TimedOut.into(),
        RecvTimeoutError::Disconnected => disconnected.into(),
    })
}

#[cfg(test)]
mod reconstrucao {
    use super::*;

    #[test]
    fn one_result_preserves_deadlines_and_disconnect_policy() {
        use std::{io::ErrorKind, sync::mpsc, time::Duration};

        for closed in [ErrorKind::NotConnected, ErrorKind::BrokenPipe] {
            let (sender, receiver) = mpsc::channel();
            sender.send(42).unwrap();
            drop(sender);
            assert_eq!(receive_once(receiver, Duration::ZERO, closed).unwrap(), 42);

            let (sender, receiver) = mpsc::channel::<()>();
            drop(sender);
            let error = receive_once(receiver, Duration::from_secs(1), closed).unwrap_err();
            assert_eq!(error.kind(), closed);

            let (sender, receiver) = mpsc::sync_channel(0);
            let error = receive_once(receiver, Duration::ZERO, closed).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::TimedOut);
            assert!(sender.send(()).is_err());
        }
    }
}
