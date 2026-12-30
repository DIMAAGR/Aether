//! Acts when the service stops answering, as `watchdog.cpp` does.
use crate::android::binder::refusal::note;
use std::{
    io,
    sync::{Arc, Condvar, Mutex},
    thread,
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Default)]
enum Work {
    #[default]
    Idle,
    Busy(Instant),
    Closed,
}

#[derive(Default)]
struct State {
    work: Mutex<Work>,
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
        let watched = Arc::clone(&state);
        thread::Builder::new()
            .name("lmkd_watchdog".into())
            .spawn(move || {
                while watched.expired(timeout) {
                    note(format_args!("lmkd: watchdog timed out"));
                    bite();
                }
            })?;
        Ok(Self(state))
    }

    pub(super) fn watch(&self) -> Busy<'_> {
        self.0.set(Work::Busy(Instant::now()));
        Busy(&self.0)
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        // Wake an idle worker immediately so its callback releases the session
        // registry. Do not wait here for an already running recovery action.
        self.0.set(Work::Closed);
    }
}

impl State {
    fn set(&self, work: Work) {
        *self.work.lock().unwrap_or_else(|e| e.into_inner()) = work;
        self.changed.notify_one();
    }

    /// Only busy work needs a timer. Testing the predicate under the same
    /// lock as shutdown also covers a close before the first wait.
    fn expired(&self, timeout: Duration) -> bool {
        let mut work = self.work.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            match *work {
                Work::Closed => return false,
                Work::Idle => {
                    work = self.changed.wait(work).unwrap_or_else(|e| e.into_inner());
                }
                Work::Busy(since) => {
                    let left = timeout.saturating_sub(since.elapsed());
                    if left.is_zero() {
                        *work = Work::Busy(Instant::now());
                        return true;
                    }
                    work = self
                        .changed
                        .wait_timeout(work, left)
                        .unwrap_or_else(|e| e.into_inner())
                        .0;
                }
            }
        }
    }
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.set(Work::Idle);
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
