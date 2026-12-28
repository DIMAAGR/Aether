//! Posse dos intervalos do convidado. A criação escolhe o backing e
//! registra a visão, que também orienta a remoção e a mudança de endereço.
use super::super::mapping::{
    Backing, FileMapping, FileView, IndexFormat, MappingSource, ViewSource,
};
use super::super::{AddressSpace, Outside, PAGE_SIZE, Pending, host};
use super::{
    EINVAL, ENOMEM, MAP_ANONYMOUS, MAP_FIXED, MAP_NORESERVE, MAP_POPULATE, MAP_PRIVATE, MAP_SHARED,
    MAP_SHARED_VALIDATE, MAP_TYPE, MREMAP_DONTUNMAP, MREMAP_FIXED, MREMAP_MAYMOVE, PROT_EXEC,
    PROT_READ, PROT_WRITE, data_protection, page_align,
};
use crate::platforms::memory::{Protection, anonymous, file, protections};
use crate::platforms::thread_pointer::{inspect_fixed_code, publish_fixed_code};
use crate::subsystems::android::binder::OpenFile;
use crate::subsystems::linux::ashmem::Region;
use crate::subsystems::linux::errno::{EACCES, EBADF, EFAULT};
use crate::subsystems::linux::signals;
use std::{ops::Range, os::fd::AsFd, sync::Arc};

impl AddressSpace {
    #[cfg(test)]
    pub(in crate::subsystems::linux) fn mmap(&mut self, args: [u64; 6]) -> Result<i64, Pending> {
        self.map(args, |_| None)
    }

