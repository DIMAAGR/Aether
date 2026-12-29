//! Keep polling, descriptor flags and removal tied to the same table entry.
use super::*;

impl Descriptors {
    pub(in super::super) fn nonblocking(&self, number: i32) -> bool {
        self.opened
            .get(&number)
            .is_some_and(|d| d.status_flags & super::super::eventfd::NONBLOCK != 0)
    }

    pub(in super::super) fn selinux_access(
        &self,
        number: i32,
    ) -> Option<Arc<Mutex<super::super::binder_policy::Access>>> {
        match &self.opened.get(&number)?.content {
            Content::SelinuxAccess(file) => Some(Arc::clone(file)),
            _ => None,
        }
    }

    pub(in super::super) fn creation_label_owner(&self, number: i32) -> Option<i64> {
        match self.opened.get(&number)?.content {
            Content::CreationLabel(owner) => Some(owner),
            _ => None,
        }
    }

    /// A regular file or a directory, which `poll` always finds ready.
    pub(in super::super) fn is_file(&self, number: i32) -> bool {
        (self.opened.get(&number)).is_some_and(|entry| matches!(entry.content, Content::File(_)))
    }

    pub(in super::super) fn pollable(&self, number: i32) -> Result<Option<PollDescriptor>, super::super::Pending> {
        let Some(entry) = self.opened.get(&number) else {
            return Ok(None);
        };
        match &entry.content {
            Content::Binder(..)
                if entry.name == binder::DEVICE && self.binder_notification.is_some() =>
            {
                Ok(self
                    .binder_notification
                    .as_ref()
                    .map(|fd| PollDescriptor::Pipe(Arc::clone(fd))))
            }
            Content::Binder(_, Some(counter)) => {
                Ok(Some(PollDescriptor::EventCounter(Arc::clone(counter))))
            }
            Content::Observer(observer) => Ok(Some(PollDescriptor::Observer(Arc::clone(observer)))),
            Content::Timer(timer) => Ok(Some(PollDescriptor::Timer(Arc::clone(timer)))),
            Content::EventCounter(counter) => {
                Ok(Some(PollDescriptor::EventCounter(Arc::clone(counter))))
            }
            Content::UnixStream(stream) => Ok(Some(PollDescriptor::UnixStream(Arc::clone(stream)))),
            Content::UnixPackets(stream) => {
                Ok(Some(PollDescriptor::UnixPackets(Arc::clone(stream))))
            }
            // One with no destination is handled by its caller.
            Content::Inet(socket) => match socket.host() {
                Some(host) => Ok(Some(PollDescriptor::Inet(host))),
                None => Err(super::super::Pending("espera em socket IP sem destino")),
            },
            Content::UnixListener(listener) => {
                Ok(Some(PollDescriptor::UnixListener(Arc::clone(listener))))
            }
            Content::Pipe(pipe, _) if entry.status_flags & 3 == 0 => {
                Ok(Some(PollDescriptor::Pipe(Arc::clone(pipe))))
            }
            _ => Err(super::super::Pending(
                "poll: descritor fora do perfil de socket ou leitor de pipe",
            )),
        }
    }

    /// Path of `name` below an open directory. Access is decided later, by the
    /// same rules as for the absolute path. The descriptor keeps the name it
    /// was opened with, so a directory moved meanwhile no longer resolves.
    pub(in super::super) fn directory_child(
        &self,
        number: i32,
        name: &[u8],
    ) -> Result<Result<Vec<u8>, i64>, super::super::Pending> {
        let Some(descriptor) = self.opened.get(&number) else {
            return Ok(Err(-super::super::errno::EBADF));
        };
        let directory = match &descriptor.content {
            Content::File(resource) => resource
                .file
                .metadata()
                .map_err(|_| super::super::Pending("directory metadata unavailable"))?
                .is_dir(),
            _ => false,
        };
        if !directory {
            return Ok(Err(-20)); // ENOTDIR
        }
        let mut path = descriptor.name.clone();
        let mut entered = false;
        for part in name.split(|byte| *byte == b'/') {
            if part == b".." {
                // No opened directory is reached through a link, so its name
                // says where it is. A component below may be a link or absent.
                if entered {
                    return Err(super::super::Pending("parent component below a directory"));
                }
                let above = path.iter().rposition(|&byte| byte == b'/').unwrap_or(0);
                path.truncate(above.max(1));
            } else if !matches!(part, b"" | b".") {
                entered = true;
                if path.last() != Some(&b'/') {
                    path.push(b'/');
                }
                path.extend_from_slice(part);
            }
        }
        Ok(Ok(path))
    }

