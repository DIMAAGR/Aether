//! Descritores convidados do perfil de arquivos regulares somente leitura.
use super::sockets::{Endpoint, inet};
use crate::platforms::{packet_stream::PacketStream, unix_stream::Listener};
use crate::subsystems::android::binder;
use crate::subsystems::linux::errno::{EACCES, EBADF, EFAULT};
mod directory;
mod exports;
mod package_state;
mod private_directory;
mod protected;
mod unowned;
mod volume;
pub(super) use directory::getdents;
pub(super) use unowned::Change;
pub(super) use volume::Status as VolumeStatus;

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::fs::FileExt;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU8, Ordering::Relaxed},
};

/// RLIMIT_NOFILE, which Android's init sets for the services.
pub(super) const OPEN_FILES: i32 = 32768;
const EMFILE: i64 = 24;
const NO_ENTRY: i64 = 2;
const O_NONBLOCK: u32 = 0o4000;
const O_NOFOLLOW: u32 = 0o100000;
const O_LARGEFILE: u32 = 0o400000;
const O_CLOEXEC: u32 = 0o2000000;
const O_PATH: u32 = 0o10000000;
const O_DIRECTORY: u32 = 0o40000;

#[derive(Clone)]
pub(super) struct FileResource {
    pub(super) file: Arc<File>,
    pub(super) owner: Option<(u32, u32)>,
    pub(super) system_mode: Option<u32>,
    pub(super) private_mode: Option<u32>,
    transferable: bool,
    sealed: Option<super::verity::SealedObject>,
    // Only direct volume files expose volume operations to the guest.
    volume: Option<volume::Backing>,
    pub(super) observed_inode: Option<(u64, u64)>,
}

/// What the host hands out of the directory of another installed app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NeighborNode {
    Package,
    Directory,
    Library,
}

impl NeighborNode {
    fn of(path: &[u8]) -> Option<Self> {
        let inside = path.strip_prefix(b"/data/app/~~")?;
        // The random directory, and the one of the package.
        let mut parts = inside.splitn(3, |b| *b == b'/');
        let (_, _, inside) = (parts.next()?, parts.next()?, parts.next()?);
        match inside {
            b"base.apk" => Some(Self::Package),
            b"lib" | b"lib/arm64" => Some(Self::Directory),
            _ => (inside.strip_prefix(b"lib/arm64/")?.strip_suffix(b".so"))
                .filter(|name| !name.is_empty() && !name.contains(&b'/'))
                .map(|_| Self::Library),
        }
    }
}

/// The allocation also identifies the open socket across a connect attempt.
pub(super) struct UnconnectedUnix {
    pub(super) kind: u64,
    pub(super) shutdown: AtomicU8,
    /// A datagram socket connected to logd.
    pub(super) log: AtomicBool,
}

/// Existing read-only character devices of the guest; no host device handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CharacterDevice {
    Entropy,
    Null,
}

impl CharacterDevice {
    pub(super) fn at(path: &[u8]) -> Option<Self> {
        match path {
            b"/dev/urandom" => Some(Self::Entropy),
            b"/dev/null" => Some(Self::Null),
            _ => None,
        }
    }

    pub(super) fn metadata(self) -> [u8; 128] {
        let minor = match self {
            Self::Entropy => 9u64,
            Self::Null => 3,
        };
        let mut stat = [0; 128];
        // Stable guest /dev identity, separate from host devices. Linux
        // mem character devices have major 1 and minor 9 or 3.
        for (offset, value) in [(0, 0x12u64), (8, minor), (32, 1 << 8 | minor)] {
            stat[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
        }
        // This profile grants reading only. In particular, publishing stat
        // does not permit seeding or opening the host's entropy device.
        for (offset, value) in [
            (16, 0o20444u32),
            (20, 1),
            (56, super::memory::PAGE_SIZE as u32),
        ] {
            stat[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        stat
    }
}

enum Content {
    SharedMemory(Arc<super::ashmem::Region>),
    Binder(
        Arc<Mutex<binder::OpenFile>>,
        Option<Arc<super::eventfd::Counter>>,
    ),
    Epoll(Arc<super::epoll::Epoll>),
    Timer(Arc<super::timerfd::Timer>),
    Observer(Arc<super::inotify::Observer>),
    UnconnectedUnix(Arc<UnconnectedUnix>),
    Uevent(Arc<AtomicBool>),
    StatsBarrier(Arc<binder::Domain>, u64),
    EventCounter(Arc<super::eventfd::Counter>),
    SelinuxAccess(Arc<Mutex<super::binder_policy::Access>>),
    NetworkConfig(Arc<super::network_config::Handle>),
    SelinuxContext(Vec<u8>),
    /// attr/fscreate of the thread with this identifier.
    CreationLabel(i64),
    CharacterDevice(CharacterDevice),
    File(FileResource),
    Proc(super::procfs::Node, Option<Vec<u8>>),
    UnixStream(Arc<Endpoint>),
    UnixPackets(Arc<PacketStream>),
    Inet(Arc<inet::Socket>),
    UnixListener(Arc<Listener>),
    Pipe(Arc<OwnedFd>, Option<Arc<super::eventhub_wake::Queue>>),
}

#[derive(Clone)]
pub(super) enum PollDescriptor {
    EventCounter(Arc<super::eventfd::Counter>),
    Timer(Arc<super::timerfd::Timer>),
    Observer(Arc<super::inotify::Observer>),
    UnixStream(Arc<Endpoint>),
    UnixPackets(Arc<PacketStream>),
    UnixListener(Arc<Listener>),
    Pipe(Arc<OwnedFd>),
    Inet(Arc<OwnedFd>),
}

impl AsFd for PollDescriptor {
    fn as_fd(&self) -> BorrowedFd<'_> {
        match self {
            Self::EventCounter(counter) => counter.as_fd(),
            Self::Observer(observer) => observer.as_fd(),
            Self::Timer(timer) => timer.as_fd(),
            Self::UnixStream(stream) => stream.as_fd(),
            Self::UnixPackets(stream) => stream.as_fd(),
            Self::UnixListener(listener) => listener.as_fd(),
            Self::Pipe(pipe) | Self::Inet(pipe) => pipe.as_fd(),
        }
    }
}

pub(super) struct Descriptor {
    content: Content,
    name: Vec<u8>,
    offset: u64,
    cloexec: bool,
    status_flags: u32,
}

pub(super) struct Descriptors {
    binder_admitted: bool,
    epoll_count: usize,
    eventhub_power: bool,
    binder_domain: Option<Arc<binder::Domain>>,
    binder_notification: Option<Arc<OwnedFd>>,
    binder_file: Option<std::sync::Weak<File>>,
    pub(super) egl_display: Option<std::os::unix::net::UnixStream>,
    /// The way out of an app that holds INTERNET.
    pub(super) network: Option<Arc<crate::subsystems::android::netd::Network>>,
    /// Lazy read-only channel to the supervisor for verified visible neighbor
    /// `base.apk` files (e.g. `DynamiteModule` / `createPackageContext`).
    pub(super) neighbor_code: Option<Arc<Mutex<std::os::unix::net::UnixStream>>>,
    neighbor_denied: std::collections::BTreeSet<Vec<u8>>,
    /// The app may talk to logd, whose lines go to this output.
    /// The value is the distance of the local time from UTC, in seconds.
    pub(super) log_offset: Option<i64>,
    log: Option<super::logger::Log>,
    property_endpoint: Option<Endpoint>,
    property_client: Option<Arc<Mutex<crate::subsystems::android::properties::PropertyClient>>>,
    exports: BTreeMap<Vec<u8>, FileResource>,
    /// Published files whose content nobody has checked yet. They do not open.
    unverified: BTreeMap<Vec<u8>, exports::Unverified>,
    opened: BTreeMap<i32, Descriptor>,
    aliases: BTreeMap<Vec<u8>, Vec<u8>>,
    filesystems: BTreeMap<Vec<u8>, [u8; 120]>,
    framework_scan: bool,
    image_listing: bool,
    private_directories: BTreeMap<Vec<u8>, private_directory::PrivateDirectory>,
    integrity: Option<super::verity::IntegrityEnvironment>,
    volume: Option<volume::Volume>,
    /// `/storage/emulated`, which the apps of the Mac user share.
    shared: Option<volume::Volume>,
    /// Where the shared memory device is.
    shared_memory: Option<Vec<u8>>,
    move_cookie: u32,
    relro: BTreeMap<Vec<u8>, std::ops::Range<u64>>,
    /// Of libraries built for 4 KiB (ADR 109).
    late_code: BTreeMap<Vec<u8>, crate::platforms::thread_pointer::CodeSegment>,
}

impl Descriptor {
    // Called after unlinking and outside FILES, just like Binder release.
    pub(super) fn finish_close(self) -> i64 {
        match self.content {
            Content::StatsBarrier(domain, g) => {
                super::network_config::synchronize_stats(&domain, g)
            }
            Content::Inet(socket) => {
                socket.release();
                0
            }
            _ => 0,
        }
    }
}

impl Descriptors {
    pub(super) const fn new() -> Self {
        Self {
            binder_admitted: false,
            epoll_count: 0,
            eventhub_power: false,
            binder_domain: None,
            binder_notification: None,
            binder_file: None,
            egl_display: None,
            network: None,
            neighbor_code: None,
            neighbor_denied: std::collections::BTreeSet::new(),
            log_offset: None,
            log: None,
            property_endpoint: None,
            property_client: None,
            exports: BTreeMap::new(),
            unverified: BTreeMap::new(),
            opened: BTreeMap::new(),
            aliases: BTreeMap::new(),
            filesystems: BTreeMap::new(),
            framework_scan: false,
            image_listing: false,
            private_directories: BTreeMap::new(),
            integrity: None,
            volume: None,
            shared: None,
            shared_memory: None,
            move_cookie: 0,
            relro: BTreeMap::new(),
            late_code: BTreeMap::new(),
        }
    }

    pub(super) fn filesystem(&self, fd: i32) -> Result<Option<[u8; 120]>, super::Pending> {
        self.opened
            .get(&fd)
            .map(|d| {
                let volume = match &d.content {
                    Content::File(file) => self.filesystem_of(file),
                    _ => None,
                };
                volume
                    .or_else(|| self.filesystems.get(&d.name).copied())
                    .ok_or(super::Pending("filesystem sem metadados de referência"))
            })
            .transpose()
    }

    pub(super) fn observe_visual_files(&self, closure: &str) {
        super::scan_io::visual::enable(self.exports.keys().map(Vec::as_slice), closure);
    }

    pub(super) fn inherit_streams(&mut self) -> std::io::Result<()> {
        for stream in crate::platforms::process::inherited_streams()? {
            let fd = stream.number;
            let file = Arc::new(stream.file);
            if let (2, Some(offset)) = (fd, self.log_offset) {
                self.log = Some(super::logger::Log::new(Arc::clone(&file), offset));
            }
            let access = match (stream.readable, stream.writable) {
                (true, true) => 2,
                (_, true) => 1,
                _ => 0,
            };
            let status_flags = access
                | (u32::from(stream.nonblocking) * 0o4000)
                | (u32::from(stream.append) * 0o2000);
            self.opened.insert(
                fd,
                Descriptor {
                    content: Content::File(FileResource {
                        file,
                        owner: None,
                        observed_inode: None,
                        system_mode: None,
                        private_mode: None,
                        sealed: None,
                        transferable: false,
                        volume: None,
                    }),
                    name: format!("/dev/fd/{fd}").into_bytes(),
                    offset: 0,
                    cloexec: false,
                    status_flags,
                },
            );
        }
        Ok(())
    }

    pub(super) fn has_log(&self) -> bool {
        self.log.is_some()
    }

    /// The log that a socket is connected to.
    pub(super) fn log_socket(&self, fd: i32) -> Option<super::logger::Log> {
        let socket = self.unconnected_unix(fd)?;
        socket.log.load(Relaxed).then(|| self.log.clone())?
    }

    /// Whether the number is a stream inherited from the supervisor, or a
    /// copy of one.
    pub(super) fn is_stream(&self, fd: i32) -> bool {
        self.opened.get(&fd).is_some_and(|descriptor| {
            matches!(descriptor.content, Content::File(_))
                && descriptor.name.starts_with(b"/dev/fd/")
        })
    }

    pub(super) fn admit_binder(&mut self) {
        self.binder_admitted = true;
    }

    pub(super) fn attach_binder_domain(&mut self, domain: binder::Domain) -> std::io::Result<()> {
        if self.binder_admitted {
            return Err(std::io::ErrorKind::AlreadyExists.into());
        }
        self.binder_domain = Some(Arc::new(domain));
        self.binder_admitted = true;
        Ok(())
    }

    pub(super) fn set_binder_notification(&mut self, notification: Option<OwnedFd>) {
        self.binder_notification = notification.map(Arc::new);
    }

    pub(super) fn binder_domain(&self) -> Option<Arc<binder::Domain>> {
        self.binder_domain.clone()
    }

    pub(super) fn guest_uid(&self) -> u32 {
        self.binder_domain
            .as_ref()
            .map_or(super::GUEST_UID, |domain| domain.uid())
    }

    pub(super) fn binder_admitted(&self) -> bool {
        self.binder_admitted
    }

    pub(super) fn eventhub_power(&self) -> bool {
        self.eventhub_power
    }

    pub(super) fn binder_thread_exit(&self, tid: i64) {
        for description in self.opened.values() {
            if let Content::Binder(file, _) = &description.content {
                file.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .thread_exit(tid);
            }
        }
    }

    pub(super) fn binder(&self, number: i32) -> Option<Arc<Mutex<binder::OpenFile>>> {
        match &self.opened.get(&number)?.content {
            Content::Binder(file, _) => Some(Arc::clone(file)),
            _ => None,
        }
    }

    // r1 libhardware_legacy has one process-wide registration. No
    // Darwin socket, sender, queue or task exists for this guest namespace.
    pub(super) fn open_uevent(&mut self) -> Result<i32, i64> {
        if !self
            .binder_domain
            .as_ref()
            .is_some_and(|d| d.is_system_server())
        {
            return Err(-97); // EAFNOSUPPORT
        }
        if self
            .opened
            .values()
            .any(|d| matches!(d.content, Content::Uevent(_)))
        {
            return Err(-98); // EADDRINUSE
        }
        self.publish_socket(Content::Uevent(Arc::new(AtomicBool::new(false))), 0)
            .ok_or(-EMFILE)
    }

    pub(super) fn uevent(&self, number: i32) -> Option<&Arc<AtomicBool>> {
        match &self.opened.get(&number)?.content {
            Content::Uevent(bound) => Some(bound),
            _ => None,
        }
    }

    pub(super) fn publish_unconnected_unix(&mut self, kind: u64, flags: u32) -> Option<i32> {
        let fd = self.next_fd()?;
        self.opened.insert(
            fd,
            Descriptor {
                content: Content::UnconnectedUnix(Arc::new(UnconnectedUnix {
                    kind,
                    shutdown: AtomicU8::new(0),
                    log: AtomicBool::new(false),
                })),
                name: format!("socket:[{fd}]").into_bytes(),
                offset: 0,
                cloexec: flags & O_CLOEXEC != 0,
                status_flags: (flags & 0o4000) | 2,
            },
        );
        Some(fd)
    }

    pub(super) fn unconnected_unix(&self, number: i32) -> Option<&UnconnectedUnix> {
        match &self.opened.get(&number)?.content {
            Content::UnconnectedUnix(socket) => Some(socket),
            _ => None,
        }
    }

    pub(super) fn set_property_endpoint(&mut self, endpoint: Endpoint) {
        self.property_endpoint = Some(endpoint);
    }

    pub(super) fn set_property_client(
        &mut self,
        client: crate::subsystems::android::properties::PropertyClient,
    ) {
        self.property_client = Some(Arc::new(Mutex::new(client)));
    }

    pub(super) fn property_client(
        &self,
    ) -> Option<Arc<Mutex<crate::subsystems::android::properties::PropertyClient>>> {
        // Consume the dedicated readiness connection before subsequent commands.
        if self.property_endpoint.is_some() {
            return None;
        }
        self.property_client.clone()
    }

    pub(super) fn unix_connect_token(&self, number: i32) -> Result<Arc<UnconnectedUnix>, i64> {
        match self
            .opened
            .get(&number)
            .map(|descriptor| &descriptor.content)
        {
            Some(Content::UnconnectedUnix(token)) => Ok(token.clone()),
            Some(_) => Err(-106), // EISCONN
            None => Err(-9),      // EBADF
        }
    }

    // The initial token outlives the table lock during connect or bind.
    // A reused number must never receive the previous socket's completion.
    // Borrow the checked slot through publication, without cloning its Arc.
    fn connection_entry<'a>(
        current: Option<&'a mut Descriptor>,
        token: &Arc<UnconnectedUnix>,
    ) -> Result<&'a mut Descriptor, i64> {
        let entry = current.ok_or(-EBADF)?;
        match &entry.content {
            Content::UnconnectedUnix(active) if Arc::ptr_eq(token, active) => Ok(entry),
            Content::UnconnectedUnix(_) => Err(-EBADF),
            _ => Err(-106), // EISCONN
        }
    }