    pub(in crate::subsystems::linux) fn map(
        &mut self,
        args: [u64; 6],
        resolve: impl FnOnce(i32) -> Option<MappingSource>,
    ) -> Result<i64, Pending> {
        let [addr, len, prot, flags, fd, offset] = args;
        if offset % PAGE_SIZE as u64 != 0 {
            return Ok(-EINVAL);
        }
        let anonymous = flags & MAP_ANONYMOUS != 0;
        let kind = flags & MAP_TYPE;
        let shared = kind == MAP_SHARED || kind == MAP_SHARED_VALIDATE;
        let mut prefault = false;
        let file = if anonymous {
            None
        } else {
            match resolve(fd as i32) {
                Some(MappingSource::File(file)) => Some(file),
                Some(MappingSource::ApkSnapshot(result)) => {
                    let file = match result {
                        Ok(file) => file,
                        Err(errno) => return Ok(errno),
                    };
                    if prot != PROT_READ || flags & !MAP_POPULATE != MAP_SHARED {
                        return Ok(-EACCES);
                    }
                    prefault = flags & MAP_POPULATE != 0;
                    let Ok(meta) = file.file.metadata() else {
                        return Ok(-5);
                    };
                    if offset.checked_add(len).is_none_or(|end| end > meta.len()) {
                        return Ok(-EINVAL);
                    }

                    Some(file)
                }
                Some(MappingSource::Data { file, name, access }) => {
                    // Code never comes from a file that the app may write.
                    if access == 1
                        || prot & PROT_EXEC != 0
                        || shared && prot & PROT_WRITE != 0 && access == 0
                    {
                        return Ok(-EACCES);
                    }
                    if shared {
                        return self.map_shared_data(args, file, name, access == 2);
                    }
                    Some(FileMapping {
                        file,
                        relro: None,
                        late: None,
                        name,
                    })
                }
                Some(MappingSource::RecoveryIndex {
                    file,
                    pin,
                    name,
                    key,
                }) => {
                    let read_only = pin.format == IndexFormat::IcingLog;
                    let private = read_only
                        || matches!(pin.format, IndexFormat::IcingArray { shared: false, .. });
                    let expected_flags = if private { MAP_PRIVATE } else { MAP_SHARED };
                    let expected_prot = if read_only {
                        PROT_READ
                    } else {
                        PROT_READ | PROT_WRITE
                    };
                    if flags != expected_flags || prot != expected_prot {
                        return Ok(-EACCES);
                    }
                    let (backed, end) = match pin.format {
                        IndexFormat::IcingHeader { backed } => {
                            if offset != 0 || len != pin.end {
                                return Ok(-EINVAL);
                            }
                            (if backed { pin.end } else { 0 }, pin.end)
                        }
                        IndexFormat::IcingArray {
                            backed,
                            requested,
                            offset: data_offset,
                            header,
                            ..
                        } => {
                            if offset == data_offset && len == requested {
                                (backed, pin.end)
                            } else if offset == 0 && header == Some(len) {
                                (data_offset, data_offset)
                            } else {
                                return Ok(-EINVAL);
                            }
                        }
                        _ => (pin.end, pin.end),
                    };
                    let pending = backed < end;
                    // SQLite maps its WAL index one region at a time.
                    if (pin.format == IndexFormat::Wal
                        && (offset % super::super::RECOVERY_INDEX_BYTES != 0
                            || len != super::super::RECOVERY_INDEX_BYTES))
                        || len == 0
                        || offset.checked_add(len).is_none_or(|limit| limit > end)
                    {
                        return Ok(-EINVAL);
                    }
                    // Reserve a growing index without access. Only the prefix
                    // covered by the file may become writable.
                    let Some(len) = page_align(len) else {
                        return Ok(-ENOMEM);
                    };
                    // SAFETY: an admitted, file-backed range on a pinned
                    // inode. No fixed placement or execution. The lease guards
                    // against shrinking through every split until last unmap.
                    let start = unsafe {
                        file::map(
                            file.as_fd(),
                            None,
                            len,
                            offset as i64,
                            !private,
                            if pending {
                                Protection::None
                            } else if read_only {
                                Protection::Read
                            } else {
                                Protection::ReadWrite
                            },
                        )
                    }
                    .map_err(host)?;
                    if std::env::var_os("AETHER_TEST_ACTIVATION_TRACE").is_some() {
                        let mode = if private { "private" } else { "shared" };
                        eprintln!("recovery-index: mapped {mode} bytes={len}");
                    }
                    self.insert(
                        start..start + len,
                        if pending {
                            Backing::PendingIndex { backed: 0 }
                        } else if read_only {
                            Backing::ReadOnlyIndex
                        } else {
                            Backing::RecoveryIndex
                        },
                        None,
                        Some(FileView {
                            _credit: None,
                            name,
                            offset,
                            source: ViewSource::Index {
                                _pin: pin,
                                key,
                                private_file: (private && !read_only).then_some(file),
                            },
                        }),
                    );
                    if pending && backed > 0 {
                        self.materialize_array(key, backed)?;
                    }
                    return Ok(start as i64);
                }
                Some(MappingSource::Binder(binder)) => {
                    return self.map_binder_receiver(
                        args,
                        &mut binder.lock().unwrap_or_else(|e| e.into_inner()),
                    );
                }
                Some(MappingSource::SharedMemory(region)) => {
                    return self.map_shared_memory(args, &region);
                }
                None => return Ok(-EBADF),
            }
        };
        if len == 0 {
            return Ok(-EINVAL);
        }
        let Some(len) = page_align(len) else {
            return Ok(-ENOMEM);
        };
        let fixed = flags & MAP_FIXED != 0;
        if fixed && addr % PAGE_SIZE as u64 != 0 {
            return Ok(-EINVAL);
        }
        if !shared && kind != MAP_PRIVATE {
            return Ok(-EINVAL);
        }
        let flags = if prefault {
            flags & !MAP_POPULATE
        } else {
            flags
        };
        if (anonymous && shared)
            || flags & !(MAP_TYPE | MAP_ANONYMOUS | MAP_FIXED | MAP_NORESERVE) != 0
            || prot & !(PROT_READ | PROT_WRITE | PROT_EXEC) != 0
        {
            return Err(Pending("mmap fora do perfil"));
        }
        if shared && prot & PROT_WRITE != 0 {
            return Ok(-EACCES);
        }
        let file_view = file.as_ref().map(|f| FileView {
            _credit: None,
            name: f.name.clone(),
            offset,
            source: ViewSource::File(Arc::clone(&f.file)),
        });
        let late = file.as_ref().and_then(|f| f.late).filter(|late| {
            fixed && !shared && prot == PROT_READ | PROT_WRITE && late.offset as u64 == offset
        });
        let exec_file = file.is_some() && prot == PROT_READ | PROT_EXEC;
        let at = if fixed {
            let start = addr as usize;
            let Some(end) = start.checked_add(len) else {
                return Ok(-ENOMEM);
            };
            self.check_unpinned(&(start..end))?;
            self.check_thread_backing(&(start..end))?;
            if self.overlaps_immutable_file(&(start..end)) {
                return Ok(-EACCES);
            }
            if !matches!(self.outside(&(start..end))?, Outside::Nothing) {
                return Err(Pending("MAP_FIXED fora do espaço do convidado"));
            }
            Some(start)
        } else {
            None
        };
        if exec_file {
            let Some(address) = at.filter(|_| !shared) else {
                return Err(Pending("mmap RX exige MAP_PRIVATE|MAP_FIXED"));
            };
            let FileMapping { file, name, .. } = file.as_ref().expect("objeto de mmap RX");
            let range = address..address + len;
            // Refused package code leaves the reservation as it was.
            let inspected = match inspect_fixed_code(file, offset as usize, len) {
                Ok(inspected) => inspected,
                Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                    eprintln!("linux: {error}: {}", String::from_utf8_lossy(name));
                    return Ok(-EACCES);
                }
                Err(error) => return Err(host(error)),
            };
            signals::map_code(range.clone(), || {
                // SAFETY: a política autorizou a substituição integral do intervalo.
                let aux = unsafe { publish_fixed_code(inspected, address, offset as usize, len) }
                    .map_err(host)?;
                if crate::subsystems::linux::trace_enabled() {
                    eprintln!(
                        "linux: mmap RX {address:#x}+{len:#x} offset={offset:#x} {}",
                        String::from_utf8_lossy(name)
                    );
                }
                self.insert(
                    range,
                    Backing::ExecutableFile,
                    aux.map(std::sync::Arc::new),
                    file_view,
                );
                Ok(())
            })?;
            crate::subsystems::linux::scan_io::record(name, len, true);
            return Ok(address as i64);
        }
        let protection = match data_protection(prot) {
            Ok(p) => p,
            Err(errno) => return Ok(errno),
        };
        // SAFETY: sem `at`, o mapeamento é novo; com `at`, o intervalo inteiro
        // foi criado pelo convidado e só ele o usa.
        let (start, backing) = if let Some(FileMapping { file, relro, .. }) = file {
            let file_pages = offset
                ..offset
                    .checked_add(len as u64)
                    .ok_or(Pending("offset de arquivo extrapolado"))?;
            let Ok(offset) = i64::try_from(offset) else {
                return Ok(-75);
            };
            let backing = if shared {
                Backing::SharedReadOnlyFile
            } else if let Some(relro) =
                relro.filter(|_| fixed && protection == Protection::ReadWrite)
            {
                if file_pages == relro {
                    Backing::Relro { sealed: false }
                } else if file_pages.start == relro.start
                    && !self.owned.iter().any(|m| {
                        // The segment of data follows, and may begin in the same
                        // page of the file.
                        matches!(m.backing, Backing::Relro { .. })
                            && m.file.as_ref().is_some_and(|f| matches!(&f.source, ViewSource::File(source) if Arc::ptr_eq(source, &file)))
                    })
                {
                    return Err(Pending("mmap do PT_LOAD com RELRO diverge do recorte"));
                } else {
                    Backing::PrivateFile
                }
            } else {
                Backing::PrivateFile
            };
            // SAFETY: o destino fixo só pode substituir páginas do convidado.
            let start = unsafe { file::map(file.as_fd(), at, len, offset, shared, protection) }
                .map_err(host)?;
            if prefault {
                // Linux MAP_POPULATE is best effort. Fault in each page of the
                // pinned, read-only APK through Mach before publishing it.
                for page in (start..start + len).step_by(PAGE_SIZE) {
                    if !crate::platforms::memory::copy::read(page, &mut [0u8]) {
                        break;
                    }
                }
            }
            (start, backing)
        } else {
            let address = match at {
                // SAFETY: o destino fixo só pode substituir páginas do convidado.
                Some(_) => unsafe { anonymous::map(at, len, protection) },
                None => anonymous::hint(addr as usize / PAGE_SIZE * PAGE_SIZE, len, protection),
            }
            .map_err(host)?;
            if crate::subsystems::linux::trace_enabled()
                && at.is_none()
                && (1..1u64 << 32).contains(&addr)
            {
                eprintln!("memoria: mmap prefere {addr:#x} tamanho={len:#x} efetivo={address:#x}");
            }
            (address, Backing::Anonymous)
        };
        if let Some(view) = &file_view {
            crate::subsystems::linux::scan_io::record(&view.name, len, true);
        }
        self.insert(start..start + len, backing, None, file_view.clone());
        if let Some(late) = late {
            let backing = Backing::LateCode {
                code: late.size,
                data: late.data,
            };
            self.insert(start..start + PAGE_SIZE, backing, None, file_view);
        }
        if self.check_art_address_space
            && at.is_none()
            && anonymous
            && protection == Protection::ReadWrite
            && addr != 0
            && addr < 1 << 32
            && start >= 1 << 32
        {
            // O ART deste perfil tenta ocupar a faixa baixa antes de criar
            // os objetos. Reporta a operação real e evita sua busca linear
            // em endereços que o XNU não pode oferecer ao processo ARM64.
            self.munmap([start as u64, len as u64, 0, 0, 0, 0])?;
            eprintln!(
                "ART_LOW4G pedido={addr:#x} tamanho={len:#x} efetivo={start:#x} liberado=sim"
            );
            return Err(Pending(
                "ART requer heap abaixo de 4 GiB; mmap Darwin devolveu endereço alto",
            ));
        }
        Ok(start as i64)
    }

    fn map_shared_data(
        &mut self,
        args: [u64; 6],
        file: Arc<std::fs::File>,
        name: Arc<[u8]>,
        may_write: bool,
    ) -> Result<i64, Pending> {
        let [_, len, prot, flags, _, offset] = args;
        if len == 0 {
            return Ok(-EINVAL);
        }
        if flags & !(MAP_TYPE | MAP_NORESERVE | MAP_POPULATE) != 0
            || prot & !(PROT_READ | PROT_WRITE) != 0
        {
            return Err(Pending("mmap compartilhado de dados fora do perfil"));
        }
        let (Some(len), Ok(at)) = (page_align(len), i64::try_from(offset)) else {
            return Ok(-ENOMEM);
        };
        let protection = data_protection(prot).expect("no execution");
        // SAFETY: no fixed address; Darwin reserves a new virtual range. As on
        // Linux, reaching past the end of the file faults.
        let start =
            unsafe { file::map(file.as_fd(), None, len, at, true, protection) }.map_err(host)?;
        self.insert(
            start..start + len,
            Backing::SharedMemory { may_write },
            None,
            Some(FileView {
                _credit: None,
                name,
                offset,
                source: ViewSource::File(file),
            }),
        );
        Ok(start as i64)
    }

    fn map_shared_memory(&mut self, args: [u64; 6], region: &Region) -> Result<i64, Pending> {
        let [_, len, prot, flags, _, offset] = args;
        if len == 0 {
            return Ok(-EINVAL);
        }
        if flags & !MAP_NORESERVE != MAP_SHARED
            || prot & !(PROT_READ | PROT_WRITE) != 0
            || offset != 0
        {
            return Err(Pending("mmap de ashmem fora do perfil"));
        }
        let Some(len) = page_align(len) else {
            return Ok(-ENOMEM);
        };
        let view = match region.view(len as u64, prot) {
            Ok(view) => view,
            Err(errno) => return Ok(errno),
        };
        let protection = data_protection(prot).expect("no execution");
        // SAFETY: no fixed address; Darwin reserves a new virtual range.
        let start = unsafe { file::map(view.memory.as_fd(), None, len, 0, true, protection) }
            .map_err(host)?;
        self.insert(
            start..start + len,
            Backing::SharedMemory {
                may_write: view.may_write,
            },
            None,
            Some(FileView {
                _credit: view.credit,
                name: Arc::from(view.name),
                offset: 0,
                source: ViewSource::File(view.memory),
            }),
        );
        Ok(start as i64)
    }

    fn map_binder_receiver(
        &mut self,
        args: [u64; 6],
        binder: &mut OpenFile,
    ) -> Result<i64, Pending> {
        const EPERM: i64 = 1;
        const EBUSY: i64 = 16;
        let [addr, len, prot, flags, _, offset] = args;
        if len == 0 || offset % PAGE_SIZE as u64 != 0 {
            return Ok(-EINVAL);
        }
        if addr != 0
            || offset != 0
            || (flags != MAP_PRIVATE && flags != (MAP_PRIVATE | MAP_NORESERVE))
            || prot & !(PROT_READ | PROT_WRITE) != 0
        {
            return Err(Pending("mmap Binder fora do recorte"));
        }
        if prot & PROT_WRITE != 0 {
            return Ok(-EPERM);
        }
        if binder.receiver_mapped() {
            return Ok(-EBUSY);
        }
        let Some(len) = page_align(len) else {
            return Ok(-ENOMEM);
        };
        // The device owns no receive buffers yet. The empty host file maps
        // the virtual range but access to an unpopulated page faults with SIGBUS.
        let backing = Arc::new(file::empty_backing().map_err(host)?);
        let protection = data_protection(prot).expect("proteção Binder validada");
        // SAFETY: no fixed address; Darwin reserves a new virtual range.
        let start =
            unsafe { file::map(backing.as_fd(), None, len, 0, true, protection) }.map_err(host)?;
        let view = FileView {
            _credit: None,
            name: Arc::from(binder.device()),
            offset: 0,
            source: ViewSource::File(Arc::clone(&backing)),
        };
        self.insert(
            start..start + len,
            Backing::BinderReceiver,
            None,
            Some(view),
        );
        binder.register_receiver_mapping(start, len, backing);
        Ok(start as i64)
    }

    pub(in crate::subsystems::linux) fn munmap(&mut self, args: [u64; 6]) -> Result<i64, Pending> {
        let [start, len, ..] = args;
        if start % PAGE_SIZE as u64 != 0 {
            return Ok(-EINVAL);
        }
        let Some(range) = page_align(len).filter(|&len| len != 0).and_then(|len| {
            let start = start as usize;
            Some(start..start.checked_add(len)?)
        }) else {
            return Ok(-EINVAL);
        };
        self.check_unpinned(&range)?;
        self.check_thread_backing(&range)?;
        if matches!(self.outside(&range)?, Outside::Host) {
            return Err(Pending("munmap fora do espaço do convidado"));
        }
        let owned: Vec<_> = self
            .owned
            .iter()
            .filter(|m| m.range.start < range.end && m.range.end > range.start)
            .map(|m| {
                (
                    m.range.start.max(range.start)..m.range.end.min(range.end),
                    m.backing,
                )
            })
            .collect();
        for (piece, backing) in owned {
            let unmap = || {
                // SAFETY: trecho criado pelo convidado; deixa de ser dele abaixo.
                unsafe { anonymous::unmap(piece.start, piece.len()) }.map_err(host)
            };
            if backing == Backing::ExecutableFile {
                signals::unmap_code(&piece, unmap)?;
            } else {
                unmap()?;
            }
            self.remove(&piece);
        }
        Ok(0)
    }

    /// Recorte do linker: mover páginas sem mudar o tamanho, com
    /// `MREMAP_MAYMOVE | MREMAP_FIXED`, entre intervalos do convidado. O kernel
    /// de referência (6.6) confere a origem antes de desfazer o destino.
    pub(in crate::subsystems::linux) fn mremap(&mut self, args: [u64; 6]) -> Result<i64, Pending> {
        let [old, old_len, new_len, flags, new, _] = args;
        if flags & !(MREMAP_MAYMOVE | MREMAP_FIXED | MREMAP_DONTUNMAP) != 0
            || flags & MREMAP_FIXED != 0 && flags & MREMAP_MAYMOVE == 0
            || flags & MREMAP_DONTUNMAP != 0 && (flags & MREMAP_MAYMOVE == 0 || old_len != new_len)
            || old % PAGE_SIZE as u64 != 0
        {
            return Ok(-EINVAL);
        }
        let (Some(old_len), Some(len)) = (page_align(old_len), page_align(new_len)) else {
            return Ok(-EINVAL);
        };
        if len == 0 {
            return Ok(-EINVAL);
        }
        if flags == MREMAP_MAYMOVE && old_len != 0 && len > old_len {
            let start = old as usize;
            if start.checked_add(len).is_none() {
                return Ok(-ENOMEM);
            }
            return self.grow_anonymous(start..start + old_len, len);
        }
        if flags != MREMAP_MAYMOVE | MREMAP_FIXED || old_len != len {
            return Err(Pending("mremap fora do recorte"));
        }
        let range = |start: u64| Some(start as usize..(start as usize).checked_add(len)?);
        let (Some(from), Some(to)) = (range(old), range(new)) else {
            return Ok(-EINVAL);
        };
        if new % PAGE_SIZE as u64 != 0 || from.start < to.end && to.start < from.end {
            return Ok(-EINVAL);
        }
        self.check_unpinned(&from)?;
        self.check_unpinned(&to)?;
        self.check_thread_backing(&from)?;
        self.check_thread_backing(&to)?;
        if self.overlaps_immutable_file(&to) {
            return Ok(-EACCES);
        }
        match self.outside(&from)? {
            Outside::Nothing => {}
            Outside::Unmapped => return Ok(-EFAULT),
            Outside::Host => return Err(Pending("mremap fora do espaço do convidado")),
        }
        if !matches!(self.outside(&to)?, Outside::Nothing) {
            return Err(Pending("destino de mremap fora do espaço do convidado"));
        }
        if self.owned.iter().any(|m| {
            m.range.start < from.end && m.range.end > from.start && m.backing != Backing::Anonymous
        }) {
            return Err(Pending("mremap de arquivo fora do perfil"));
        }
        let moved_names: Vec<_> = self
            .names
            .iter()
            .filter_map(|(named, name)| {
                let start = named.start.max(from.start);
                let end = named.end.min(from.end);
                (start < end).then(|| {
                    (
                        to.start + (start - from.start)..to.start + (end - from.start),
                        name.clone(),
                    )
                })
            })
            .collect();
        // SAFETY: origem e destino foram criados pelo convidado e não se
        // sobrepõem; só ele os usa.
        unsafe { anonymous::move_pages(from.start, to.start, len) }.map_err(host)?;
        self.remove(&from);
        self.insert(to, Backing::Anonymous, None, None);
        self.names.extend(moved_names);
        Ok(new as i64)
    }

    fn grow_anonymous(&mut self, from: Range<usize>, len: usize) -> Result<i64, Pending> {
        self.check_unpinned(&from)?;
        self.check_thread_backing(&from)?;
        match self.outside(&from)? {
            Outside::Nothing => {}
            Outside::Unmapped => return Ok(-EFAULT),
            Outside::Host => return Err(Pending("mremap fora do espaço do convidado")),
        }
        let index = self.owned.partition_point(|m| m.range.start < from.start);
        let Some(mapping) = self.owned.get(index).filter(|m| m.range == from) else {
            return Err(Pending("crescimento mremap exige um mapeamento integral"));
        };
        if mapping.backing != Backing::Anonymous {
            return Err(Pending("mremap de arquivo fora do perfil"));
        }

        let regions = protections(from.clone()).map_err(host)?;
        let mut covered = 0;
        let Some(first) = regions.first() else {
            return Ok(-EFAULT);
        };
        for region in &regions {
            if region.range.start != covered || region.protection != first.protection {
                return Ok(-EFAULT);
            }
            covered = region.range.end;
        }
        if covered != from.len() {
            return Ok(-EFAULT);
        }
        let protection = match first.protection {
            p if p.execute => return Ok(-EACCES),
            p if p.read && p.write => Protection::ReadWrite,
            p if p.read => Protection::Read,
            p if !p.write => Protection::None,
            _ => return Err(Pending("proteção anônima fora do perfil")),
        };
        let mut names = self
            .names
            .iter()
            .filter(|(range, _)| range.start < from.end && from.start < range.end);
        let name = names.next();
        if name.is_some_and(|(range, _)| range != &from) || names.next().is_some() {
            return Ok(-EFAULT);
        }
        let name = name.map(|(_, name)| name.clone());

        // SAFETY: a origem é anônima, não executável e pertence integralmente
        // ao convidado. O backend só estende sobre um intervalo livre.
        let to = match unsafe { anonymous::grow(from.start, from.len(), len, protection) } {
            Ok(to) => to,
            Err(error) if error.raw_os_error() == Some(libc::ENOMEM) => return Ok(-ENOMEM),
            Err(error) => return Err(host(error)),
        };
        let destination = to..to + len;
        self.remove(&from);
        self.insert(destination.clone(), Backing::Anonymous, None, None);
        if let Some(name) = name {
            self.names.push((destination, name));
        }
        Ok(to as i64)
    }
}