    /// Whether the package manager listing rules apply to this directory.
    pub(in super::super) fn in_apk_stage(&self, number: i32) -> bool {
        self.opened
            .get(&number)
            .is_some_and(|descriptor| descriptor.name.starts_with(b"/data/app/"))
    }

    pub(in super::super) fn resource(&self, number: i32) -> Option<&FileResource> {
        match &self.opened.get(&number)?.content {
            Content::File(file) => Some(file),
            Content::StatsBarrier(..)
            | Content::Uevent(_)
            | Content::UnconnectedUnix(_)
            | Content::SharedMemory(..)
            | Content::Observer(..)
            | Content::Timer(..)
            | Content::Epoll(..)
            | Content::EventCounter(..)
            | Content::SelinuxContext(..)
            | Content::CreationLabel(..)
            | Content::NetworkConfig(..)
            | Content::SelinuxAccess(..)
            | Content::Binder(..)
            | Content::CharacterDevice(..)
            | Content::Proc(..)
            | Content::UnixStream(..)
            | Content::UnixPackets(..)
            | Content::Inet(..)
            | Content::UnixListener(..)
            | Content::Pipe(..) => None,
        }
    }

    pub(in super::super) fn readable(&self, number: i32) -> bool {
        self.opened
            .get(&number)
            .is_some_and(|d| d.status_flags & O_PATH == 0)
    }

    pub(in super::super) fn set_fd_flags(&mut self, fd: i32, flags: u64) -> i64 {
        let Some(entry) = self.opened.get_mut(&fd) else {
            return -EBADF;
        };
        entry.cloexec = flags & 1 != 0;
        0
    }

    pub(in super::super) fn fcntl(&self, fd: i32, cmd: u32) -> Result<i64, super::super::Pending> {
        let Some(entry) = self.opened.get(&fd) else {
            return Ok(-EBADF);
        };
        match cmd {
            1 => Ok(i64::from(entry.cloexec)),      // F_GETFD
            3 => Ok(i64::from(entry.status_flags)), // F_GETFL
            _ => Err(super::super::Pending("fcntl: comando fora do perfil")),
        }
    }

