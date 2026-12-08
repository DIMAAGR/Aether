//! Linux inotify for operations observed inside the worker's granted file namespace.
use super::{
    FILES, Pending, SPACE,
    errno::{EFAULT, EINVAL},
};
use crate::platforms::{fd_events as host, memory::copy};
use std::{
    collections::{BTreeMap, VecDeque},
    io,
    os::fd::{AsFd, BorrowedFd, OwnedFd},
    sync::Mutex,
};

pub(super) const CLOSE_NOWRITE: u32 = 0x10;
pub(super) const OPEN: u32 = 0x20;
const IGNORED: u32 = 0x8000;
const OVERFLOW: u32 = 0x4000;
const MASK_ADD: u32 = 0x2000_0000;
const EVENT_BYTES: usize = 16;
const MAX_EVENTS: usize = 16384;
const MAX_WATCHES: usize = 8192;
pub(super) const NONBLOCK: u32 = 0x800;
pub(super) const CLOEXEC: u32 = 0x80000;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Event {
    wd: i32,
    mask: u32,
}

struct State {
    next_wd: i32,
    watches: BTreeMap<(u64, u64), (i32, u32)>,
    events: VecDeque<Event>,
    overflow_queued: bool,
}

pub(super) struct Observer {
    ready: OwnedFd,
    signal: OwnedFd,
    state: Mutex<State>,
}

impl AsFd for Observer {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.ready.as_fd()
    }
}

impl Observer {
    fn new() -> Result<Self, host::PipeError> {
        let [ready, signal] = host::pipe(true)?;
        Ok(Self {
            ready,
            signal,
            state: Mutex::new(State {
                next_wd: 0,
                watches: BTreeMap::new(),
                events: VecDeque::new(),
                overflow_queued: false,
            }),
        })
    }

    fn add(&self, inode: (u64, u64), mask: u32) -> i64 {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let events = mask & (OPEN | CLOSE_NOWRITE);
        if let Some((wd, current)) = state.watches.get_mut(&inode) {
            *current = if mask & MASK_ADD == 0 {
                events
            } else {
                *current | events
            };
            return i64::from(*wd);
        }
        if state.watches.len() >= MAX_WATCHES {
            return -28;
        }
        let Some(wd) = state.next_wd.checked_add(1) else {
            return -28;
        }; // ENOSPC
        state.next_wd = wd;
        state.watches.insert(inode, (wd, events));
        i64::from(wd)
    }

    fn enqueue(&self, state: &mut State, event: Event) {
        let event = if state.events.len() >= MAX_EVENTS {
            if state.overflow_queued {
                return;
            }
            state.overflow_queued = true;
            Event {
                wd: -1,
                mask: OVERFLOW,
            }
        } else {
            event
        };
        if state.events.back() == Some(&event) {
            return;
        }
        if state.events.is_empty() {
            // Both pipe ends live as long as this instance. Under this lock
            // the pipe contains exactly one byte whenever the queue is nonempty.
            loop {
                match host::write_marker(self.signal.as_fd()) {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    result => {
                        result.expect("live inotify readiness pipe");
                        break;
                    }
                }
            }
        }
        state.events.push_back(event);
    }

    pub(super) fn notify(&self, inode: (u64, u64), mask: u32) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&(wd, selected)) = state.watches.get(&inode)
            && selected & mask != 0
        {
            self.enqueue(&mut state, Event { wd, mask });
        }
    }

    fn remove(&self, wd: i32) -> i64 {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let Some(inode) = state
            .watches
            .iter()
            .find_map(|(key, &(id, _))| (id == wd).then_some(*key))
        else {
            return -EINVAL;
        };
        state.watches.remove(&inode);
        self.enqueue(&mut state, Event { wd, mask: IGNORED });
        0
    }

    pub(super) fn available(&self) -> i32 {
        (self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .events
            .len()
            * EVENT_BYTES) as i32
    }

    pub(super) fn read(&self, address: usize, len: usize, nonblock: bool) -> Result<i64, Pending> {
        loop {
            let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if !state.events.is_empty() {
                let count = state.events.len().min(len / EVENT_BYTES);
                if count == 0 {
                    return Ok(-EINVAL);
                }
                let mut bytes = Vec::with_capacity(count * EVENT_BYTES);
                for event in state.events.iter().take(count) {
                    bytes.extend_from_slice(&event.wd.to_le_bytes());
                    bytes.extend_from_slice(&event.mask.to_le_bytes());
                    bytes.extend_from_slice(&[0; 8]); // no move cookie or name on a file watch
                }
                if !space.accessible(address, bytes.len(), true)?
                    // SAFETY: SPACE pins the entire writable guest output during the copy.
                    || !unsafe { copy::write(address, &bytes) }
                {
                    return Ok(-EFAULT);
                }
                if count == state.events.len() {
                    loop {
                        match host::read_marker(self.ready.as_fd()) {
                            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                            result => {
                                result.map_err(|_| Pending("inotify readiness pipe"))?;
                                break;
                            }
                        }
                    }
                }
                if state
                    .events
                    .drain(..count)
                    .any(|event| event.mask == OVERFLOW)
                {
                    state.overflow_queued = false;
                }
                return Ok(bytes.len() as i64);
            }
            drop(state);
            drop(space);
            if nonblock {
                return Ok(-11);
            }
            let interest = host::Interest {
                fd: self.as_fd(),
                read: true,
                write: false,
            };
            match host::poll(&[interest], None) {
                Ok(_) => (),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => return Ok(-4),
                Err(_) => return Err(Pending("inotify: poll indisponível")),
            }
        }
    }
}

pub(super) fn create(args: [u64; 6]) -> Result<i64, Pending> {
    let flags = args[0] as u32;
    if flags & !(CLOEXEC | NONBLOCK) != 0 {
        return Ok(-EINVAL);
    }
    let observer = match Observer::new() {
        Ok(observer) => observer,
        Err(host::PipeError::PerProcessLimit) => return Ok(-24),
        Err(host::PipeError::SystemLimit) => return Ok(-23),
        Err(host::PipeError::Unavailable) => return Err(Pending("inotify sem canal de prontidão")),
    };
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    Ok(files
        .publish_observer(observer, flags)
        .map_or(-24, i64::from))
}

pub(super) fn add(args: [u64; 6]) -> Result<i64, Pending> {
    let mask = args[2] as u32;
    if mask & 0xfff == 0 {
        return Ok(-EINVAL);
    }
    super::file_syscalls::with_path(args[1] as usize, -100, |path| {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        let observer = match files.observer(args[0] as i32) {
            Ok(v) => v,
            Err(e) => return Ok(e),
        };
        if mask & !(OPEN | CLOSE_NOWRITE | MASK_ADD) != 0 {
            return Err(Pending(
                "inotify_add_watch: máscara fora do contrato de arquivos concedidos",
            ));
        }
        let Some(resource) = files.by_path(path) else {
            return Ok(-2);
        };
        if !resource
            .file
            .metadata()
            .map_err(|_| Pending("inotify: metadados indisponíveis"))?
            .is_file()
        {
            return Err(Pending(
                "inotify_add_watch de diretório requer eventos com nome",
            ));
        }
        let Some(inode) = resource.observed_inode else {
            return Err(Pending(
                "inotify_add_watch requer arquivo privado com operações mediadas",
            ));
        };
        Ok(observer.add(inode, mask))
    })
}

pub(super) fn remove(args: [u64; 6]) -> Result<i64, Pending> {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    Ok(match files.observer(args[0] as i32) {
        Ok(observer) => observer.remove(args[1] as i32),
        Err(e) => e,
    })
}
