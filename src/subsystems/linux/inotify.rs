//! Linux inotify for operations observed inside the worker's granted file namespace.
mod outside;
use super::{
    FILES, Pending, SPACE,
    errno::{EFAULT, EINVAL},
};
use crate::platforms::{directory_changes::DirectoryChanges, fd_events as host, memory::copy};
use std::{
    collections::{BTreeMap, VecDeque},
    io,
    os::fd::{AsFd, BorrowedFd, OwnedFd},
    sync::Mutex,
};

pub(super) const ISDIR: u32 = 0x4000_0000;
pub(super) const MODIFY: u32 = 0x2;
pub(super) const ATTRIB: u32 = 0x4;
pub(super) const CLOSE_WRITE: u32 = 0x8;
pub(super) const MOVED_FROM: u32 = 0x40;
pub(super) const MOVED_TO: u32 = 0x80;
pub(super) const CREATE: u32 = 0x100;
pub(super) const DELETE: u32 = 0x200;
// Private directory roots stay pinned for the session. Neither unlink nor
// rename may remove a root. Child deletion and explicit watch removal must
// never produce DELETE_SELF. Revisit before admitting guest rmdir of roots.
const DELETE_SELF: u32 = 0x400;
pub(super) const MOVE_SELF: u32 = 0x800;
// Everything a watch may ask for. Reads of a volume are not reported: ACCESS
// is accepted and never arrives.
const ALL_EVENTS: u32 = 0xfff;
const ONLYDIR: u32 = 0x0100_0000;
const DONT_FOLLOW: u32 = 0x0200_0000;
const FILE_EVENTS: u32 = OPEN | CLOSE_NOWRITE;
const DIRECTORY_EVENTS: u32 =
    FILE_EVENTS | CREATE | MODIFY | CLOSE_WRITE | MOVED_FROM | MOVED_TO | DELETE | DELETE_SELF;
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

#[derive(PartialEq, Eq)]
struct Event {
    wd: i32,
    mask: u32,
    name: Vec<u8>,
    cookie: u32,
}

impl Event {
    fn name_len(&self) -> usize {
        if self.name.is_empty() {
            0
        } else {
            (self.name.len() + 1).next_multiple_of(EVENT_BYTES)
        }
    }

    fn len(&self) -> usize {
        EVENT_BYTES + self.name_len()
    }

    fn serialize(&self, bytes: &mut Vec<u8>) {
        bytes.extend_from_slice(&self.wd.to_le_bytes());
        bytes.extend_from_slice(&self.mask.to_le_bytes());
        bytes.extend_from_slice(&self.cookie.to_le_bytes());
        bytes.extend_from_slice(&(self.name_len() as u32).to_le_bytes());
        bytes.extend_from_slice(&self.name);
        bytes.resize(bytes.len() + self.name_len() - self.name.len(), 0);
    }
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
    changes: DirectoryChanges,
    // Taken before the state.
    outside: Mutex<outside::Outside>,
    pub(super) wake: super::eventhub_wake::Queue,
}

impl AsFd for Observer {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.ready.as_fd()
    }
}

impl Observer {
    #[cfg(test)]
    pub(super) fn watching_directory(inode: (u64, u64)) -> Self {
        let Ok(observer) = Self::new() else {
            panic!("observer pipe unavailable")
        };
        assert!(observer.add(inode, CLOSE_WRITE | MOVED_TO | DELETE | DELETE_SELF) > 0);
        observer
    }