    pub(super) fn connect_packets(
        &mut self,
        number: i32,
        token: &Arc<UnconnectedUnix>,
        connection: PacketStream,
    ) -> Result<i64, super::Pending> {
        let entry = match Self::connection_entry(self.opened.get_mut(&number), token) {
            Ok(entry) => entry,
            Err(error) => return Ok(error),
        };
        if token.shutdown.load(Relaxed) != 0 {
            return Err(super::Pending(
                "connect de socket após shutdown fora do perfil",
            ));
        }
        entry.content = Content::UnixPackets(Arc::new(connection));
        Ok(0)
    }

    pub(super) fn publish_packet_pair(
        &mut self,
        pair: [PacketStream; 2],
        flags: u32,
    ) -> Option<[i32; 2]> {
        self.publish_socket_pair(pair.map(|s| Content::UnixPackets(Arc::new(s))), flags)
    }

    pub(super) fn publish_stream_pair(
        &mut self,
        pair: [Endpoint; 2],
        flags: u32,
    ) -> Option<[i32; 2]> {
        self.publish_socket_pair(pair.map(|s| Content::UnixStream(Arc::new(s))), flags)
    }

    fn publish_socket_pair(&mut self, pair: [Content; 2], flags: u32) -> Option<[i32; 2]> {
        let mut publish = |socket| self.publish_socket(socket, flags);
        let [left, right] = pair;
        let first = publish(left)?;
        if let Some(second) = publish(right) {
            Some([first, second])
        } else {
            self.close(first);
            None
        }
    }

    pub(super) fn publish_stream(&mut self, end: Endpoint, flags: u32) -> Option<i32> {
        self.publish_socket(Content::UnixStream(Arc::new(end)), flags)
    }

    pub(super) fn publish_input_channel(&mut self, channel: PacketStream) -> Option<i32> {
        self.publish_socket(Content::UnixPackets(Arc::new(channel)), O_CLOEXEC | 0o4000)
    }

    fn publish_socket(&mut self, socket: Content, flags: u32) -> Option<i32> {
        let fd = self.next_fd()?;
        self.opened.insert(
            fd,
            Descriptor {
                content: socket,
                name: format!("socket:[{fd}]").into_bytes(),
                offset: 0,
                cloexec: flags & O_CLOEXEC != 0,
                status_flags: (flags & 0o4000) | 2,
            },
        );
        Some(fd)
    }

    /// A packet socket, and whether its calls wait.
    pub(super) fn unix_packets(&self, number: i32) -> Option<(Arc<PacketStream>, bool)> {
        let entry = self.opened.get(&number)?;
        match &entry.content {
            Content::UnixPackets(stream) => {
                Some((Arc::clone(stream), entry.status_flags & 0o4000 == 0))
            }
            _ => None,
        }
    }

    pub(super) fn connect_stream_endpoint(
        &mut self,
        number: i32,
        token: &Arc<UnconnectedUnix>,
        connection: Option<Endpoint>,
    ) -> Result<i64, super::Pending> {
        let entry = match Self::connection_entry(self.opened.get_mut(&number), token) {
            Ok(entry) => entry,
            Err(error) => return Ok(error),
        };
        if token.shutdown.load(Relaxed) != 0 {
            return Err(super::Pending(
                "connect de socket após shutdown fora do perfil",
            ));
        }
        let Some(connection) = connection.or_else(|| self.property_endpoint.take()) else {
            return Ok(-2);
        };
        entry.content = Content::UnixStream(Arc::new(connection));
        Ok(0)
    }

    /// A Unix socket that got a name to be found by.
    pub(super) fn become_server(
        &mut self,
        number: i32,
        token: &Arc<UnconnectedUnix>,
        server: inet::Socket,
    ) -> i64 {
        let entry = match Self::connection_entry(self.opened.get_mut(&number), token) {
            Ok(entry) => entry,
            Err(error) => return error,
        };
        entry.content = Content::Inet(Arc::new(server));
        0
    }

