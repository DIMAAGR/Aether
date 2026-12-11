//! Acts when the service stops answering, as `watchdog.cpp` does.
use std::{
    io,
    sync::{Arc, Condvar, Mutex},
    thread,
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Default)]
struct State {
    busy_since: Mutex<Option<Instant>>,
    changed: Condvar,
}

pub(super) struct Watchdog(Arc<State>);

/// The service is working while this lives.
pub(super) struct Busy<'a>(&'a State);

impl Watchdog {
    pub(super) fn start(bite: impl Fn() + Send + 'static) -> io::Result<Self> {
        Self::with_timeout(TIMEOUT, bite)
    }

    fn with_timeout(timeout: Duration, bite: impl Fn() + Send + 'static) -> io::Result<Self> {
        let state = Arc::new(State::default());
        let watched = Arc::downgrade(&state);
        thread::Builder::new()
            .name("lmkd_watchdog".into())
            .spawn(move || {
                while let Some(state) = watched.upgrade() {
                    if state.expired(timeout) {
                        eprintln!("lmkd: watchdog timed out");
                        bite();
                    }
                }
            })?;
        Ok(Self(state))
    }

    pub(super) fn watch(&self) -> Busy<'_> {
        self.0.set(Some(Instant::now()));
        Busy(&self.0)
    }
}

impl State {
    fn set(&self, busy: Option<Instant>) {
        *self.busy_since.lock().unwrap_or_else(|e| e.into_inner()) = busy;
        self.changed.notify_one();
    }

    /// Wait for a change, or for the current work to take too long. Work that
    /// goes on counts again from here.
    fn expired(&self, timeout: Duration) -> bool {
        let mut busy = self.busy_since.lock().unwrap_or_else(|e| e.into_inner());
        let wait = match *busy {
            // Also the time to notice that the service is gone.
            None => timeout,
            Some(since) => timeout.saturating_sub(since.elapsed()),
        };
        busy = self
            .changed
            .wait_timeout(busy, wait)
            .unwrap_or_else(|e| e.into_inner())
            .0;
        match *busy {
            Some(since) if since.elapsed() >= timeout => {
                *busy = Some(Instant::now());
                true
            }
            _ => false,
        }
    }
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.set(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn only_long_work_is_bitten() {
        let (bites, bitten) = mpsc::channel();
        let timeout = Duration::from_millis(100);
        let watchdog = Watchdog::with_timeout(timeout, move || {
            let _ = bites.send(());
        })
        .unwrap();
        for _ in 0..10 {
            let _busy = watchdog.watch();
            thread::sleep(Duration::from_millis(20));
        }
        thread::sleep(timeout * 2);
        assert!(bitten.try_recv().is_err());
        let busy = watchdog.watch();
        // Once for each timeout.
        for _ in 0..2 {
            bitten.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        drop(busy);
        thread::sleep(timeout);
        while bitten.try_recv().is_ok() {}
        thread::sleep(timeout * 2);
        assert!(bitten.try_recv().is_err());
    }
}
