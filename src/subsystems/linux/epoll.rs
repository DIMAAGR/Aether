//! epoll ARM64 no recorte level-triggered de leitura do Looper Android.

use super::{
    FILES, Pending, SPACE,
    descriptors::{Descriptors, PollDescriptor},
    errno::{EBADF, EFAULT, EINVAL},
    eventhub_wake,
};
use crate::platforms::{fd_events::ReadQueue, memory::copy};
use std::{
    collections::BTreeMap,
    os::fd::AsFd,
    sync::{Arc, Mutex},
    time::Duration,
};

const CLOEXEC: u32 = 0x80000;
const EVENT_SIZE: usize = 16;
const EPOLLIN: u32 = 1;
const EPOLLERR: u32 = 8;
const EPOLLHUP: u32 = 16;
const EPOLLWAKEUP: u32 = 1 << 29;

struct Registration {
    token: usize,
    data: u64,
    device_watch: bool,
    wake: Option<Arc<eventhub_wake::Registration>>,
}

struct Registrations {
    next_token: usize,
    by_descriptor: BTreeMap<i32, Registration>,
}

pub(super) struct Epoll {
    queue: ReadQueue,
    registrations: Mutex<Registrations>,
}

impl Epoll {
    pub(super) fn cancel_wakeups(&self) {
        let mut registrations = self.registrations.lock().unwrap_or_else(|e| e.into_inner());
        for registration in registrations.by_descriptor.values_mut() {
            registration.wake = None;
        }
    }

    pub(super) fn forget(&self, fd: i32, target: &PollDescriptor) {
        let mut registrations = self.registrations.lock().unwrap_or_else(|e| e.into_inner());
        if registrations.by_descriptor.remove(&fd).is_some() {
            self.queue.forget(target.as_fd());
        }
    }

    fn control(
        &self,
        operation: u64,
        fd: i32,
        target: &PollDescriptor,
        event: (u32, u64),
        files: &Descriptors,
    ) -> Result<i64, Pending> {
        let mut registrations = self.registrations.lock().unwrap_or_else(|e| e.into_inner());
        let present = registrations.by_descriptor.contains_key(&fd);
        match operation {
            1 if present => return Ok(-17),     // EEXIST
            2 | 3 if !present => return Ok(-2), // ENOENT
            1..=3 => {}
            _ => return Ok(-EINVAL),
        }
        let token = (operation != 2).then_some(registrations.next_token);
        let (flags, data) = event;
        let (device_watch, wake) = if flags & EPOLLWAKEUP != 0 && files.eventhub_power() {
            let domain = files
                .binder_domain()
                .ok_or(Pending("autoridade de energia ausente"))?;
            if let Some(previous) = registrations.by_descriptor.get(&fd)
                && previous.wake.is_some()
            {
                (previous.device_watch, previous.wake.clone())
            } else {
                let pipe = files.pipe_wake(fd);
                let (root, queue) = match target {
                    PollDescriptor::Observer(observer)
                        if files
                            .device_root_inode()
                            .is_some_and(|inode| observer.watches_device_root(inode)) =>
                    {
                        (true, &observer.wake)
                    }
                    PollDescriptor::Pipe(_)
                        if registrations
                            .by_descriptor
                            .values()
                            .any(|registered| registered.device_watch) =>
                    {
                        (
                            false,
                            pipe.as_deref()
                                .ok_or(Pending("EPOLLWAKEUP requer pipe privado do EventHub"))?,
                        )
                    }
                    _ => return Ok(-95), // EOPNOTSUPP: no energy grant for this event source.
                };
                let wake = match queue.attach(target.clone(), domain) {
                    Ok(wake) => wake,
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                        return Ok(-16);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => return Ok(-16),
                    Err(_) => return Err(Pending("asserção de repouso do EventHub indisponível")),
                };
                (root, Some(wake))
            }
        } else {
            (false, None)
        };
        self.queue
            .change(target.as_fd(), token)
            .map_err(|_| Pending("kevent recusou controle do epoll"))?;
        if let Some(token) = token {
            registrations.by_descriptor.insert(
                fd,
                Registration {
                    token,
                    data,
                    device_watch,
                    wake,
                },
            );
            registrations.next_token = token
                .checked_add(1)
                .ok_or(Pending("tokens de epoll esgotados"))?;
        } else {
            registrations.by_descriptor.remove(&fd);
        }
        Ok(0)
    }
}