    pub(super) fn publish_observer(
        &mut self,
        observer: super::inotify::Observer,
        flags: u32,
    ) -> Option<i32> {
        let fd = self.next_fd()?;
        self.opened.insert(
            fd,
            Descriptor {
                content: Content::Observer(Arc::new(observer)),
                name: b"anon_inode:inotify".to_vec(),
                offset: 0,
                cloexec: flags & super::inotify::CLOEXEC != 0,
                status_flags: flags & super::inotify::NONBLOCK,
            },
        );
        Some(fd)
    }

    pub(super) fn observer(&self, fd: i32) -> Result<Arc<super::inotify::Observer>, i64> {
        match &self.opened.get(&fd).ok_or(-EBADF)?.content {
            Content::Observer(observer) => Ok(Arc::clone(observer)),
            _ => Err(-22),
        }
    }

    fn notify_file(&self, fd: &Descriptor, mask: u32) {
        if fd.status_flags & O_PATH != 0 {
            return;
        }
        if let Content::File(resource) = &fd.content
            && let Some(key) = resource.observed_inode
        {
            let mask = if resource
                .private_mode
                .is_some_and(|mode| mode & 0o170000 == 0o40000)
            {
                mask | super::inotify::ISDIR
            } else {
                mask
            };
            // Linux tells the directory first.
            if resource.in_volume() {
                self.volume_notify_name(&fd.name, resource, key, mask);
            } else if self
                .exports
                .get(&fd.name)
                .is_some_and(|current| current.observed_inode == Some(key))
            {
                self.notify_parent(&fd.name, mask, 0);
            }
            self.notify_observers(key, mask, &[], 0);
        }
    }

    fn notify_observers(&self, key: (u64, u64), mask: u32, name: &[u8], cookie: u32) {
        for instance in self.opened.values() {
            if let Content::Observer(observer) = &instance.content {
                observer.notify(key, mask, name, cookie);
            }
        }
    }

    pub(super) fn publish_timer(
        &mut self,
        timer: super::timerfd::Timer,
        flags: u32,
    ) -> Option<i32> {
        let fd = self.next_fd()?;
        self.opened.insert(
            fd,
            Descriptor {
                content: Content::Timer(Arc::new(timer)),
                name: b"anon_inode:[timerfd]".to_vec(),
                offset: 0,
                cloexec: flags & super::timerfd::CLOEXEC != 0,
                status_flags: 2 | (flags & !super::timerfd::CLOEXEC),
            },
        );
        Some(fd)
    }

    pub(super) fn timer(&self, number: i32) -> Option<Arc<super::timerfd::Timer>> {
        match &self.opened.get(&number)?.content {
            Content::Timer(timer) => Some(Arc::clone(timer)),
            _ => None,
        }
    }

    pub(super) fn publish_epoll(&mut self, epoll: super::epoll::Epoll, flags: u32) -> Option<i32> {
        let fd = self.next_fd()?;
        self.opened.insert(
            fd,
            Descriptor {
                content: Content::Epoll(Arc::new(epoll)),
                name: b"anon_inode:[eventpoll]".to_vec(),
                offset: 0,
                cloexec: flags & 0x80000 != 0,
                status_flags: 2,
            },
        );
        self.epoll_count += 1;
        Some(fd)
    }

    pub(super) fn epoll(&self, number: i32) -> Option<Arc<super::epoll::Epoll>> {
        match &self.opened.get(&number)?.content {
            Content::Epoll(epoll) => Some(Arc::clone(epoll)),
            _ => None,
        }
    }

    pub(super) fn open_stats_barrier(&mut self) -> i64 {
        let Some(domain) = self
            .binder_domain()
            .filter(|d| d.is_system_server() && !super::ip_available())
        else {
            return -97;
        };
        let mut writers = self
            .opened
            .values()
            .filter_map(|entry| match &entry.content {
                Content::NetworkConfig(h) if h.stats_writer() => Some(h.generation),
                _ => None,
            });
        let Some(g) = writers.next() else {
            return -13;
        };
        if writers.any(|generation| generation != g) {
            return -19;
        }
        self.publish_socket(Content::StatsBarrier(domain, g), O_CLOEXEC)
            .map(i64::from)
            .unwrap_or(-EMFILE)
    }

    pub(super) fn publish_network_config(
        &mut self,
        generation: u64,
        object: super::network_config::Object,
        flags: u64,
    ) -> i64 {
        let Some(read_only) = object.read_only(flags) else {
            return -22;
        };
        let Some(fd) = self.next_fd() else { return -24 };
        let handle = super::network_config::Handle::new(generation, object, read_only);
        self.opened.insert(
            fd,
            Descriptor {
                content: Content::NetworkConfig(Arc::new(handle)),
                name: b"anon_inode:[bpf-map]".to_vec(),
                offset: 0,
                cloexec: true,
                status_flags: if read_only { 0 } else { 2 },
            },
        );
        i64::from(fd)
    }

    pub(super) fn network_config(&self, fd: i32) -> Option<Arc<super::network_config::Handle>> {
        match &self.opened.get(&fd)?.content {
            Content::NetworkConfig(handle) => Some(Arc::clone(handle)),
            _ => None,
        }
    }

    pub(super) fn claim_network_writer(&self, handle: &Arc<super::network_config::Handle>) -> i64 {
        if handle.read_only() {
            return -EBADF;
        }
        for entry in self.opened.values() {
            if let Content::NetworkConfig(other) = &entry.content
                && !Arc::ptr_eq(other, handle)
                && other.id() == handle.id()
                && other.writable()
            {
                return -11;
            }
        }
        handle.claim();
        0
    }

    pub(super) fn publish_event_counter(
        &mut self,
        counter: super::eventfd::Counter,
        flags: u32,
    ) -> Option<i32> {
        let fd = self.next_fd()?;
        self.opened.insert(
            fd,
            Descriptor {
                content: Content::EventCounter(Arc::new(counter)),
                name: b"anon_inode:[eventfd]".to_vec(),
                offset: 0,
                cloexec: flags & super::eventfd::CLOEXEC != 0,
                status_flags: flags & super::eventfd::NONBLOCK | 2,
            },
        );
        Some(fd)
    }

    pub(super) fn event_counter(&self, number: i32) -> Option<Arc<super::eventfd::Counter>> {
        match &self.opened.get(&number)?.content {
            Content::EventCounter(file) => Some(Arc::clone(file)),
            _ => None,
        }
    }

    pub(super) fn nonblocking(&self, number: i32) -> bool {
        self.opened
            .get(&number)
            .is_some_and(|d| d.status_flags & super::eventfd::NONBLOCK != 0)
    }

    pub(super) fn selinux_access(
        &self,
        number: i32,
    ) -> Option<Arc<Mutex<super::binder_policy::Access>>> {
        match &self.opened.get(&number)?.content {
            Content::SelinuxAccess(file) => Some(Arc::clone(file)),
            _ => None,
        }
    }

    pub(super) fn creation_label_owner(&self, number: i32) -> Option<i64> {
        match self.opened.get(&number)?.content {
            Content::CreationLabel(owner) => Some(owner),
            _ => None,
        }
    }

    pub(super) fn grant_shared_memory(&mut self, path: Vec<u8>) -> std::io::Result<()> {
        if self.shared_memory.is_some() {
            return Err(std::io::ErrorKind::AlreadyExists.into());
        }
        self.shared_memory = Some(path);
        Ok(())
    }

    fn open_shared_memory(&mut self, flags: u32) -> Result<i64, super::Pending> {
        const O_RDWR: u32 = 2;
        if flags & !O_LARGEFILE != O_RDWR | O_CLOEXEC {
            return Err(super::Pending("openat de ashmem fora do perfil"));
        }
        Ok(self
            .publish_region(super::ashmem::Region::new(), O_RDWR)
            .map(i64::from)
            .unwrap_or(-EMFILE))
    }
    pub(super) fn publish_region(
        &mut self,
        region: super::ashmem::Region,
        access: u32,
    ) -> Option<i32> {
        let number = self.next_fd()?;
        self.opened.insert(
            number,
            Descriptor {
                content: Content::SharedMemory(Arc::new(region)),
                name: self.shared_memory.clone().unwrap_or_default(),
                offset: 0,
                cloexec: true,
                status_flags: access | O_LARGEFILE,
            },
        );
        Some(number)
    }

    /// The region of an open descriptor, if it has one.
    pub(super) fn shared_memory(&self, fd: i32) -> Option<Option<Arc<super::ashmem::Region>>> {
        Some(match &self.opened.get(&fd)?.content {
            Content::SharedMemory(region) => Some(Arc::clone(region)),
            _ => None,
        })
    }

    pub(super) fn admits_binder_path(&self, path: &[u8]) -> bool {
        self.binder_admitted
            && (path == binder::DEVICE
                || (path == binder::HW_DEVICE
                    && self
                        .binder_domain
                        .as_ref()
                        .is_some_and(|domain| domain.is_system_server())))
    }

    fn open_binder(&mut self, path: &[u8], flags: u32) -> Result<i64, super::Pending> {
        const O_RDWR: u32 = 2;
        if flags != (O_RDWR | O_CLOEXEC) {
            return Err(super::Pending("openat de Binder fora do perfil"));
        }
        let Some(number) = self.next_fd() else {
            return Ok(-EMFILE);
        };
        // Local HwNoService parcels need a ProcessState but no remote broker.
        let hardware = path == binder::HW_DEVICE;
        let readiness = if !hardware && self.binder_domain.is_some() {
            match super::eventfd::Counter::empty() {
                Ok(counter) => Some(Arc::new(counter)),
                Err(_) => return Err(super::Pending("canal de eventos Binder indisponível")),
            }
        } else {
            None
        };
        self.opened.insert(
            number,
            Descriptor {
                content: Content::Binder(
                    Arc::new(Mutex::new(if hardware {
                        binder::OpenFile::hardware()
                    } else {
                        binder::OpenFile::default()
                    })),
                    readiness,
                ),
                name: path.to_vec(),
                offset: 0,
                cloexec: true,
                status_flags: O_RDWR | O_LARGEFILE,
            },
        );
        Ok(i64::from(number))
    }

