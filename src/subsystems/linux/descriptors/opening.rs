//! Admit and publish guest endpoints while the parent owns the descriptor table.
use super::*;

impl Descriptors {
    // r1 libhardware_legacy has one process-wide registration. No
    // Darwin socket, sender, queue or task exists for this guest namespace.
    pub(in super::super) fn open_uevent(&mut self) -> Result<i32, i64> {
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

    pub(in super::super) fn uevent(&self, number: i32) -> Option<&Arc<AtomicBool>> {
        match &self.opened.get(&number)?.content {
            Content::Uevent(bound) => Some(bound),
            _ => None,
        }
    }

    pub(in super::super) fn publish_unconnected_unix(&mut self, kind: u64, flags: u32) -> Option<i32> {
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

    pub(in super::super) fn unconnected_unix(&self, number: i32) -> Option<&UnconnectedUnix> {
        match &self.opened.get(&number)?.content {
            Content::UnconnectedUnix(socket) => Some(socket),
            _ => None,
        }
    }

    pub(in super::super) fn set_property_endpoint(&mut self, endpoint: Endpoint) {
        self.property_endpoint = Some(endpoint);
    }

    pub(in super::super) fn set_property_client(
        &mut self,
        client: crate::subsystems::android::properties::PropertyClient,
    ) {
        self.property_client = Some(Arc::new(Mutex::new(client)));
    }

    pub(in super::super) fn property_client(
        &self,
    ) -> Option<Arc<Mutex<crate::subsystems::android::properties::PropertyClient>>> {
        // Consume the dedicated readiness connection before subsequent commands.
        if self.property_endpoint.is_some() {
            return None;
        }
        self.property_client.clone()
    }

    pub(in super::super) fn unix_connect_token(&self, number: i32) -> Result<Arc<UnconnectedUnix>, i64> {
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

    pub(in super::super) fn connect_packets(
        &mut self,
        number: i32,
        token: &Arc<UnconnectedUnix>,
        connection: PacketStream,
    ) -> Result<i64, super::super::Pending> {
        let entry = match Self::connection_entry(self.opened.get_mut(&number), token) {
            Ok(entry) => entry,
            Err(error) => return Ok(error),
        };
        if token.shutdown.load(Relaxed) != 0 {
            return Err(super::super::Pending(
                "connect de socket após shutdown fora do perfil",
            ));
        }
        entry.content = Content::UnixPackets(Arc::new(connection));
        Ok(0)
    }

    pub(in super::super) fn publish_packet_pair(
        &mut self,
        pair: [PacketStream; 2],
        flags: u32,
    ) -> Option<[i32; 2]> {
        self.publish_socket_pair(pair.map(|s| Content::UnixPackets(Arc::new(s))), flags)
    }

    pub(in super::super) fn publish_stream_pair(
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

    pub(in super::super) fn publish_stream(&mut self, end: Endpoint, flags: u32) -> Option<i32> {
        self.publish_socket(Content::UnixStream(Arc::new(end)), flags)
    }

    pub(in super::super) fn publish_input_channel(&mut self, channel: PacketStream) -> Option<i32> {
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
    pub(in super::super) fn unix_packets(&self, number: i32) -> Option<(Arc<PacketStream>, bool)> {
        let entry = self.opened.get(&number)?;
        match &entry.content {
            Content::UnixPackets(stream) => {
                Some((Arc::clone(stream), entry.status_flags & 0o4000 == 0))
            }
            _ => None,
        }
    }

    pub(in super::super) fn connect_stream_endpoint(
        &mut self,
        number: i32,
        token: &Arc<UnconnectedUnix>,
        connection: Option<Endpoint>,
    ) -> Result<i64, super::super::Pending> {
        let entry = match Self::connection_entry(self.opened.get_mut(&number), token) {
            Ok(entry) => entry,
            Err(error) => return Ok(error),
        };
        if token.shutdown.load(Relaxed) != 0 {
            return Err(super::super::Pending(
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
    pub(in super::super) fn become_server(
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

    pub(in super::super) fn publish_observer(
        &mut self,
        observer: super::super::inotify::Observer,
        flags: u32,
    ) -> Option<i32> {
        let fd = self.next_fd()?;
        self.opened.insert(
            fd,
            Descriptor {
                content: Content::Observer(Arc::new(observer)),
                name: b"anon_inode:inotify".to_vec(),
                offset: 0,
                cloexec: flags & super::super::inotify::CLOEXEC != 0,
                status_flags: flags & super::super::inotify::NONBLOCK,
            },
        );
        Some(fd)
    }

    pub(in super::super) fn observer(&self, fd: i32) -> Result<Arc<super::super::inotify::Observer>, i64> {
        match &self.opened.get(&fd).ok_or(-EBADF)?.content {
            Content::Observer(observer) => Ok(Arc::clone(observer)),
            _ => Err(-22),
        }
    }

    pub(in super::super) fn publish_timer(
        &mut self,
        timer: super::super::timerfd::Timer,
        flags: u32,
    ) -> Option<i32> {
        let fd = self.next_fd()?;
        self.opened.insert(
            fd,
            Descriptor {
                content: Content::Timer(Arc::new(timer)),
                name: b"anon_inode:[timerfd]".to_vec(),
                offset: 0,
                cloexec: flags & super::super::timerfd::CLOEXEC != 0,
                status_flags: 2 | (flags & !super::super::timerfd::CLOEXEC),
            },
        );
        Some(fd)
    }

    pub(in super::super) fn timer(&self, number: i32) -> Option<Arc<super::super::timerfd::Timer>> {
        match &self.opened.get(&number)?.content {
            Content::Timer(timer) => Some(Arc::clone(timer)),
            _ => None,
        }
    }

    pub(in super::super) fn publish_epoll(&mut self, epoll: super::super::epoll::Epoll, flags: u32) -> Option<i32> {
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

    pub(in super::super) fn epoll(&self, number: i32) -> Option<Arc<super::super::epoll::Epoll>> {
        match &self.opened.get(&number)?.content {
            Content::Epoll(epoll) => Some(Arc::clone(epoll)),
            _ => None,
        }
    }

    pub(in super::super) fn open_stats_barrier(&mut self) -> i64 {
        let Some(domain) = self
            .binder_domain()
            .filter(|d| d.is_system_server() && !super::super::ip_available())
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

    pub(in super::super) fn publish_network_config(
        &mut self,
        generation: u64,
        object: super::super::network_config::Object,
        flags: u64,
    ) -> i64 {
        let Some(read_only) = object.read_only(flags) else {
            return -22;
        };
        let Some(fd) = self.next_fd() else { return -24 };
        let handle = super::super::network_config::Handle::new(generation, object, read_only);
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

    pub(in super::super) fn network_config(&self, fd: i32) -> Option<Arc<super::super::network_config::Handle>> {
        match &self.opened.get(&fd)?.content {
            Content::NetworkConfig(handle) => Some(Arc::clone(handle)),
            _ => None,
        }
    }

    pub(in super::super) fn claim_network_writer(&self, handle: &Arc<super::super::network_config::Handle>) -> i64 {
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

    pub(in super::super) fn publish_event_counter(
        &mut self,
        counter: super::super::eventfd::Counter,
        flags: u32,
    ) -> Option<i32> {
        let fd = self.next_fd()?;
        self.opened.insert(
            fd,
            Descriptor {
                content: Content::EventCounter(Arc::new(counter)),
                name: b"anon_inode:[eventfd]".to_vec(),
                offset: 0,
                cloexec: flags & super::super::eventfd::CLOEXEC != 0,
                status_flags: flags & super::super::eventfd::NONBLOCK | 2,
            },
        );
        Some(fd)
    }

    pub(in super::super) fn event_counter(&self, number: i32) -> Option<Arc<super::super::eventfd::Counter>> {
        match &self.opened.get(&number)?.content {
            Content::EventCounter(file) => Some(Arc::clone(file)),
            _ => None,
        }
    }

    pub(in super::super) fn grant_shared_memory(&mut self, path: Vec<u8>) -> std::io::Result<()> {
        if self.shared_memory.is_some() {
            return Err(std::io::ErrorKind::AlreadyExists.into());
        }
        self.shared_memory = Some(path);
        Ok(())
    }

    fn open_shared_memory(&mut self, flags: u32) -> Result<i64, super::super::Pending> {
        const O_RDWR: u32 = 2;
        if flags & !O_LARGEFILE != O_RDWR | O_CLOEXEC {
            return Err(super::super::Pending("openat de ashmem fora do perfil"));
        }
        Ok(self
            .publish_region(super::super::ashmem::Region::new(), O_RDWR)
            .map(i64::from)
            .unwrap_or(-EMFILE))
    }
    pub(in super::super) fn publish_region(
        &mut self,
        region: super::super::ashmem::Region,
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
    pub(in super::super) fn shared_memory(&self, fd: i32) -> Option<Option<Arc<super::super::ashmem::Region>>> {
        Some(match &self.opened.get(&fd)?.content {
            Content::SharedMemory(region) => Some(Arc::clone(region)),
            _ => None,
        })
    }

    pub(in super::super) fn admits_binder_path(&self, path: &[u8]) -> bool {
        self.binder_admitted
            && (path == binder::DEVICE
                || (path == binder::HW_DEVICE
                    && self
                        .binder_domain
                        .as_ref()
                        .is_some_and(|domain| domain.is_system_server())))
    }

    fn open_binder(&mut self, path: &[u8], flags: u32) -> Result<i64, super::super::Pending> {
        const O_RDWR: u32 = 2;
        if flags != (O_RDWR | O_CLOEXEC) {
            return Err(super::super::Pending("openat de Binder fora do perfil"));
        }
        let Some(number) = self.next_fd() else {
            return Ok(-EMFILE);
        };
        // Local HwNoService parcels need a ProcessState but no remote broker.
        let hardware = path == binder::HW_DEVICE;
        let readiness = if !hardware && self.binder_domain.is_some() {
            match super::super::eventfd::Counter::empty() {
                Ok(counter) => Some(Arc::new(counter)),
                Err(_) => return Err(super::super::Pending("canal de eventos Binder indisponível")),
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

    pub(in super::super) fn open(&mut self, path: &[u8], flags: u32) -> Result<i64, super::super::Pending> {
        if self.admits_binder_path(path) {
            return self.open_binder(path, flags);
        }
        if self.binder_domain.is_some() && path == super::super::binder_policy::ACCESS {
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
                        super::super::binder_policy::Access::default(),
                    ))),
                    name: path.to_vec(),
                    offset: 0,
                    cloexec: true,
                    status_flags: 2 | O_LARGEFILE,
                },
            );
            return Ok(i64::from(number));
        }
        if self.binder_domain.is_some() && path == super::super::creation_label::PATH {
            if flags & !O_LARGEFILE != 2 | O_CLOEXEC {
                return Err(super::super::Pending("openat de attr/fscreate fora do perfil"));
            }
            let owner = super::super::threads::tid()?;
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
            && super::super::binder_policy::self_context_path(path)
        {
            let mut context = domain.security_context().as_bytes().to_vec();
            context.push(0);
            return self.open_inner(path, flags, Some(Content::SelinuxContext(context)));
        }
        let path = if self.binder_domain.is_some() {
            match path {
                b"/sys/fs/selinux/class/service_manager/perms/." => {
                    super::super::binder_policy::PERMISSIONS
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

    pub(in super::super) fn open_proc(
        &mut self,
        node: super::super::procfs::Node,
        flags: u32,
    ) -> Result<i64, super::super::Pending> {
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
        admit_neighbor_code(super::super::neighbor_image(file, late)?)?;
        if let Some(late) = late {
            self.late_code.insert(path.to_vec(), late);
        }
        Ok(())
    }

    pub(in super::super) fn publish_late_code(&mut self, path: &[u8], digest: &str) {
        if let Some(late) = crate::platforms::thread_pointer::late_code(digest) {
            self.late_code.insert(path.to_vec(), late);
        }
    }

    /// Requests a verified, read-only visible neighbor `base.apk`, or one of
    /// its libraries for this ABI, from the
    /// supervisor on demand. Denied paths are negatively cached (capped at 64).
    pub(in super::super) fn fetch_neighbor_code(&mut self, path: &[u8]) -> Option<FileResource> {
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

    pub(in super::super) fn publish_unix_stream(&mut self, stream: Endpoint) -> std::io::Result<i32> {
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

    pub(in super::super) fn publish_inet(&mut self, socket: inet::Socket, flags: u32) -> Option<i32> {
        self.publish_socket(Content::Inet(Arc::new(socket)), flags)
    }

    /// An IP socket, and whether its calls wait.
    pub(in super::super) fn inet(&self, number: i32) -> Option<(Arc<inet::Socket>, bool)> {
        let entry = self.opened.get(&number)?;
        match &entry.content {
            Content::Inet(socket) => Some((Arc::clone(socket), entry.status_flags & 0o4000 == 0)),
            _ => None,
        }
    }

    pub(in super::super) fn unix_stream(&self, number: i32) -> Option<Arc<Endpoint>> {
        match &self.opened.get(&number)?.content {
            Content::UnixStream(stream) => Some(Arc::clone(stream)),
            _ => None,
        }
    }

    pub(in super::super) fn publish_unix_listener(&mut self, listener: Listener) -> std::io::Result<i32> {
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

    pub(in super::super) fn unix_listener(&self, number: i32) -> Option<Arc<Listener>> {
        match &self.opened.get(&number)?.content {
            Content::UnixListener(listener) => Some(Arc::clone(listener)),
            _ => None,
        }
    }

    pub(in super::super) fn transferable_file(&self, number: i32) -> Option<Arc<File>> {
        self.resource(number)
            .filter(|file| file.transferable)
            .map(|file| Arc::clone(&file.file))
    }

    pub(in super::super) fn grant_binder_file(&mut self, file: File) -> std::io::Result<i32> {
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

    pub(in super::super) fn binder_file(&self, number: i32) -> Option<Arc<File>> {
        let file = self.transferable_file(number)?;
        self.binder_file
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
            .filter(|grant| Arc::ptr_eq(grant, &file))?;
        Some(file)
    }

    pub(in super::super) fn publish_transferred(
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
    pub(in super::super) fn publish_document(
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

    /// The other side of `shareable`.
    pub(in super::super) fn publish_shared(&mut self, file: File) -> std::io::Result<Option<i32>> {
        use std::{io::Seek, os::unix::fs::FileTypeExt};
        if file.metadata()?.file_type().is_fifo() {
            let flags = crate::platforms::fd_events::status_flags(file.as_fd())?;
            let blocking = if flags.nonblocking {
                super::super::fd_events::O_NONBLOCK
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

    pub(in super::super) fn publish_pipe(
        &mut self,
        [reader, writer]: [OwnedFd; 2],
        flags: u32,
    ) -> Option<[i32; 2]> {
        let wake = self.eventhub_power.then(|| {
            Arc::new(super::super::eventhub_wake::Queue::new(
                flags & super::super::fd_events::O_NONBLOCK != 0,
            ))
        });
        let read_fd = self.publish_event_pipe_end(reader, flags, 0, wake.clone())?;
        let Some(write_fd) = self.publish_event_pipe_end(writer, flags, 1, wake) else {
            self.close(read_fd);
            return None;
        };
        Some([read_fd, write_fd])
    }

    pub(in super::super) fn publish_pipe_end(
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
        wake: Option<Arc<super::super::eventhub_wake::Queue>>,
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
}
