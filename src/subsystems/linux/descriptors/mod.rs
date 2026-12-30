//! Descritores convidados do perfil de arquivos regulares somente leitura.
use super::sockets::{Endpoint, inet};
use crate::platforms::{packet_stream::PacketStream, unix_stream::Listener};
use crate::subsystems::android::binder;
use crate::subsystems::linux::errno::{EACCES, EBADF, EFAULT};
mod directory;
mod exports;
mod io;
mod opening;
mod status;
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
/// Says something of the opening alone: `do_dentry_open` forgets it, and no
/// file here is the terminal of anybody.
const O_NOCTTY: u32 = 0o400;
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

    fn open_inner(
        &mut self,
        path: &[u8],
        flags: u32,
        virtual_file: Option<Content>,
    ) -> Result<i64, super::Pending> {
        let started = super::scan_io::visual::start_open();
        const SUPPORTED: u32 =
            O_CLOEXEC | O_LARGEFILE | O_NOFOLLOW | O_PATH | O_DIRECTORY | O_NONBLOCK | O_NOCTTY;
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
            .open(b"/system/etc/fonts.xml", O_NONBLOCK | O_NOCTTY | O_CLOEXEC)
            .unwrap() as i32;
        let flags = ds.fcntl(fd, 3).unwrap();
        assert_ne!(flags & i64::from(O_NONBLOCK), 0);
        assert_eq!(flags & i64::from(O_NOCTTY), 0);
        // Clearing O_NONBLOCK via F_SETFL succeeds while write flags stay rejected.
        assert_eq!(ds.set_status_flags(fd, (flags as u32 & !O_NONBLOCK) as u64), Ok(0));
        assert_eq!(ds.fcntl(fd, 3).unwrap() & i64::from(O_NONBLOCK), 0);
        assert_eq!(ds.open(b"/system/etc/fonts.xml", 1 | O_NONBLOCK), Ok(-EACCES));
        assert_eq!(ds.open(b"/system/etc/fonts.xml", 2 | O_NONBLOCK), Ok(-EACCES));
        assert_eq!(ds.close(fd), 0);
    }
}