    pub(super) fn open(&mut self, path: &[u8], flags: u32) -> Result<i64, super::Pending> {
        if self.admits_binder_path(path) {
            return self.open_binder(path, flags);
        }
        if self.binder_domain.is_some() && path == super::binder_policy::ACCESS {
            if flags != (2 | O_CLOEXEC) {
                return Ok(-EACCES);
            }
            let Some(number) = self.next_fd() else {
                return Ok(-EMFILE);
            };
            self.opened.insert(
                number,
                Descriptor {
                    content: Content::SelinuxAccess(Arc::new(Mutex::new(
                        super::binder_policy::Access::default(),
                    ))),
                    name: path.to_vec(),
                    offset: 0,
                    cloexec: true,
                    status_flags: 2 | O_LARGEFILE,
                },
            );
            return Ok(i64::from(number));
        }
        if self.binder_domain.is_some() && path == super::creation_label::PATH {
            if flags & !O_LARGEFILE != 2 | O_CLOEXEC {
                return Err(super::Pending("openat de attr/fscreate fora do perfil"));
            }
            let owner = super::threads::tid()?;
            let Some(number) = self.next_fd() else {
                return Ok(-EMFILE);
            };
            self.opened.insert(
                number,
                Descriptor {
                    content: Content::CreationLabel(owner),
                    name: path.to_vec(),
                    offset: 0,
                    cloexec: true,
                    status_flags: 2 | O_LARGEFILE,
                },
            );
            return Ok(i64::from(number));
        }
        if self.shared_memory.as_deref() == Some(path) {
            return self.open_shared_memory(flags);
        }
        if let Some(domain) = self.binder_domain.as_ref()
            && super::binder_policy::self_context_path(path)
        {
            let mut context = domain.security_context().as_bytes().to_vec();
            context.push(0);
            return self.open_inner(path, flags, Some(Content::SelinuxContext(context)));
        }
        let path = if self.binder_domain.is_some() {
            match path {
                b"/sys/fs/selinux/class/service_manager/perms/." => {
                    super::binder_policy::PERMISSIONS
                }
                b"/sys/fs/selinux/class/service_manager/perms/.." => {
                    b"/sys/fs/selinux/class/service_manager"
                }
                _ => path,
            }
        } else {
            path
        };
        let device = CharacterDevice::at(path).map(Content::CharacterDevice);
        self.open_inner(path, flags, device)
    }

    pub(super) fn open_proc(
        &mut self,
        node: super::procfs::Node,
        flags: u32,
    ) -> Result<i64, super::Pending> {
        self.open_inner(&node.path(), flags, Some(Content::Proc(node, None)))
    }

    /// The code of a library that the host took from the verified APK of a
    /// visible app, for this process only.
    fn admit_neighbor_library(
        &mut self,
        path: &[u8],
        file: &File,
        late: &[u8; 24],
    ) -> std::io::Result<()> {
        use crate::platforms::thread_pointer::{CodeSegment, admit_neighbor_code};
        let mut fields = late.chunks_exact(8).map(|word| {
            usize::try_from(u64::from_le_bytes(word.try_into().expect("8 bytes")))
        });
        let mut next = || fields.next().expect("three fields").map_err(std::io::Error::other);
        let late = CodeSegment {
            offset: next()?,
            size: next()?,
            data: next()?,
        };
        let late = (late.size != 0).then_some(late);
        admit_neighbor_code(super::neighbor_image(file, late)?)?;
        if let Some(late) = late {
            self.late_code.insert(path.to_vec(), late);
        }
        Ok(())
    }

    pub(super) fn publish_late_code(&mut self, path: &[u8], digest: &str) {
        if let Some(late) = crate::platforms::thread_pointer::late_code(digest) {
            self.late_code.insert(path.to_vec(), late);
        }
    }

    /// Requests a verified, read-only visible neighbor `base.apk`, or one of
    /// its libraries for this ABI, from the
    /// supervisor on demand. Denied paths are negatively cached (capped at 64).
    pub(super) fn fetch_neighbor_code(&mut self, path: &[u8]) -> Option<FileResource> {
        use std::io::Write;
        if let Some(existing) = self.exports.get(path) {
            return Some(existing.clone());
        }
        use NeighborNode as Node;
        let Some(node) = Node::of(path) else {
            return None;
        };
        if path.len() > 512
            || path.contains(&0)
            || self.neighbor_denied.contains(path)
        {
            return None;
        }
        let channel = self.neighbor_code.clone()?;
        let received = {
            let mut stream = channel.lock().unwrap_or_else(|e| e.into_inner());
            let len = (path.len() as u16).to_le_bytes();
            if stream.write_all(&len).is_err() || stream.write_all(path).is_err() {
                return None;
            }
            let mut tag = [0u8; 1];
            // Where a library built for 4 KiB has its late page, or zeros.
            let mut late = [0u8; 24];
            if stream.read_exact(&mut tag).is_err()
                || tag[0] != 1
                || node == Node::Library && stream.read_exact(&mut late).is_err()
            {
                None
            } else {
                use crate::platforms::unix_rights::{receive_marked_descriptor, receive_marked_file};
                match node {
                    Node::Directory => receive_marked_descriptor(stream.as_fd()).ok().filter(|f| {
                        f.metadata().is_ok_and(|meta| meta.is_dir())
                    }),
                    _ => receive_marked_file(stream.as_fd()).ok(),
                }
                .map(|file| (file, late))
            }
        };
        let received = received.filter(|(file, late)| {
            node != Node::Library
                || (self.admit_neighbor_library(path, file, late))
                    .inspect_err(|e| eprintln!("neighbor library: {e}"))
                    .is_ok()
        });
        let Some((file, _)) = received else {
            if self.neighbor_denied.len() < 64 {
                self.neighbor_denied.insert(path.to_vec());
            }
            return None;
        };
        let resource = FileResource {
            file: Arc::new(file),
            owner: Some((1000, 1000)),
            system_mode: Some(match node {
                Node::Package => 0o100644,
                Node::Directory => 0o040755,
                Node::Library => 0o100755,
            }),
            private_mode: None,
            transferable: false,
            sealed: None,
            volume: None,
            observed_inode: None,
        };
        if let Some(fs_stat) = self
            .filesystems
            .iter()
            .find(|(k, _)| k.starts_with(b"/data/app/~~") && k.ends_with(b"/base.apk"))
            .map(|(_, v)| *v)
        {
            self.filesystems.insert(path.to_vec(), fs_stat);
        }
        self.exports.insert(path.to_vec(), resource.clone());
        Some(resource)
    }

    fn open_inner(
        &mut self,
        path: &[u8],
        flags: u32,
        virtual_file: Option<Content>,
    ) -> Result<i64, super::Pending> {
        let started = super::scan_io::visual::start_open();
        const SUPPORTED: u32 =
            O_CLOEXEC | O_LARGEFILE | O_NOFOLLOW | O_PATH | O_DIRECTORY | O_NONBLOCK;
        let null = matches!(
            virtual_file,
            Some(Content::CharacterDevice(CharacterDevice::Null))
        );
        // The node is there for all, so creating or cutting it changes nothing.
        const O_CREAT_NOCTTY_TRUNC_APPEND: u32 = 0o100 | 0o400 | 0o1000 | 0o2000;
        let (access, flags) = if null && flags & O_PATH == 0 {
            (flags & 3, flags & !(3 | O_CREAT_NOCTTY_TRUNC_APPEND))
        } else {
            (0, flags)
        };
        if flags & 3 == 1 || flags & 3 == 2 {
            return Ok(-EACCES);
        }
        if flags & !SUPPORTED != 0 {
            return Err(super::Pending("openat: flags fora do perfil"));
        }
        if flags & O_NOFOLLOW != 0 && self.aliases.contains_key(path) {
            return if flags & O_PATH != 0 {
                Err(super::Pending("O_PATH para link sem seguir o alvo"))
            } else {
                Ok(-40)
            };
        }
        // A slash at the end follows a link and asks for a directory.
        let (path, flags) = match path.strip_suffix(b"/") {
            Some(directory) if !directory.is_empty() => (directory, flags | O_DIRECTORY),
            _ => (path, flags),
        };
        let canonical = self.aliases.get(path).map_or(path, Vec::as_slice);
        if self.unverified.contains_key(canonical) {
            return Ok(-5); // EIO
        }
        let name = canonical.to_vec();
        let content = if let Some(content) = virtual_file {
            content
        } else if let Some(file) = self.exports.get(&name) {
            let mut resource = file.clone();
            if flags & O_PATH == 0
                && name.as_slice() == private_directory::SYSTEM
                && let Err(errno) = self.bind_system_sync(&mut resource)
            {
                return Ok(errno);
            }
            Content::File(resource)
        } else if flags & 3 == 0
            && let Some(resource) = self.fetch_neighbor_code(&name)
        {
            Content::File(resource)
        } else {
            return Ok(-NO_ENTRY);
        };
        if flags & O_DIRECTORY != 0 {
            match &content {
                Content::File(file)
                    if file
                        .file
                        .metadata()
                        .map_err(|_| super::Pending("metadados do diretório indisponíveis"))?
                        .is_dir() => {}
                _ => return Ok(-20),
            }
        }
        // 0–2 são reservados às streams do processo de prova.
        let Some(number) = self.next_fd() else {
            return Ok(-EMFILE);
        };
        self.opened.insert(
            number,
            Descriptor {
                content,
                name,
                offset: 0,
                cloexec: flags & O_CLOEXEC != 0,
                status_flags: if flags & O_PATH != 0 {
                    flags & (O_PATH | O_DIRECTORY | O_NOFOLLOW)
                } else {
                    O_LARGEFILE | access | (flags & (O_NOFOLLOW | O_DIRECTORY | O_NONBLOCK))
                },
            },
        );
        if flags & O_PATH == 0
            && let Some(started) = started
        {
            super::scan_io::visual::opened(&self.opened[&number].name, started);
        }
        self.notify_file(&self.opened[&number], super::inotify::OPEN);
        Ok(i64::from(number))
    }

    fn next_fd(&self) -> Option<i32> {
        self.next_fd_from(3)
    }

    fn next_fd_from(&self, mut number: i32) -> Option<i32> {
        for (&used, _) in self.opened.range(number..) {
            if used != number {
                break;
            }
            number = number.checked_add(1)?;
        }
        (number < OPEN_FILES).then_some(number)
    }

    pub(super) fn publish_unix_stream(&mut self, stream: Endpoint) -> std::io::Result<i32> {
        let number = self
            .next_fd()
            .ok_or_else(|| std::io::Error::other("descritores convidados esgotados"))?;
        self.opened.insert(
            number,
            Descriptor {
                content: Content::UnixStream(Arc::new(stream)),
                name: format!("socket:[{number}]").into_bytes(),
                offset: 0,
                cloexec: true,
                status_flags: 0o4000 | 2, // O_NONBLOCK | O_RDWR
            },
        );
        Ok(number)
    }

    pub(super) fn publish_inet(&mut self, socket: inet::Socket, flags: u32) -> Option<i32> {
        self.publish_socket(Content::Inet(Arc::new(socket)), flags)
    }

