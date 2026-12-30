//! Idle-sleep protection for the EventHub's own mediated notifications.

use super::{Pending, descriptors::PollDescriptor};
use crate::{platforms::fd_events, subsystems::android::binder::Domain};
use std::{
    io,
    os::fd::AsFd,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicU64, Ordering},
    },
};

pub(super) const NAME_PREFIX: &[u8] = b"aether:epoll-wakeup:";
static NEXT_NAME: AtomicU64 = AtomicU64::new(1);

// The producer does not own the lease. Removing an interest or closing epoll
// releases it even when a producer is still reachable.
pub(super) struct Queue {
    state: Mutex<QueueState>,
}

struct QueueState {
    attached: Weak<Registration>,
    nonblocking: bool,
    blocking_writes: usize,
}

impl Queue {
    pub(super) fn new(nonblocking: bool) -> Self {
        Self {
            state: Mutex::new(QueueState {
                attached: Weak::new(),
                nonblocking,
                blocking_writes: 0,
            }),
        }
    }

    pub(super) fn attach(
        &self,
        reader: PollDescriptor,
        domain: Arc<Domain>,
    ) -> io::Result<Arc<Registration>> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if state.attached.strong_count() != 0 {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        if !state.nonblocking || state.blocking_writes != 0 {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let number = NEXT_NAME.fetch_add(1, Ordering::Relaxed);
        use std::io::Write as _;
        let mut name = Vec::with_capacity(NAME_PREFIX.len() + 20);
        name.extend_from_slice(NAME_PREFIX);
        write!(name, "{number}")?;
        let active = fd_events::pipe_has_data(reader.as_fd())?;
        if active {
            domain.suspend_blocker(true, &name)?;
        }
        let registration = Arc::new(Registration {
            domain,
            name,
            reader,
            active: Mutex::new(active),
        });
        state.attached = Arc::downgrade(&registration);
        Ok(registration)
    }

    pub(super) fn publish<T>(&self, publish: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !state.nonblocking {
            state.blocking_writes += 1;
            drop(state);
            let result = publish();
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            state.blocking_writes -= 1;
            return result;
        }
        let Some(registration) = state.attached.upgrade() else {
            return publish();
        };
        let mut active = registration
            .active
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let new = !*active;
        if new {
            registration
                .domain
                .suspend_blocker(true, &registration.name)?;
            *active = true;
        }
        let result = publish();
        if result.is_err() && new {
            registration.release(&mut active);
        }
        result
    }

    pub(super) fn set_nonblocking(
        &self,
        nonblocking: bool,
        set_native: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<()> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !nonblocking && state.attached.strong_count() != 0 {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        set_native()?;
        state.nonblocking = nonblocking;
        Ok(())
    }

    pub(super) fn attached(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .attached
            .strong_count()
            != 0
    }
}

pub(super) struct Registration {
    domain: Arc<Domain>,
    name: Vec<u8>,
    reader: PollDescriptor,
    active: Mutex<bool>,
}

impl Registration {
    pub(super) fn before_wait(&self) -> Result<(), Pending> {
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        if *active
            && !fd_events::pipe_has_data(self.reader.as_fd())
                .map_err(|_| Pending("prontidão pendente do EventHub indisponível"))?
        {
            self.release(&mut active);
        }
        Ok(())
    }

    fn release(&self, active: &mut bool) {
        if *active && let Err(error) = self.domain.suspend_blocker(false, &self.name) {
            // Losing the worker closes the endpoint and drops the supervisor's
            // assertion. Do not let a worker run with an unreleased assertion.
            eprintln!("falha ao liberar a asserção de evento: {error}");
            std::process::abort();
        }
        *active = false;
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        self.release(&mut active);
    }
}