    pub(in super::super) fn set_status_flags(&mut self, fd: i32, flags: u64) -> Result<i64, super::super::Pending> {
        let Some(entry) = self.opened.get_mut(&fd) else {
            return Ok(-EBADF);
        };
        if let Content::Pipe(pipe, wake) = &entry.content
            && flags & !(3 | u64::from(super::super::fd_events::O_NONBLOCK)) == 0
        {
            let nonblocking = flags as u32 & super::super::fd_events::O_NONBLOCK;
            let update =
                || crate::platforms::fd_events::set_nonblocking(pipe.as_fd(), nonblocking != 0);
            let result = if let Some(wake) = wake.as_ref().filter(|_| entry.status_flags & 3 == 1) {
                wake.set_nonblocking(nonblocking != 0, update)
            } else {
                update()
            };
            if let Err(error) = result {
                if error.kind() == std::io::ErrorKind::WouldBlock {
                    return Ok(-16); // EBUSY: registration requires a nonblocking writer.
                }
                return Err(super::super::Pending(
                    "fcntl: modo não bloqueante do pipe indisponível",
                ));
            }
            entry.status_flags = entry.status_flags & !super::super::fd_events::O_NONBLOCK | nonblocking;
            return Ok(0);
        }
        if matches!(entry.content, Content::File(..)) {
            // Linux takes only SETFL_MASK and ignores the rest. A file or a
            // directory never blocks, so that bit is only remembered. The
            // others change what a write does and must stay as opened.
            const O_NONBLOCK: u32 = 0o4000;
            const OTHERS: u32 = 0o2000 | 0o20_0000 | 0o100_0000; // APPEND, DIRECT, NOATIME
            const O_PATH: u32 = 0o1000_0000;
            if entry.status_flags & O_PATH != 0 {
                return Ok(-EBADF);
            }
            let flags = flags as u32;
            if (flags ^ entry.status_flags) & OTHERS == 0 {
                entry.status_flags = entry.status_flags & !O_NONBLOCK | flags & O_NONBLOCK;
                return Ok(0);
            }
            return Err(super::super::Pending("F_SETFL muda o modo de escrita do arquivo"));
        }
        if matches!(entry.content, Content::Observer(..))
            && flags & !(3 | u64::from(super::super::inotify::NONBLOCK)) == 0
        {
            entry.status_flags = flags as u32 & super::super::inotify::NONBLOCK;
            return Ok(0);
        }
        if let Content::UnixPackets(socket) = &entry.content
            && flags & !(3 | 0o4000) == 0
        {
            // dup shares the open description, but not FD_CLOEXEC.
            let socket = Arc::clone(socket);
            for alias in self.opened.values_mut() {
                if matches!(&alias.content,Content::UnixPackets(s) if Arc::ptr_eq(s,&socket)) {
                    alias.status_flags = (flags as u32 & 0o4000) | 2;
                }
            }
            return Ok(0);
        }
        if let Content::Inet(socket) = &entry.content {
            let socket = Arc::clone(socket);
            for alias in self.opened.values_mut() {
                if matches!(&alias.content, Content::Inet(s) if Arc::ptr_eq(s, &socket)) {
                    alias.status_flags = (flags as u32 & 0o4000) | 2;
                }
            }
            return Ok(0);
        }
        if let Content::EventCounter(counter) = &entry.content
            && flags & !(3 | 0o4000) == 0
        {
            let counter = Arc::clone(counter);
            for alias in self.opened.values_mut() {
                if matches!(&alias.content, Content::EventCounter(c) if Arc::ptr_eq(c, &counter)) {
                    alias.status_flags = (flags as u32 & 0o4000) | 2;
                }
            }
            return Ok(0);
        }
        if matches!(entry.content, Content::UnconnectedUnix(..)) && flags & !(3 | 0o4000) == 0 {
            entry.status_flags = (flags as u32 & 0o4000) | 2;
            return Ok(0);
        }
        if matches!(&entry.content,Content::UnixStream(s) if s.paired) && flags & !(3 | 0o4000) == 0
        {
            entry.status_flags = (flags as u32 & 0o4000) | 2;
            return Ok(0);
        }
        if matches!(entry.content, Content::UnixStream(..)) && flags & !3 == 0o4000 {
            // The adopted socket is already nonblocking. Keep its host flags pinned.
            return Ok(0);
        }
        Err(super::super::Pending(
            "F_SETFL fora do perfil de socket não bloqueante",
        ))
    }

    pub(in super::super) fn unlink(&mut self, number: i32) -> Option<Descriptor> {
        if self.epoll_count != 0
            && let Ok(Some(target)) = self.pollable(number)
        {
            for descriptor in self.opened.values() {
                if let Content::Epoll(epoll) = &descriptor.content {
                    epoll.forget(number, &target);
                }
            }
        }
        let descriptor = self.opened.remove(&number)?;
        self.release_recovery_locks(&descriptor);
        self.notify_file(
            &descriptor,
            if descriptor.status_flags & 3 != 0 {
                super::super::inotify::CLOSE_WRITE
            } else {
                super::super::inotify::CLOSE_NOWRITE
            },
        );
        self.volume_closed(&descriptor);
        if let Content::Epoll(epoll) = &descriptor.content {
            epoll.cancel_wakeups();
            self.epoll_count -= 1;
        }
        Some(descriptor)
    }

    // Rollback of locally created pipes and sockets.
    pub(in super::super) fn close(&mut self, number: i32) -> i64 {
        if self.unlink(number).is_some() {
            0
        } else {
            -EBADF
        }
    }
}