    /// An IP socket, and whether its calls wait.
    pub(super) fn inet(&self, number: i32) -> Option<(Arc<inet::Socket>, bool)> {
        let entry = self.opened.get(&number)?;
        match &entry.content {
            Content::Inet(socket) => Some((Arc::clone(socket), entry.status_flags & 0o4000 == 0)),
            _ => None,
        }
    }

    pub(super) fn unix_stream(&self, number: i32) -> Option<Arc<Endpoint>> {
        match &self.opened.get(&number)?.content {
            Content::UnixStream(stream) => Some(Arc::clone(stream)),
            _ => None,
        }
    }

    pub(super) fn publish_unix_listener(&mut self, listener: Listener) -> std::io::Result<i32> {
        let number = self
            .next_fd()
            .ok_or_else(|| std::io::Error::other("descritores convidados esgotados"))?;
        self.opened.insert(
            number,
            Descriptor {
                content: Content::UnixListener(Arc::new(listener)),
                name: format!("socket:[{number}]").into_bytes(),
                offset: 0,
                cloexec: true,
                status_flags: 0o4000 | 2,
            },
        );
        Ok(number)
    }

    pub(super) fn unix_listener(&self, number: i32) -> Option<Arc<Listener>> {
        match &self.opened.get(&number)?.content {
            Content::UnixListener(listener) => Some(Arc::clone(listener)),
            _ => None,
        }
    }

    pub(super) fn transferable_file(&self, number: i32) -> Option<Arc<File>> {
        self.resource(number)
            .filter(|file| file.transferable)
            .map(|file| Arc::clone(&file.file))
    }

    pub(super) fn grant_binder_file(&mut self, file: File) -> std::io::Result<i32> {
        if self.binder_file.is_some() || !crate::platforms::unix_rights::read_only_regular(&file)? {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        let number = self
            .publish_transferred(vec![file], true)
            .and_then(|fds| fds.first().copied())
            .ok_or_else(|| std::io::Error::other("descritores convidados esgotados"))?;
        // Track authority without keeping the file alive after the last
        // descriptor and outstanding Binder parcel release it.
        self.binder_file = self.transferable_file(number).as_ref().map(Arc::downgrade);
        Ok(number)
    }

    pub(super) fn binder_file(&self, number: i32) -> Option<Arc<File>> {
        let file = self.transferable_file(number)?;
        self.binder_file
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
            .filter(|grant| Arc::ptr_eq(grant, &file))?;
        Some(file)
    }

    pub(super) fn publish_transferred(
        &mut self,
        files: Vec<File>,
        cloexec: bool,
    ) -> Option<Vec<i32>> {
        let mut result = Vec::with_capacity(files.len());
        // While this batch holds the table exclusively, every lower slot
        // is occupied. A failed batch closes its own entries before return.
        // The next independent allocation starts again at 3.
        let mut first = 3;
        for file in files {
            let Some(fd) = self.next_fd_from(first) else {
                for fd in result {
                    self.close(fd);
                }
                return None;
            };
            self.opened.insert(
                fd,
                Descriptor {
                    content: Content::File(FileResource {
                        file: Arc::new(file),
                        owner: None,
                        observed_inode: None,
                        system_mode: None,
                        private_mode: None,
                        sealed: None,
                        transferable: true,
                        volume: None,
                    }),
                    name: format!("fd:[{fd}]").into_bytes(),
                    offset: 0,
                    cloexec,
                    status_flags: O_LARGEFILE,
                },
            );
            result.push(fd);
            first = fd + 1;
        }
        Some(result)
    }

    /// A file of the host that the user chose. The guest sees the access of
    /// that open, which the kernel of the host enforces as well, or writing
    /// alone.
    pub(super) fn publish_document(
        &mut self,
        file: File,
        write_only: bool,
    ) -> std::io::Result<Option<i32>> {
        let flags = crate::platforms::fd_events::status_flags(file.as_fd())?;
        let fd = self
            .publish_transferred(vec![file], true)
            .and_then(|fds| fds.first().copied());
        if let Some(entry) = fd.and_then(|fd| self.opened.get_mut(&fd)) {
            const O_APPEND: u32 = 0o2000;
            entry.status_flags |= if write_only { 1 } else { flags.access };
            if flags.append {
                entry.status_flags |= O_APPEND;
            }
        }
        Ok(fd)
    }

    /// A regular file of the app's own data, when neither the guest nor the
    /// host opened it for writing.
    pub(super) fn private_reader(&self, number: i32) -> Option<Arc<File>> {
        let entry = self.opened.get(&number)?;
        // O_PATH also has zero access bits. The host may keep a readable
        // file for metadata, but that must not authorize a Binder reader.
        if entry.status_flags & (O_PATH | 3) != 0 {
            return None;
        }
        let Content::File(resource) = &entry.content else {
            return None;
        };
        (resource.private_regular()
            && !resource.is_sealed()
            && crate::platforms::unix_rights::read_only_regular(&resource.file).ok()?)
        .then(|| Arc::clone(&resource.file))
    }

    /// What the app may give to another one: the end of a pipe, or a regular
    /// file that the host opened with the same access as the guest. One of the
    /// system image that every app may read, as a font, is the same for both.
    pub(super) fn shareable(&self, number: i32) -> Option<Arc<File>> {
        use std::io::{Seek, SeekFrom};
        let entry = self.opened.get(&number)?;
        let access = entry.status_flags & 3;
        let file = match &entry.content {
            Content::Pipe(end, None) => File::from(end.try_clone().ok()?),
            Content::File(resource) if !resource.is_sealed() => {
                let native_cursor = resource.transferable || resource.private_regular();
                if entry.status_flags & O_PATH != 0
                    || !(native_cursor
                        || resource.in_volume()
                        || access == 0 && resource.public_in_system())
                {
                    return None;
                }
                let host = crate::platforms::fd_events::status_flags(resource.file.as_fd()).ok()?;
                if host.access != access || !resource.file.metadata().ok()?.is_file() {
                    return None;
                }
                // try_clone shares the open file description. Seeking a
                // native cursor would also rewind the sender. Only virtual
                // exports need their guest offset projected onto the file.
                let mut file = resource.file.try_clone().ok()?;
                if !native_cursor {
                    file.seek(SeekFrom::Start(entry.offset)).ok()?;
                }
                file
            }
            _ => return None,
        };
        Some(Arc::new(file))
    }

    /// Static refusal class when [`Self::shareable`] rejects a descriptor.
    pub(super) fn shareable_refusal(&self, number: i32) -> &'static str {
        let Some(entry) = self.opened.get(&number) else {
            return "missing";
        };
        let access = entry.status_flags & 3;
        match &entry.content {
            Content::Pipe(_, Some(_)) => "pipe_wake",
            Content::Pipe(_, None) => "pipe_clone",
            Content::File(resource) if resource.is_sealed() => "sealed",
            Content::File(resource)
                if resource.transferable
                    || resource.private_regular()
                    || resource.in_volume()
                    || access == 0 && resource.public_in_system() =>
            {
                if entry.status_flags & O_PATH != 0 {
                    "o_path"
                } else if !resource.file.metadata().is_ok_and(|m| m.is_file()) {
                    "non_regular"
                } else if crate::platforms::fd_events::status_flags(resource.file.as_fd())
                    .map(|f| f.access)
                    .ok()
                    != Some(access)
                {
                    "access_mismatch"
                } else {
                    "file_clone"
                }
            }
            Content::File(resource) if resource.system_mode.is_some() => "system_file",
            Content::File(_) => "export_file",
            Content::SharedMemory(_) => "ashmem",
            Content::Inet(_) => "inet",
            Content::UnixStream(_) | Content::UnixPackets(_) | Content::UnixListener(_) => "unix",
            Content::Binder(_, _) => "binder",
            Content::Proc(_, _) => "proc",
            Content::CharacterDevice(_) => "chardev",
            _ => "other",
        }
    }

    /// The other side of `shareable`.
    pub(super) fn publish_shared(&mut self, file: File) -> std::io::Result<Option<i32>> {
        use std::{io::Seek, os::unix::fs::FileTypeExt};
        if file.metadata()?.file_type().is_fifo() {
            let flags = crate::platforms::fd_events::status_flags(file.as_fd())?;
            let blocking = if flags.nonblocking {
                super::fd_events::O_NONBLOCK
            } else {
                0
            };
            return Ok(self.publish_pipe_end(file.into(), O_CLOEXEC | blocking, flags.access));
        }
        let offset = (&file).stream_position()?;
        let number = self.publish_document(file, false)?;
        if let Some(entry) = number.and_then(|number| self.opened.get_mut(&number)) {
            entry.offset = offset;
        }
        Ok(number)
    }

    /// Whether `number` is a document open for writing.
    pub(super) fn writable_document(&self, number: i32) -> Option<Arc<File>> {
        let entry = self.opened.get(&number)?;
        let Content::File(file) = &entry.content else {
            return None;
        };
        (entry.status_flags & 3 != 0 && file.transferable).then(|| Arc::clone(&file.file))
    }

    pub(super) fn publish_pipe(
        &mut self,
        [reader, writer]: [OwnedFd; 2],
        flags: u32,
    ) -> Option<[i32; 2]> {
        let wake = self.eventhub_power.then(|| {
            Arc::new(super::eventhub_wake::Queue::new(
                flags & super::fd_events::O_NONBLOCK != 0,
            ))
        });
        let read_fd = self.publish_event_pipe_end(reader, flags, 0, wake.clone())?;
        let Some(write_fd) = self.publish_event_pipe_end(writer, flags, 1, wake) else {
            self.close(read_fd);
            return None;
        };
        Some([read_fd, write_fd])
    }

    pub(super) fn publish_pipe_end(
        &mut self,
        end: OwnedFd,
        flags: u32,
        access: u32,
    ) -> Option<i32> {
        self.publish_event_pipe_end(end, flags, access, None)
    }

    fn publish_event_pipe_end(
        &mut self,
        end: OwnedFd,
        flags: u32,
        access: u32,
        wake: Option<Arc<super::eventhub_wake::Queue>>,
    ) -> Option<i32> {
        let number = self.next_fd()?;
        self.opened.insert(
            number,
            Descriptor {
                content: Content::Pipe(Arc::new(end), wake),
                name: format!("pipe:[{number}]").into_bytes(),
                offset: 0,
                cloexec: flags & O_CLOEXEC != 0,
                status_flags: (flags & 0o4000) | access,
            },
        );
        Some(number)
    }

    pub(super) fn pipe_end(&self, number: i32) -> Option<(Arc<OwnedFd>, u32)> {
        let descriptor = self.opened.get(&number)?;
        let Content::Pipe(pipe, _) = &descriptor.content else {
            return None;
        };
        Some((Arc::clone(pipe), descriptor.status_flags & 3))
    }