pub(super) fn create(args: [u64; 6]) -> Result<i64, Pending> {
    let flags = args[0] as u32;
    if flags & !CLOEXEC != 0 {
        return Ok(-EINVAL);
    }
    let queue = ReadQueue::new().map_err(|_| Pending("kqueue indisponível"))?;
    let epoll = Epoll {
        queue,
        registrations: Mutex::new(Registrations {
            next_token: 1,
            by_descriptor: BTreeMap::new(),
        }),
    };
    Ok(FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish_epoll(epoll, flags)
        .map(i64::from)
        .unwrap_or(-24))
}

pub(super) fn control(args: [u64; 6]) -> Result<i64, Pending> {
    let [set, operation, fd, address, ..] = args;
    let (set, fd) = (set as i32, fd as i32);
    if set == fd || !(1..=3).contains(&operation) {
        return Ok(-EINVAL);
    }
    let event = if operation == 2 {
        (0, 0)
    } else {
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        let mut event = [0; EVENT_SIZE];
        if !space.accessible(address as usize, event.len(), false)?
            || !copy::read(address as usize, &mut event)
        {
            return Ok(-EFAULT);
        }
        let flags = u32::from_le_bytes(event[..4].try_into().expect("epoll events"));
        if flags & !EPOLLWAKEUP != EPOLLIN {
            return Err(Pending("eventos epoll fora do perfil de leitura"));
        }
        (
            flags,
            u64::from_le_bytes(event[8..].try_into().expect("epoll data")),
        )
    };
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let Some(epoll) = files.epoll(set) else {
        return Ok(if files.fcntl(set, 1) == Ok(-EBADF) {
            -EBADF
        } else {
            -EINVAL
        });
    };
    if files.is_file(fd) {
        return Ok(-1); // EPERM: a file cannot be waited for.
    }
    let Some(target) = files.pollable(fd)? else {
        return Ok(-EBADF);
    };
    // Holding FILES orders registration against close and guest descriptor reuse.
    epoll.control(operation, fd, &target, event, &files)
}

pub(super) fn wait(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, address, capacity, millis, mask, ..] = args;
    if mask != 0 {
        return Err(Pending("epoll_pwait com troca de máscara fora do perfil"));
    }
    if !(1..=1024).contains(&capacity) {
        return Ok(-EINVAL);
    }
    let Some(epoll) = FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .epoll(fd as i32)
    else {
        return Ok(-EBADF);
    };
    let millis = millis as i32;
    let timeout = (millis >= 0).then(|| Duration::from_millis(millis as u64));
    {
        let registrations = epoll
            .registrations
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        for registration in registrations.by_descriptor.values() {
            if let Some(wake) = &registration.wake {
                wake.before_wait()?;
            }
        }
    }
    let events = match epoll.queue.wait(capacity as usize, timeout) {
        Ok(events) => events,
        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => return Ok(-4),
        Err(_) => return Err(Pending("kevent recusou espera do epoll")),
    };
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let registrations = epoll
        .registrations
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut output = Vec::with_capacity(events.len() * EVENT_SIZE);
    for event in events {
        let Some(registered) = registrations
            .by_descriptor
            .values()
            .find(|r| r.token == event.token)
        else {
            continue;
        };
        let mut flags = EPOLLIN;
        if event.hangup {
            flags |= EPOLLHUP;
        }
        if event.error {
            flags |= EPOLLERR;
        }
        output.extend_from_slice(&flags.to_le_bytes());
        output.extend_from_slice(&[0; 4]);
        output.extend_from_slice(&registered.data.to_le_bytes());
    }
    if output.is_empty() {
        return Ok(0);
    }
    if !space.accessible(address as usize, output.len(), true)? {
        return Ok(-EFAULT);
    }
    // SAFETY: SPACE keeps the complete event array writable through the copy.
    Ok(if unsafe { copy::write(address as usize, &output) } {
        (output.len() / EVENT_SIZE) as i64
    } else {
        -EFAULT
    })
}