    /// The queued events, as `watch/mask/name` and a `/+` for a rename.
    #[cfg(test)]
    pub(super) fn taken(&self) -> Vec<String> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !state.events.is_empty() {
            host::read_marker(self.ready.as_fd()).unwrap();
        }
        (state.events.drain(..))
            .map(|event| {
                let name = String::from_utf8(event.name).unwrap();
                let moved = if event.cookie == 0 { "" } else { "/+" };
                format!("{}/{:x}/{name}{moved}", event.wd, event.mask)
            })
            .collect()
    }

    pub(super) fn new() -> Result<Self, host::PipeError> {
        let [ready, signal] = host::pipe(true)?;
        let changes = DirectoryChanges::new().map_err(|_| host::PipeError::PerProcessLimit)?;
        Ok(Self {
            ready,
            signal,
            changes,
            outside: Mutex::default(),
            wake: super::eventhub_wake::Queue::new(true),
            state: Mutex::new(State {
                next_wd: 0,
                watches: BTreeMap::new(),
                events: VecDeque::new(),
                overflow_queued: false,
            }),
        })
    }

    pub(super) fn add(&self, inode: (u64, u64), mask: u32) -> i64 {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let events = mask & ALL_EVENTS;
        if self.wake.attached()
            && (!state.watches.contains_key(&inode) || events != CREATE | DELETE)
        {
            return -13;
        }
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

    pub(super) fn watches_device_root(&self, inode: (u64, u64)) -> bool {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.watches.len() == 1
            && state
                .watches
                .get(&inode)
                .is_some_and(|&(_, mask)| mask == CREATE | DELETE)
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
                name: Vec::new(),
                cookie: 0,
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
            if let Err(error) = self.wake.publish(|| {
                loop {
                    match host::write_marker(self.signal.as_fd()) {
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                        result => break result,
                    }
                }
            }) {
                // Namespace mutation may already have happened. A failed wake
                // assertion invalidates this worker's protected observer.
                eprintln!("falha ao publicar a prontidão do inotify: {error}");
                std::process::abort();
            }
        }
        state.events.push_back(event);
    }

    pub(super) fn notify(&self, inode: (u64, u64), mask: u32, name: &[u8], cookie: u32) {
        if mask & (CREATE | DELETE | MOVED_FROM | MOVED_TO) != 0 {
            self.outside().own_change(inode, name);
        }
        self.enqueue_for(inode, mask, name, cookie);
    }

    fn enqueue_for(&self, inode: (u64, u64), mask: u32, name: &[u8], cookie: u32) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&(wd, selected)) = state.watches.get(&inode)
            && selected & mask != 0
        {
            self.enqueue(
                &mut state,
                Event {
                    wd,
                    mask,
                    name: name.to_vec(),
                    cookie,
                },
            );
        }
    }

    pub(super) fn watching(&self) -> bool {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        !state.watches.is_empty()
    }

    fn outside(&self) -> std::sync::MutexGuard<'_, outside::Outside> {
        self.outside.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Also report what others change in this directory. Only a blocking read
    /// notices it, which is how FileObserver waits.
    pub(super) fn follow(&self, inode: (u64, u64), directory: std::fs::File) {
        if let Err(error) = self.outside().follow(&self.changes, inode, directory) {
            eprintln!("inotify: mudanças externas da pasta não observadas: {error}");
        }
    }

    /// The caller holds FILES, so no own change is under way.
    pub(super) fn collect_outside(&self) {
        for change in self.outside().collect(&self.changes) {
            // The cookies of this process count up from one.
            let cookie = (change.moved).map_or(0, |file| file as u32 | 0x8000_0000);
            self.enqueue_for(change.inode, change.mask, &change.name, cookie);
        }
    }

    /// The watched file is gone, and its watch with it.
    pub(super) fn forget(&self, inode: (u64, u64)) {
        self.outside().forget(inode);
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let Some((wd, selected)) = state.watches.remove(&inode) else {
            return;
        };
        for mask in [DELETE_SELF, IGNORED] {
            if mask == IGNORED || selected & mask != 0 {
                self.enqueue(
                    &mut state,
                    Event {
                        wd,
                        mask,
                        name: Vec::new(),
                        cookie: 0,
                    },
                );
            }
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
        self.enqueue(
            &mut state,
            Event {
                wd,
                mask: IGNORED,
                name: Vec::new(),
                cookie: 0,
            },
        );
        drop(state);
        self.outside().forget(inode);
        0
    }

    pub(super) fn available(&self) -> i32 {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .events
            .iter()
            .map(Event::len)
            .sum::<usize>() as i32
    }

    pub(super) fn read(&self, address: usize, len: usize, nonblock: bool) -> Result<i64, Pending> {
        loop {
            let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if !state.events.is_empty() {
                let mut bytes = Vec::new();
                let mut count = 0;
                for event in &state.events {
                    if event.len() > len - bytes.len() {
                        break;
                    }
                    event.serialize(&mut bytes);
                    count += 1;
                }
                if count == 0 {
                    return Ok(-EINVAL);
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
            let interest = |fd| host::Interest {
                fd,
                read: true,
                write: false,
            };
            match host::poll(
                &[interest(self.as_fd()), interest(self.changes.as_fd())],
                None,
            ) {
                Ok(ready) => {
                    if ready[1].read {
                        let _files = FILES.lock().unwrap_or_else(|e| e.into_inner());
                        self.collect_outside();
                    }
                }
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
        if let Some(watched) = files.volume_watch(path, mask & ONLYDIR != 0)? {
            if mask & !(ALL_EVENTS | ONLYDIR | DONT_FOLLOW | MASK_ADD) != 0 {
                return Err(Pending("inotify_add_watch: opções fora do volume"));
            }
            return Ok(match watched {
                Ok(inode) => {
                    let wd = observer.add(inode, mask);
                    if wd > 0
                        && let Some(directory) = files.volume_followed(path)
                    {
                        observer.follow(inode, directory);
                    }
                    wd
                }
                Err(errno) => errno,
            });
        }
        let Some(resource) = files.by_path(path) else {
            return Ok(-2);
        };
        let directory = files.grants_directory_watch(path);
        let supported = if directory {
            DIRECTORY_EVENTS
        } else {
            FILE_EVENTS
        };
        if mask & !(supported | MASK_ADD) != 0 {
            return Err(Pending(
                "inotify_add_watch: máscara fora do contrato de arquivos concedidos",
            ));
        }
        let Some(inode) = resource.observed_inode else {
            return Err(Pending(
                "inotify_add_watch requer recurso privado com operações mediadas",
            ));
        };
        let wd = observer.add(inode, mask);
        if wd > 0 && super::trace_enabled() {
            eprintln!(
                "linux: inotify watch path={:?} mask={mask:#x} wd={wd}",
                String::from_utf8_lossy(path)
            );
        }
        Ok(wd)
    })
}

pub(super) fn remove(args: [u64; 6]) -> Result<i64, Pending> {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    Ok(match files.observer(args[0] as i32) {
        Ok(observer) => observer.remove(args[1] as i32),
        Err(e) => e,
    })
}