    pub(super) fn pipe_wake(&self, number: i32) -> Option<Arc<super::eventhub_wake::Queue>> {
        let Content::Pipe(_, wake) = &self.opened.get(&number)?.content else {
            return None;
        };
        wake.clone()
    }

    /// A regular file or a directory, which `poll` always finds ready.
    pub(super) fn is_file(&self, number: i32) -> bool {
        (self.opened.get(&number)).is_some_and(|entry| matches!(entry.content, Content::File(_)))
    }

    pub(super) fn pollable(&self, number: i32) -> Result<Option<PollDescriptor>, super::Pending> {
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
                None => Err(super::Pending("espera em socket IP sem destino")),
            },
            Content::UnixListener(listener) => {
                Ok(Some(PollDescriptor::UnixListener(Arc::clone(listener))))
            }
            Content::Pipe(pipe, _) if entry.status_flags & 3 == 0 => {
                Ok(Some(PollDescriptor::Pipe(Arc::clone(pipe))))
            }
            _ => Err(super::Pending(
                "poll: descritor fora do perfil de socket ou leitor de pipe",
            )),
        }
    }

    /// Path of `name` below an open directory. Access is decided later, by the
    /// same rules as for the absolute path. The descriptor keeps the name it
    /// was opened with, so a directory moved meanwhile no longer resolves.
    pub(super) fn directory_child(
        &self,
        number: i32,
        name: &[u8],
    ) -> Result<Result<Vec<u8>, i64>, super::Pending> {
        let Some(descriptor) = self.opened.get(&number) else {
            return Ok(Err(-super::errno::EBADF));
        };
        let directory = match &descriptor.content {
            Content::File(resource) => resource
                .file
                .metadata()
                .map_err(|_| super::Pending("directory metadata unavailable"))?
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
                    return Err(super::Pending("parent component below a directory"));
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
    pub(super) fn in_apk_stage(&self, number: i32) -> bool {
        self.opened
            .get(&number)
            .is_some_and(|descriptor| descriptor.name.starts_with(b"/data/app/"))
    }

    pub(super) fn resource(&self, number: i32) -> Option<&FileResource> {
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

    pub(super) fn readable(&self, number: i32) -> bool {
        self.opened
            .get(&number)
            .is_some_and(|d| d.status_flags & O_PATH == 0)
    }

    pub(super) fn materialize(
        &mut self,
        number: i32,
        render: impl FnOnce(super::procfs::Node) -> Result<Vec<u8>, super::Pending>,
    ) -> Result<(), super::Pending> {
        if let Some(d) = self.opened.get_mut(&number)
            && let Content::Proc(node, data @ None) = &mut d.content
        {
            *data = Some(render(*node)?);
        }
        Ok(())
    }

    pub(super) fn character_device(&self, number: i32) -> Option<CharacterDevice> {
        match &self.opened.get(&number)?.content {
            Content::CharacterDevice(device) => Some(*device),
            _ => None,
        }
    }

    pub(super) fn proc_node(&self, number: i32) -> Option<super::procfs::Node> {
        match &self.opened.get(&number)?.content {
            Content::Proc(node, _) => Some(*node),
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
            | Content::File(..)
            | Content::UnixStream(..)
            | Content::UnixPackets(..)
            | Content::Inet(..)
            | Content::UnixListener(..)
            | Content::Pipe(..) => None,
        }
    }

    pub(super) fn resolve_io(&self, number: i32) -> Option<Arc<File>> {
        let entry = self.opened.get(&number)?;
        let Content::File(file) = &entry.content else {
            return None;
        };
        Self::io_file(file, entry.status_flags)
    }

    // Shared by ordinary I/O and the ordinary mapping branch. Binder, ashmem,
    // APK snapshots and private storage retain their own admission rules.
    fn io_file(file: &FileResource, flags: u32) -> Option<Arc<File>> {
        (flags & O_PATH == 0).then(|| Arc::clone(&file.file))
    }

    pub(super) fn mapping_source(&self, number: i32) -> Option<super::memory::MappingSource> {
        let descriptor = self.opened.get(&number)?;
        if let Content::Binder(binder, _) = &descriptor.content {
            return Some(super::memory::MappingSource::Binder(Arc::clone(binder)));
        }
        if let Content::SharedMemory(region) = &descriptor.content {
            return Some(super::memory::MappingSource::SharedMemory(Arc::clone(
                region,
            )));
        }
        let Content::File(resource) = &descriptor.content else {
            return None;
        };
        if descriptor.name.starts_with(b"/data/app/")
            && descriptor.name.ends_with(b".apk")
            && resource.in_volume()
        {
            return Some(super::memory::MappingSource::ApkSnapshot(
                self.apk_snapshot(number),
            ));
        }
        if resource.private_mode.is_some() {
            let source = self.recovery_mapping(number);
            if source.is_none()
                && std::env::var_os("AETHER_TEST_ACTIVATION_TRACE").is_some()
                && let Some(path) = descriptor
                    .name
                    .strip_prefix(b"/data/system_ce/0/appsearch/icing/")
            {
                eprintln!(
                    "recovery-index: mapping unavailable for {:?}",
                    String::from_utf8_lossy(path)
                );
            }
            return source.or_else(|| self.data_mapping(number));
        }
        let file = Self::io_file(resource, descriptor.status_flags)?;
        Some(super::memory::MappingSource::File(
            super::memory::FileMapping {
                file,
                relro: self.relro.get(&descriptor.name).cloned(),
                late: self.late_code.get(&descriptor.name).copied(),
                name: Arc::from(descriptor.name.as_slice()),
            },
        ))
    }

    pub(super) fn set_fd_flags(&mut self, fd: i32, flags: u64) -> i64 {
        let Some(entry) = self.opened.get_mut(&fd) else {
            return -EBADF;
        };
        entry.cloexec = flags & 1 != 0;
        0
    }

    pub(super) fn fcntl(&self, fd: i32, cmd: u32) -> Result<i64, super::Pending> {
        let Some(entry) = self.opened.get(&fd) else {
            return Ok(-EBADF);
        };
        match cmd {
            1 => Ok(i64::from(entry.cloexec)),      // F_GETFD
            3 => Ok(i64::from(entry.status_flags)), // F_GETFL
            _ => Err(super::Pending("fcntl: comando fora do perfil")),
        }
    }

    pub(super) fn set_status_flags(&mut self, fd: i32, flags: u64) -> Result<i64, super::Pending> {
        let Some(entry) = self.opened.get_mut(&fd) else {
            return Ok(-EBADF);
        };
        if let Content::Pipe(pipe, wake) = &entry.content
            && flags & !(3 | u64::from(super::fd_events::O_NONBLOCK)) == 0
        {
            let nonblocking = flags as u32 & super::fd_events::O_NONBLOCK;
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
                return Err(super::Pending(
                    "fcntl: modo não bloqueante do pipe indisponível",
                ));
            }
            entry.status_flags = entry.status_flags & !super::fd_events::O_NONBLOCK | nonblocking;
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
            return Err(super::Pending("F_SETFL muda o modo de escrita do arquivo"));
        }
        if matches!(entry.content, Content::Observer(..))
            && flags & !(3 | u64::from(super::inotify::NONBLOCK)) == 0
        {
            entry.status_flags = flags as u32 & super::inotify::NONBLOCK;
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
        Err(super::Pending(
            "F_SETFL fora do perfil de socket não bloqueante",
        ))
    }

    pub(super) fn unlink(&mut self, number: i32) -> Option<Descriptor> {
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
                super::inotify::CLOSE_WRITE
            } else {
                super::inotify::CLOSE_NOWRITE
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
    pub(super) fn close(&mut self, number: i32) -> i64 {
        if self.unlink(number).is_some() {
            0
        } else {
            -EBADF
        }
    }

    pub(super) fn available(&self, number: i32) -> Result<Result<i32, i64>, super::Pending> {
        let Some(entry) = self
            .opened
            .get(&number)
            .filter(|d| d.status_flags & O_PATH == 0)
        else {
            return Ok(Err(-EBADF));
        };
        let size = match &entry.content {
            Content::Observer(observer) => return Ok(Ok(observer.available())),
            Content::Proc(..) => 0,
            Content::StatsBarrier(..)
            | Content::Uevent(_)
            | Content::UnconnectedUnix(_)
            | Content::SharedMemory(..)
            | Content::Timer(..)
            | Content::Epoll(..)
            | Content::EventCounter(..)
            | Content::SelinuxContext(..)
            | Content::CreationLabel(..)
            | Content::NetworkConfig(..)
            | Content::SelinuxAccess(..)
            | Content::Binder(..)
            | Content::CharacterDevice(..) => {
                return Ok(Err(-25));
            } // ENOTTY
            Content::Inet(socket) => {
                let count = socket.host().map_or(Ok(0), |host| {
                    crate::platforms::inet::available(host.as_fd())
                });
                return Ok(count.map_err(|error| -super::errno::of(&error)));
            }
            Content::UnixStream(..)
            | Content::UnixPackets(..)
            | Content::UnixListener(..)
            | Content::Pipe(..) => {
                return Err(super::Pending("FIONREAD de socket ou pipe fora do perfil"));
            }
            Content::File(file) => {
                let stat = file
                    .file
                    .metadata()
                    .map_err(|_| super::Pending("FIONREAD: metadados indisponíveis"))?;
                if !stat.is_file() {
                    return Ok(Err(-25)); // ENOTTY
                }
                stat.len()
            }
        };
        // Linux escreve a diferença no tipo int, inclusive quando f_pos > i_size.
        let offset = match &entry.content {
            Content::File(file) if file.transferable || file.private_regular() => (&*file.file)
                .stream_position()
                .map_err(|_| super::Pending("posição do descritor transferido indisponível"))?,
            _ => entry.offset,
        };
        Ok(Ok(size.wrapping_sub(offset) as i32))
    }

    pub(super) fn seek(
        &mut self,
        number: i32,
        offset: i64,
        how: u32,
    ) -> Result<i64, super::Pending> {
        if how == 0
            && offset == 0
            && let Some(start) = self.volume_rewind(number)
        {
            return Ok(start);
        }
        let Some(entry) = self
            .opened
            .get_mut(&number)
            .filter(|d| d.status_flags & O_PATH == 0)
        else {
            return Ok(-EBADF);
        };
        if let Content::File(file) = &entry.content
            && (file.transferable || file.private_regular())
        {
            let origin = match how {
                0 if offset >= 0 => SeekFrom::Start(offset as u64),
                1 => SeekFrom::Current(offset),
                2 => SeekFrom::End(offset),
                _ => return Ok(-22),
            };
            return match (&*file.file).seek(origin) {
                Ok(at) => Ok(at as i64),
                Err(error) if error.kind() == std::io::ErrorKind::InvalidInput => Ok(-22),
                Err(_) => Err(super::Pending("lseek de descritor transferido recusado")),
            };
        }
        let end = match &entry.content {
            Content::StatsBarrier(..)
            | Content::Uevent(_)
            | Content::UnconnectedUnix(_)
            | Content::SharedMemory(..)
            | Content::Observer(..)
            | Content::Timer(..)
            | Content::Epoll(..)
            | Content::EventCounter(..) => {
                return Err(super::Pending("lseek de eventfd fora do perfil"));
            }
            Content::SelinuxContext(..)
            | Content::CreationLabel(..)
            | Content::NetworkConfig(..)
            | Content::SelinuxAccess(..)
            | Content::Binder(..) => {
                return Err(super::Pending("lseek em Binder fora do perfil"));
            }
            Content::CharacterDevice(CharacterDevice::Entropy) => {
                return Err(super::Pending("lseek em dispositivo de entropia"));
            }
            Content::CharacterDevice(CharacterDevice::Null) => return Ok(0),
            Content::UnixStream(..)
            | Content::UnixPackets(..)
            | Content::Inet(..)
            | Content::UnixListener(..)
            | Content::Pipe(..) => {
                return Ok(-29);
            } // ESPIPE
            Content::File(file) => {
                let stat = file
                    .file
                    .metadata()
                    .map_err(|_| super::Pending("lseek: metadados indisponíveis"))?;
                if !stat.is_file() {
                    return Ok(-29);
                }
                Some(stat.len())
            }
            Content::Proc(..) => None,
        };
        let base = match how {
            0 => 0,
            1 => entry.offset,
            2 => match end {
                Some(size) => size,
                None => return Ok(-22),
            },
            _ => {
                return Err(super::Pending(
                    "lseek fora de SEEK_SET, SEEK_CUR e SEEK_END",
                ));
            }
        };
        let Some(position) = base
            .checked_add_signed(offset)
            .filter(|at| *at <= i64::MAX as u64)
        else {
            return Ok(-22);
        };
        if position == 0
            && let Content::Proc(_, data) = &mut entry.content
        {
            *data = None;
        }
        entry.offset = position;
        Ok(position as i64)
    }

    pub(super) fn read(
        &mut self,
        number: i32,
        bytes: &mut [u8],
        offset: Option<u64>,
        copy_out: impl FnOnce(&[u8]) -> bool,
    ) -> Result<i64, super::Pending> {
        let Some(entry) = self
            .opened
            .get_mut(&number)
            .filter(|d| d.status_flags & O_PATH == 0)
        else {
            return Ok(-EBADF);
        };
        if entry.status_flags & 3 == 1 {
            return Ok(-EBADF);
        }
        let private_cursor = match &entry.content {
            Content::File(f) if f.private_regular() && offset.is_none() => {
                Some(Arc::clone(&f.file))
            }
            _ => None,
        };
        let at = match &private_cursor {
            Some(file) => (&**file)
                .stream_position()
                .map_err(|_| super::Pending("posição do arquivo privado"))?,
            None => offset.unwrap_or(entry.offset),
        };
        let consumed = match &entry.content {
            Content::StatsBarrier(..) => return Ok(-95),
            Content::Uevent(_) => {
                return Err(super::Pending("uevent sem produtor de dispositivos"));
            }
            Content::UnconnectedUnix(_) => return Ok(-107), // ENOTCONN
            Content::EventCounter(counter) if offset.is_none() => match counter.read(bytes) {
                Ok(count) => count,
                Err(errno) => return Ok(errno),
            },
            Content::EventCounter(..) => return Ok(-29),
            Content::SelinuxContext(context) => {
                let start = (at as usize).min(context.len());
                let count = bytes.len().min(context.len() - start);
                bytes[..count].copy_from_slice(&context[start..start + count]);
                count
            }
            Content::CreationLabel(_) => {
                return Err(super::Pending("leitura de attr/fscreate"));
            }
            Content::NetworkConfig(_) => return Ok(-22),
            Content::SelinuxAccess(access) => access
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .read_at(at, bytes),
            Content::Binder(..)
            | Content::Epoll(..)
            | Content::Observer(..)
            | Content::Timer(..) => {
                return Err(super::Pending("read em Binder ou epoll fora do perfil"));
            }
            Content::SharedMemory(..) => return Err(super::Pending("read em ashmem")),
            Content::CharacterDevice(CharacterDevice::Null) => return Ok(0),
            Content::CharacterDevice(CharacterDevice::Entropy) if offset.is_some() => {
                return Err(super::Pending(
                    "leitura posicional em dispositivo de entropia",
                ));
            }
            Content::CharacterDevice(CharacterDevice::Entropy) => {
                for chunk in bytes.chunks_mut(256) {
                    crate::platforms::process::entropy(chunk)
                        .map_err(|_| super::Pending("entropia do host indisponível"))?;
                }
                if !bytes.is_empty() && !copy_out(bytes) {
                    return Ok(-EFAULT);
                }
                return Ok(bytes.len() as i64);
            }
            Content::UnixStream(..)
            | Content::UnixPackets(..)
            | Content::Inet(..)
            | Content::UnixListener(..)
            | Content::Pipe(..)
                if offset.is_some() =>
            {
                return Ok(-29);
            }
            Content::UnixStream(..)
            | Content::UnixPackets(..)
            | Content::Inet(..)
            | Content::UnixListener(..)
            | Content::Pipe(..) => {
                return Err(super::Pending("read de socket ou pipe fora do perfil"));
            }
            Content::File(file) if file.sealed.is_some() => {
                let data = match protected::verified_view(file, self.integrity.as_ref()) {
                    Ok(bytes) => bytes,
                    Err(_) => return Ok(-5),
                };
                let start = at.min(data.len() as u64) as usize;
                let n = bytes.len().min(data.len() - start);
                bytes[..n].copy_from_slice(&data[start..start + n]);
                n
            }
            Content::File(file) => {
                match if file.transferable && offset.is_none() {
                    (&*file.file).read(bytes)
                } else {
                    file.file.read_at(bytes, at)
                } {
                    Ok(n) => n,
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => return Ok(-4),
                    Err(e) if e.kind() == std::io::ErrorKind::IsADirectory => return Ok(-21),
                    Err(_) => return Err(super::Pending("leitura: operação recusada pelo host")),
                }
            }
            Content::Proc(_, data) => {
                let data = data
                    .as_ref()
                    .ok_or(super::Pending("procfs: leitura sem snapshot"))?;
                let from = (at as usize).min(data.len());
                let n = bytes.len().min(data.len() - from);
                bytes[..n].copy_from_slice(&data[from..from + n]);
                n
            }
        };
        if consumed != 0 && !copy_out(&bytes[..consumed]) {
            return Ok(-EFAULT);
        }
        if let Some(file) = private_cursor {
            (&*file)
                .seek(SeekFrom::Start(at + consumed as u64))
                .map_err(|_| super::Pending("posição do arquivo privado"))?;
        } else if offset.is_none() {
            entry.offset += consumed as u64;
        }
        if matches!(entry.content, Content::File(_)) {
            super::scan_io::record(&entry.name, consumed, false);
        }
        Ok(consumed as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_package_and_its_libraries_are_asked_of_a_neighbor() {
        let of = |inside: &str| {
            NeighborNode::of(format!("/data/app/~~a==/org.example-b==/{inside}").as_bytes())
        };
        assert_eq!(of("base.apk"), Some(NeighborNode::Package));
        assert_eq!(of("lib"), Some(NeighborNode::Directory));
        assert_eq!(of("lib/arm64"), Some(NeighborNode::Directory));
        assert_eq!(of("lib/arm64/libx.so"), Some(NeighborNode::Library));
        for bad in [
            "",
            "lib/",
            "lib/arm/libx.so",
            "lib/arm64/.so",
            "lib/arm64/libx.txt",
            "lib/arm64/a/libx.so",
            "oat/arm64/base.odex",
        ] {
            assert_eq!(of(bad), None, "{bad}");
        }
        assert_eq!(NeighborNode::of(b"/data/data/org.example/lib/arm64/libx.so"), None);
    }

    #[test]
    fn virtual_character_devices_have_stable_read_only_metadata() {
        let mut ds = Descriptors::new();
        for (path, minor) in [
            (b"/dev/urandom".as_slice(), 9u64),
            (b"/dev/null".as_slice(), 3),
        ] {
            let device = CharacterDevice::at(path).unwrap();
            let fd = ds.open(path, O_CLOEXEC).unwrap() as i32;
            let metadata = device.metadata();
            assert_eq!(metadata, ds.character_device(fd).unwrap().metadata());
            assert_eq!(
                u32::from_le_bytes(metadata[16..20].try_into().unwrap()),
                0o20444
            );
            assert_eq!(
                u64::from_le_bytes(metadata[32..40].try_into().unwrap()),
                1 << 8 | minor
            );
            assert_eq!(u64::from_le_bytes(metadata[48..56].try_into().unwrap()), 0);
            assert!(ds.resource(fd).is_none());
            if device == CharacterDevice::Entropy {
                assert_eq!(ds.open(path, 1), Ok(-EACCES));
                assert_eq!(ds.open(path, 2), Ok(-EACCES));
            }
            let path_fd = ds.open(path, O_PATH).unwrap() as i32;
            assert_eq!(ds.character_device(path_fd), Some(device));
            let mut first = [0u8; 40];
            let mut second = [0u8; 40];
            assert_eq!(ds.read(path_fd, &mut first, None, |_| true), Ok(-EBADF));
            let expected = if device == CharacterDevice::Entropy {
                40
            } else {
                0
            };
            assert_eq!(ds.read(fd, &mut first, None, |_| true), Ok(expected));
            assert_eq!(ds.read(fd, &mut second, None, |_| true), Ok(expected));
            if device == CharacterDevice::Entropy {
                assert!(first != second);
            }
            assert_eq!(ds.close(fd), 0);
            assert!(ds.character_device(fd).is_none());
            assert_eq!(ds.close(path_fd), 0);
        }
        assert_ne!(
            CharacterDevice::Entropy.metadata(),
            CharacterDevice::Null.metadata()
        );
        assert!(CharacterDevice::at(b"/dev/urandom/other").is_none());
    }

    #[test]
    fn stats_barrier_needs_a_claimed_config_and_a_live_owner_at_close() {
        use super::super::network_config::Object;
        let (channel, _peer) = std::os::unix::net::UnixStream::pair().unwrap();
        let mut ds = Descriptors::new();
        assert_eq!(ds.open_stats_barrier(), -97);
        ds.attach_binder_domain(
            binder::Domain::new(channel, binder::FixturePrincipal::SystemServer).unwrap(),
        )
        .unwrap();
        assert_eq!(ds.open_stats_barrier(), -13);
        let fd = ds.publish_network_config(1, Object::Configuration, 0) as i32;
        assert_eq!(ds.open_stats_barrier(), -13);
        ds.network_config(fd).unwrap().claim();
        let barrier = ds.open_stats_barrier() as i32;
        assert!(barrier > 0);
        assert!(ds.unconnected_unix(barrier).is_none() && ds.resource(barrier).is_none());
        assert_eq!(ds.fcntl(barrier, 1), Ok(1));
        assert_eq!(ds.unlink(barrier).unwrap().finish_close(), -19);
        assert!(ds.unlink(barrier).is_none());
        assert_eq!(ds.close(fd), 0);
        assert_eq!(ds.open_stats_barrier(), -13);
    }

    #[test]
    fn only_the_managed_domain_owns_one_device_observer_until_close() {
        use binder::FixturePrincipal::{AudioServer, Shell, SurfaceFlinger, SystemServer};
        for role in [Shell, AudioServer, SurfaceFlinger, SystemServer] {
            let (channel, _peer) = std::os::unix::net::UnixStream::pair().unwrap();
            let mut ds = Descriptors::new();
            assert_eq!(ds.open_uevent(), Err(-97));
            ds.attach_binder_domain(binder::Domain::new(channel, role).unwrap())
                .unwrap();
            if !matches!(role, SystemServer) {
                assert_eq!(ds.open_uevent(), Err(-97));
                continue;
            }
            let fd = ds.open_uevent().unwrap();
            assert_eq!(ds.open_uevent(), Err(-98));
            assert!(ds.unconnected_unix(fd).is_none() && ds.resource(fd).is_none());
            let old = ds.uevent(fd).unwrap().clone();
            assert_eq!(ds.close(fd), 0);
            let next = ds.open_uevent().unwrap();
            old.store(true, Relaxed);
            assert!(!ds.uevent(next).unwrap().load(Relaxed));
        }
    }

    #[test]
    fn local_hardware_binder_has_no_shared_driver_or_notification() {
        use binder::FixturePrincipal::{AudioServer, Shell, SurfaceFlinger, SystemServer};
        for role in [Shell, AudioServer, SurfaceFlinger, SystemServer] {
            let (channel, _peer) = std::os::unix::net::UnixStream::pair().unwrap();
            let mut ds = Descriptors::new();
            assert!(!ds.admits_binder_path(binder::HW_DEVICE));
            ds.attach_binder_domain(binder::Domain::new(channel, role).unwrap())
                .unwrap();
            assert!(ds.admits_binder_path(binder::DEVICE));
            if !matches!(role, SystemServer) {
                assert!(!ds.admits_binder_path(binder::HW_DEVICE));
                assert_eq!(ds.open(binder::HW_DEVICE, 2 | O_CLOEXEC), Ok(-EACCES));
                continue;
            }
            let normal = ds.open(binder::DEVICE, 2 | O_CLOEXEC).unwrap() as i32;
            let hw = ds.open(binder::HW_DEVICE, 2 | O_CLOEXEC).unwrap() as i32;
            let ordinary = ds.binder(normal).unwrap();
            let local = ds.binder(hw).unwrap();
            assert!(!Arc::ptr_eq(&ordinary, &local));
            assert_eq!(local.lock().unwrap().device(), binder::HW_DEVICE);
            assert_eq!(ordinary.lock().unwrap().device(), binder::DEVICE);
            assert!(matches!(ds.pollable(hw), Err(super::super::Pending(_))));
            assert_eq!(ds.close(hw), 0);
            assert!(ds.binder(hw).is_none());
            assert!(ds.binder(normal).is_some());
        }
    }

    #[test]
    fn projected_owner_belongs_to_the_export_across_aliases_and_fd_reuse() {
        let mut ds = Descriptors::new();
        ds.publish(
            b"/system/owned",
            File::open("Cargo.toml").unwrap(),
            Some((0, 1234)),
        )
        .unwrap();
        ds.publish(b"/ordinary", File::open("Cargo.toml").unwrap(), None)
            .unwrap();
        ds.alias(b"/system/alias", b"/system/owned").unwrap();
        assert_eq!(ds.by_path(b"/system/alias").unwrap().owner, Some((0, 1234)));
        assert_eq!(ds.open(b"/system/alias", 2), Ok(-EACCES));
        let fd = ds.open(b"/system/alias", O_PATH).unwrap() as i32;
        let retained = ds.resource(fd).unwrap().clone();
        assert!(ds.resolve_io(fd).is_none());
        assert_eq!(ds.close(fd), 0);
        assert_eq!(ds.open(b"/ordinary", 0), Ok(i64::from(fd)));
        assert_eq!(ds.resource(fd).unwrap().owner, None);
        assert_eq!(retained.owner, Some((0, 1234)));
    }

    #[test]
    fn system_image_node_keeps_its_mode_and_refuses_privileged_bits() {
        let mut ds = Descriptors::new();
        ds.publish_system(
            b"/apex/m/file",
            File::open("Cargo.toml").unwrap(),
            (1000, 1000),
            0o644,
        )
        .unwrap();
        ds.publish_system(b"/apex/m", File::open("src").unwrap(), (0, 2000), 0o755)
            .unwrap();
        let file = ds.by_path(b"/apex/m/file").unwrap();
        assert_eq!(
            (file.owner, file.system_mode),
            (Some((1000, 1000)), Some(0o100644))
        );
        let dir = ds.by_path(b"/apex/m").unwrap();
        assert_eq!(
            (dir.owner, dir.system_mode),
            (Some((0, 2000)), Some(0o40755))
        );
        for mode in [0o4644, 0o2644, 0o1755] {
            let path = format!("/apex/m/bits{mode:o}");
            assert!(
                ds.publish_system(
                    path.as_bytes(),
                    File::open("Cargo.toml").unwrap(),
                    (0, 0),
                    mode
                )
                .is_err()
            );
            assert!(!ds.has_path(path.as_bytes()));
        }
        let writable = std::fs::OpenOptions::new()
            .read(true)
            .append(true)
            .open("Cargo.toml")
            .unwrap();
        assert!(
            ds.publish_system(b"/apex/m/rw", writable, (0, 0), 0o644)
                .is_err()
        );
        assert!(
            ds.publish_system(
                b"/apex/m/file",
                File::open("Cargo.toml").unwrap(),
                (0, 0),
                0o644
            )
            .is_err()
        );
    }

    #[test]
    fn null_device_is_virtual_and_always_at_end_of_file() {
        let mut ds = Descriptors::new();
        let fd = ds.open(b"/dev/null", 0).unwrap() as i32;
        assert!(ds.resolve_io(fd).is_none());
        let mut data = [0; 4];
        assert_eq!(ds.read(fd, &mut data, None, |_| true), Ok(0));
        assert_eq!(ds.fcntl(fd, 3).unwrap() & 3, 0);
        // `FileOutputStream` creates and cuts, `SocketChannel` replaces.
        let write = ds.open(b"/dev/null", 1 | 0o100 | 0o1000).unwrap() as i32;
        assert_eq!(ds.fcntl(write, 3).unwrap() & 3, 1);
        assert_eq!(ds.read(write, &mut data, None, |_| true), Ok(-EBADF));
        let (number, replaced) = ds.dup_over(write, fd, false).unwrap();
        assert_eq!(number, i64::from(fd));
        assert!(replaced.is_some() && ds.fcntl(fd, 3).unwrap() & 3 == 1);
        assert_eq!(ds.close(fd), 0);
    }

    #[test]
    fn a_document_open_for_writing_alone_does_not_read() {
        let path = std::env::temp_dir().join(format!("write-only-{}", std::process::id()));
        std::fs::write(&path, b"text").unwrap();
        for (write_only, expected) in [(true, -EBADF), (false, 4)] {
            let file = File::options().read(true).write(true).open(&path).unwrap();
            let mut ds = Descriptors::new();
            let fd = ds.publish_document(file, write_only).unwrap().unwrap();
            assert_eq!(ds.opened[&fd].status_flags & 3, 2 - u32::from(write_only));
            assert!(ds.writable_document(fd).is_some());
            let read = ds.read(fd, &mut [0; 8], None, |_| true).unwrap();
            assert_eq!(read, expected);
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn export_does_not_open_host_paths_and_resolved_handle_survives_reuse() {
        let mut ds = Descriptors::new();
        ds.publish(b"/fixture", File::open("Cargo.toml").unwrap(), None)
            .unwrap();
        assert_eq!(ds.open(b"/etc/hosts", 0), Ok(-2));
        assert_eq!(ds.open(b"/../fixture", 0), Ok(-2));
        let fd = ds.open(b"/fixture", 0).unwrap() as i32;
        let retained = ds.resolve_io(fd).unwrap();
        assert_eq!(ds.close(fd), 0);
        assert!(ds.resolve_io(fd).is_none());
        assert_eq!(ds.open(b"/fixture", 0), Ok(i64::from(fd)));
        assert!(retained.metadata().unwrap().is_file());
        let mut data = [0; 1];
        assert_eq!(ds.read(fd, &mut data, None, |_| false), Ok(-14));
        assert_eq!(ds.read(fd, &mut data, None, |b| b == b"["), Ok(1));
    }

    #[test]
    fn openat_nonblock_on_readonly_export_matches_linux() {
        let mut ds = Descriptors::new();
        ds.publish(b"/system/etc/fonts.xml", File::open("Cargo.toml").unwrap(), None)
            .unwrap();
        let fd = ds
            .open(b"/system/etc/fonts.xml", O_NONBLOCK | O_CLOEXEC)
            .unwrap() as i32;
        let flags = ds.fcntl(fd, 3).unwrap();
        assert_ne!(flags & i64::from(O_NONBLOCK), 0);
        // Clearing O_NONBLOCK via F_SETFL succeeds while write flags stay rejected.
        assert_eq!(ds.set_status_flags(fd, (flags as u32 & !O_NONBLOCK) as u64), Ok(0));
        assert_eq!(ds.fcntl(fd, 3).unwrap() & i64::from(O_NONBLOCK), 0);
        assert_eq!(ds.open(b"/system/etc/fonts.xml", 1 | O_NONBLOCK), Ok(-EACCES));
        assert_eq!(ds.open(b"/system/etc/fonts.xml", 2 | O_NONBLOCK), Ok(-EACCES));
        assert_eq!(ds.close(fd), 0);
    }
}
