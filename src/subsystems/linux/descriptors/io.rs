//! Resolve access against a live description before reading, mapping or transferring it.
use super::*;

impl Descriptors {
    /// A regular file of the app's own data, when neither the guest nor the
    /// host opened it for writing.
    pub(in super::super) fn private_reader(&self, number: i32) -> Option<Arc<File>> {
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
    pub(in super::super) fn shareable(&self, number: i32) -> Option<Arc<File>> {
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
    pub(in super::super) fn shareable_refusal(&self, number: i32) -> &'static str {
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

    /// Whether `number` is a document open for writing.
    pub(in super::super) fn writable_document(&self, number: i32) -> Option<Arc<File>> {
        let entry = self.opened.get(&number)?;
        let Content::File(file) = &entry.content else {
            return None;
        };
        (entry.status_flags & 3 != 0 && file.transferable).then(|| Arc::clone(&file.file))
    }

    pub(in super::super) fn pipe_end(&self, number: i32) -> Option<(Arc<OwnedFd>, u32)> {
        let descriptor = self.opened.get(&number)?;
        let Content::Pipe(pipe, _) = &descriptor.content else {
            return None;
        };
        Some((Arc::clone(pipe), descriptor.status_flags & 3))
    }

    pub(in super::super) fn pipe_wake(&self, number: i32) -> Option<Arc<super::super::eventhub_wake::Queue>> {
        let Content::Pipe(_, wake) = &self.opened.get(&number)?.content else {
            return None;
        };
        wake.clone()
    }

    /// Decided by one look, so that every kind is not asked for in turn.
    /// `None` is a number that is not open, or open as a path alone.
    pub(in super::super) fn read_source(&self, number: i32) -> Option<super::super::file_syscalls::ReadSource> {
        use super::super::{file_syscalls::ReadSource, sockets::Route};
        let entry = self.opened.get(&number)?;
        if entry.status_flags & O_PATH != 0 {
            return None;
        }
        let waits = entry.status_flags & 0o4000 == 0;
        Some(match &entry.content {
            Content::Inet(socket) => ReadSource::Socket(Route::Inet((Arc::clone(socket), waits))),
            Content::UnixPackets(stream) => {
                ReadSource::Socket(Route::Packets((Arc::clone(stream), waits)))
            }
            Content::UnixStream(stream) => {
                ReadSource::Socket(Route::Stream(Arc::clone(stream), waits))
            }
            Content::Pipe(pipe, _) => ReadSource::Pipe(Arc::clone(pipe), entry.status_flags & 3),
            Content::Observer(observer) => ReadSource::Observer(Arc::clone(observer), !waits),
            Content::Timer(timer) => ReadSource::Timer(Arc::clone(timer)),
            Content::EventCounter(counter) => ReadSource::Counter(Arc::clone(counter), !waits),
            _ => ReadSource::Table,
        })
    }

    pub(in super::super) fn materialize(
        &mut self,
        number: i32,
        render: impl FnOnce(super::super::procfs::Node) -> Result<Vec<u8>, super::super::Pending>,
    ) -> Result<(), super::super::Pending> {
        if let Some(d) = self.opened.get_mut(&number)
            && let Content::Proc(node, data @ None) = &mut d.content
        {
            *data = Some(render(*node)?);
        }
        Ok(())
    }

    pub(in super::super) fn character_device(&self, number: i32) -> Option<CharacterDevice> {
        match &self.opened.get(&number)?.content {
            Content::CharacterDevice(device) => Some(*device),
            _ => None,
        }
    }

    pub(in super::super) fn proc_node(&self, number: i32) -> Option<super::super::procfs::Node> {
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

    pub(in super::super) fn resolve_io(&self, number: i32) -> Option<Arc<File>> {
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

    pub(in super::super) fn mapping_source(&self, number: i32) -> Option<super::super::memory::MappingSource> {
        let descriptor = self.opened.get(&number)?;
        if let Content::Binder(binder, _) = &descriptor.content {
            return Some(super::super::memory::MappingSource::Binder(Arc::clone(binder)));
        }
        if let Content::SharedMemory(region) = &descriptor.content {
            return Some(super::super::memory::MappingSource::SharedMemory(Arc::clone(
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
            return Some(super::super::memory::MappingSource::ApkSnapshot(
                self.apk_snapshot(number),
            ));
        }
        if resource.private_mode.is_some() {
            let source = self.recovery_mapping(number);
            if source.is_none()
                && std::env::var_os(crate::core::contracts::activation_trace_key()).is_some()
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
        Some(super::super::memory::MappingSource::File(
            super::super::memory::FileMapping {
                file,
                relro: self.relro.get(&descriptor.name).cloned(),
                late: self.late_code.get(&descriptor.name).copied(),
                name: Arc::from(descriptor.name.as_slice()),
            },
        ))
    }

    pub(in super::super) fn available(&self, number: i32) -> Result<Result<i32, i64>, super::super::Pending> {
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
                return Ok(count.map_err(|error| -super::super::errno::of(&error)));
            }
            Content::UnixStream(..)
            | Content::UnixPackets(..)
            | Content::UnixListener(..)
            | Content::Pipe(..) => {
                return Err(super::super::Pending("FIONREAD de socket ou pipe fora do perfil"));
            }
            Content::File(file) => {
                let stat = file
                    .file
                    .metadata()
                    .map_err(|_| super::super::Pending("FIONREAD: metadados indisponíveis"))?;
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
                .map_err(|_| super::super::Pending("posição do descritor transferido indisponível"))?,
            _ => entry.offset,
        };
        Ok(Ok(size.wrapping_sub(offset) as i32))
    }

    pub(in super::super) fn seek(
        &mut self,
        number: i32,
        offset: i64,
        how: u32,
    ) -> Result<i64, super::super::Pending> {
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
                Err(_) => Err(super::super::Pending("lseek de descritor transferido recusado")),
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
                return Err(super::super::Pending("lseek de eventfd fora do perfil"));
            }
            Content::SelinuxContext(..)
            | Content::CreationLabel(..)
            | Content::NetworkConfig(..)
            | Content::SelinuxAccess(..)
            | Content::Binder(..) => {
                return Err(super::super::Pending("lseek em Binder fora do perfil"));
            }
            Content::CharacterDevice(CharacterDevice::Entropy) => {
                return Err(super::super::Pending("lseek em dispositivo de entropia"));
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
                    .map_err(|_| super::super::Pending("lseek: metadados indisponíveis"))?;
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
                return Err(super::super::Pending(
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

    pub(in super::super) fn read(
        &mut self,
        number: i32,
        bytes: &mut [u8],
        offset: Option<u64>,
        copy_out: impl FnOnce(&[u8]) -> bool,
    ) -> Result<i64, super::super::Pending> {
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
                .map_err(|_| super::super::Pending("posição do arquivo privado"))?,
            None => offset.unwrap_or(entry.offset),
        };
        let consumed = match &entry.content {
            Content::StatsBarrier(..) => return Ok(-95),
            Content::Uevent(_) => {
                return Err(super::super::Pending("uevent sem produtor de dispositivos"));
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
                return Err(super::super::Pending("leitura de attr/fscreate"));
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
                return Err(super::super::Pending("read em Binder ou epoll fora do perfil"));
            }
            Content::SharedMemory(..) => return Err(super::super::Pending("read em ashmem")),
            Content::CharacterDevice(CharacterDevice::Null) => return Ok(0),
            Content::CharacterDevice(CharacterDevice::Entropy) if offset.is_some() => {
                return Err(super::super::Pending(
                    "leitura posicional em dispositivo de entropia",
                ));
            }
            Content::CharacterDevice(CharacterDevice::Entropy) => {
                for chunk in bytes.chunks_mut(256) {
                    crate::platforms::process::entropy(chunk)
                        .map_err(|_| super::super::Pending("entropia do host indisponível"))?;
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
                return Err(super::super::Pending("read de socket ou pipe fora do perfil"));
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
                    Err(_) => return Err(super::super::Pending("leitura: operação recusada pelo host")),
                }
            }
            Content::Proc(_, data) => {
                let data = data
                    .as_ref()
                    .ok_or(super::super::Pending("procfs: leitura sem snapshot"))?;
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
                .map_err(|_| super::super::Pending("posição do arquivo privado"))?;
        } else if offset.is_none() {
            entry.offset += consumed as u64;
        }
        if matches!(entry.content, Content::File(_)) {
            super::super::scan_io::record(&entry.name, consumed, false);
        }
        Ok(consumed as i64)
    }
}
