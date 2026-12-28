use super::mapping::{
    Backing, FileMapping, FileView, IndexFormat, Mapping, MappingSource, ViewSource,
};
use super::{AddressSpace, ImagePurpose, Outside, PAGE_SIZE, Pending, host};
use crate::platforms::memory::{Protection, anonymous, file, protection_at, protections};
use crate::platforms::thread_pointer::{inspect_fixed_code, publish_fixed_code, sealed_code};
use crate::subsystems::android::binder::OpenFile;
use crate::subsystems::linux::ashmem::Region;
use crate::subsystems::linux::errno::{EACCES, EBADF, EFAULT};
use crate::subsystems::linux::signals;
use std::{ops::Range, os::fd::AsFd, sync::Arc};

pub(in crate::subsystems::linux) const MUNMAP: u64 = 215;
pub(in crate::subsystems::linux) const MREMAP: u64 = 216;
pub(in crate::subsystems::linux) const MMAP: u64 = 222;
pub(in crate::subsystems::linux) const MPROTECT: u64 = 226;
pub(in crate::subsystems::linux) const PRCTL: u64 = 167;

pub(super) const ENOMEM: i64 = 12;
pub(super) const EINVAL: i64 = 22;

pub(super) const PROT_READ: u64 = 0x1;
pub(super) const PROT_WRITE: u64 = 0x2;
pub(super) const PROT_EXEC: u64 = 0x4;
// PROT_SEM, PROT_BTI e PROT_MTE: válidos no arm64, fora do recorte.
const PROT_ARM64: u64 = 0x8 | 0x10 | 0x20;
const PROT_GROWSDOWN: u64 = 0x0100_0000;
const PROT_GROWSUP: u64 = 0x0200_0000;

const MAP_TYPE: u64 = 0x0f;
const MAP_SHARED: u64 = 0x01;
pub(super) const MAP_PRIVATE: u64 = 0x02;
const MAP_SHARED_VALIDATE: u64 = 0x03;
pub(super) const MAP_FIXED: u64 = 0x10;
pub(super) const MAP_ANONYMOUS: u64 = 0x20;
const MAP_NORESERVE: u64 = 0x4000;
const MAP_POPULATE: u64 = 0x8000;

pub(super) const MREMAP_MAYMOVE: u64 = 0x1;
pub(super) const MREMAP_FIXED: u64 = 0x2;
const MREMAP_DONTUNMAP: u64 = 0x4;

pub(super) const PR_SET_VMA: u64 = 0x5356_4d41;
const PR_SET_VMA_ANON_NAME: u64 = 0;
const MADV_WIPEONFORK: i32 = 18;

fn page_align(len: u64) -> Option<usize> {
    usize::try_from(len)
        .ok()?
        .checked_next_multiple_of(PAGE_SIZE)
}

fn protection(prot: u64) -> Result<Protection, i64> {
    if prot & PROT_EXEC != 0 {
        return Err(-EACCES);
    }
    Ok(match prot & (PROT_READ | PROT_WRITE) {
        0 => Protection::None,
        PROT_READ => Protection::Read,
        // Como no arm64, escrita implica leitura.
        _ => Protection::ReadWrite,
    })
}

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
                        && (offset % super::RECOVERY_INDEX_BYTES != 0
                            || len != super::RECOVERY_INDEX_BYTES))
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
            super::super::scan_io::record(name, len, true);
            return Ok(address as i64);
        }
        let protection = match protection(prot) {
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
            super::super::scan_io::record(&view.name, len, true);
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
        let protection = protection(prot).expect("no execution");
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
        let protection = protection(prot).expect("no execution");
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
        let protection = protection(prot).expect("proteção Binder validada");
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

    pub(in crate::subsystems::linux) fn mprotect(
        &mut self,
        args: [u64; 6],
    ) -> Result<i64, Pending> {
        let [start, len, prot, ..] = args;
        if prot & PROT_GROWSDOWN != 0 && prot & PROT_GROWSUP != 0 || start % PAGE_SIZE as u64 != 0 {
            return Ok(-EINVAL);
        }
        if len == 0 {
            return Ok(0);
        }
        let Some(range) = page_align(len).and_then(|len| {
            let start = start as usize;
            Some(start..start.checked_add(len)?)
        }) else {
            return Ok(-ENOMEM);
        };
        let valid = PROT_READ | PROT_WRITE | PROT_EXEC | PROT_ARM64;
        if prot & !(valid | PROT_GROWSDOWN | PROT_GROWSUP) != 0 {
            return Ok(-EINVAL);
        }
        if prot & (PROT_ARM64 | PROT_GROWSDOWN | PROT_GROWSUP) != 0 {
            return Err(Pending("proteção arm64 fora do recorte"));
        }
        self.check_unpinned(&range)?;
        let pages = self.image_pages(&range);
        if !pages.is_empty() {
            return self.protect_image(range, pages, prot);
        }
        if prot == PROT_READ
            && let Some(page) = self.late_code(&range)
        {
            // What comes before and after it is only data.
            let part = |from: usize, to: usize| [from as u64, (to - from) as u64, prot, 0, 0, 0];
            for result in [
                self.mprotect(part(range.start, page.start))?,
                self.seal_late_code(page.clone())?,
            ] {
                if result != 0 {
                    return Ok(result);
                }
            }
            return self.mprotect(part(page.end, range.end));
        }
        let (applied, result) = match self.outside(&range)? {
            Outside::Nothing => (range.end, 0),
            // Como no Linux, as páginas anteriores ao primeiro buraco mudam
            // antes do ENOMEM; com o início não mapeado, nada muda.
            Outside::Unmapped => (self.mapped_prefix(&range), -ENOMEM),
            Outside::Host => return Err(Pending("mprotect fora do espaço do convidado")),
        };
        if self.owned.iter().any(|m| {
            matches!(
                m.backing,
                Backing::ExecutableFile | Backing::PendingIndex { .. }
            ) && m.range.start < applied
                && m.range.end > range.start
        }) {
            return Ok(-EACCES);
        }
        if prot == PROT_READ | PROT_EXEC && result == 0 {
            return self.seal_code_copy(range);
        }
        let protection = match protection(prot) {
            Ok(p) => p,
            Err(errno) => return Ok(errno),
        };
        if protection == Protection::ReadWrite {
            if let Some(denied) = self.owned.iter().find(|m| {
                matches!(
                    m.backing,
                    Backing::SharedReadOnlyFile
                        | Backing::ReadOnlyIndex
                        | Backing::BinderReceiver
                        | Backing::Relro { sealed: true }
                        | Backing::SharedMemory { may_write: false }
                ) && m.range.start < applied
                    && m.range.end > range.start
            }) {
                let prefix = denied.range.start.saturating_sub(range.start);
                if prefix != 0 {
                    // SAFETY: trecho anterior à VMA que negou escrita, coberto pelo convidado.
                    unsafe { anonymous::protect(range.start, prefix, protection) }.map_err(host)?;
                }
                return Ok(-EACCES);
            }
        }
        if applied > range.start {
            if protection == Protection::Read
                && self.owned.iter().any(|m| {
                    m.backing == (Backing::Relro { sealed: false })
                        && m.range.start < applied
                        && m.range.end > range.start
                        && (range.start > m.range.start || applied < m.range.end)
                })
            {
                return Err(Pending("selamento parcial de RELRO fora do perfil"));
            }
            // SAFETY: o trecho foi criado pelo convidado e só ele o usa.
            unsafe { anonymous::protect(range.start, applied - range.start, protection) }
                .map_err(host)?;
            if protection == Protection::Read {
                for mapping in &mut self.owned {
                    if mapping.backing == (Backing::Relro { sealed: false })
                        && mapping.range.start >= range.start
                        && mapping.range.end <= applied
                    {
                        mapping.backing = Backing::Relro { sealed: true };
                        if crate::subsystems::linux::trace_enabled() {
                            let read_only =
                                mapping.range.clone().step_by(PAGE_SIZE).all(|address| {
                                    protection_at(address).is_ok_and(|p| {
                                        p.is_some_and(|p| p.read && !p.write && !p.execute)
                                    })
                                });
                            eprintln!(
                                "biblioteca: RELRO selado {:#x} bytes efetivo={read_only}",
                                mapping.range.len()
                            );
                        }
                    }
                }
            }
        }
        Ok(result)
    }

    fn late_code(&self, range: &Range<usize>) -> Option<Range<usize>> {
        let late = |m: &&Mapping| {
            matches!(m.backing, Backing::LateCode { .. })
                && range.start <= m.range.start
                && m.range.end <= range.end
        };
        self.owned.iter().find(late).map(|m| m.range.clone())
    }

    /// The linker finished with a page that code and `PT_GNU_RELRO` share. A
    /// copy of it, with the code still as the admitted file has it, takes its
    /// place at once, so no page is ever written and run.
    fn seal_late_code(&mut self, range: Range<usize>) -> Result<i64, Pending> {
        let mapping = (self.owned.iter()).find(|m| m.range == range);
        let Some((Backing::LateCode { code, data }, Some(view))) =
            mapping.map(|m| (m.backing, m.file.clone()))
        else {
            return Err(Pending("página de código tardio sem arquivo"));
        };
        let ViewSource::File(file) = &view.source else {
            return Err(Pending("página de código tardio sem arquivo"));
        };
        let mut page = vec![0; range.len()];
        let mut verified = vec![0; code];
        if !crate::platforms::memory::copy::read(range.start, &mut page) {
            return Err(Pending("página de código tardio ilegível"));
        }
        std::os::unix::fs::FileExt::read_exact_at(&**file, &mut verified, view.offset)
            .map_err(host)?;
        let inspected = match sealed_code(page, &verified, data) {
            Ok(inspected) => inspected,
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                eprintln!("linux: {error}: {}", String::from_utf8_lossy(&view.name));
                return Ok(-EACCES);
            }
            Err(error) => return Err(host(error)),
        };
        signals::map_code(range.clone(), || {
            // SAFETY: the guest owns this page, and the linker has just given
            // up writing it. The stubs live as long as the mapping.
            let aux = unsafe {
                publish_fixed_code(inspected, range.start, view.offset as usize, range.len())
            }
            .map_err(host)?;
            let aux = aux.map(std::sync::Arc::new);
            self.insert(range, Backing::ExecutableFile, aux, Some(view));
            Ok(0)
        })
    }

    /// Private memory runs only when it repeats code that already runs here, as
    /// the callback trampolines of the Dart VM do (ADR 121): from the start of
    /// a page, byte for byte, and zeros after it. The comparison with the file
    /// leaves out what the loader adapted, which only works in its place.
    fn seal_code_copy(&mut self, range: Range<usize>) -> Result<i64, Pending> {
        let anonymous = |m: &Mapping| {
            m.backing == Backing::Anonymous
                && m.range.start <= range.start
                && range.end <= m.range.end
        };
        if !self.owned.iter().any(anonymous) {
            return Ok(-EACCES);
        }
        let mut copy = vec![0; range.len()];
        if !crate::platforms::memory::copy::read(range.start, &mut copy) {
            return Ok(-EACCES);
        }
        let Some(last) = copy.iter().rposition(|&byte| byte != 0) else {
            return Ok(-EACCES);
        };
        let code = (last + 1).next_multiple_of(4);
        let Some((view, verified)) = self.running_code(&copy[..code]) else {
            return Ok(-EACCES);
        };
        let inspected = match sealed_code(copy, &verified, 0) {
            Ok(inspected) => inspected,
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                return Ok(-EACCES);
            }
            Err(error) => return Err(host(error)),
        };
        signals::map_code(range.clone(), || {
            // SAFETY: the guest owns these pages and asked to stop writing them.
            let aux = unsafe {
                publish_fixed_code(inspected, range.start, view.offset as usize, range.len())
            }
            .map_err(host)?;
            let aux = aux.map(std::sync::Arc::new);
            self.insert(range, Backing::ExecutableFile, aux, Some(view));
            Ok(0)
        })
    }

    /// Where `code` already runs, from the start of a page, and the same bytes
    /// in the file.
    fn running_code(&self, code: &[u8]) -> Option<(FileView, Vec<u8>)> {
        let same = |at: usize, wanted: &[u8]| {
            let mut found = vec![0; wanted.len()];
            crate::platforms::memory::copy::read(at, &mut found) && found == wanted
        };
        let head = &code[..code.len().min(64)];
        let maps = self.owned.iter().filter_map(|m| match &m.file {
            Some(view) if m.backing == Backing::ExecutableFile => Some((m, view)),
            _ => None,
        });
        for (mapping, view) in maps {
            let ViewSource::File(file) = &view.source else {
                continue;
            };
            for at in mapping.range.clone().step_by(PAGE_SIZE) {
                if mapping.range.end - at < code.len()
                    || !same(at, head)
                    || !same(at, code)
                    || !(at..at + code.len())
                        .step_by(PAGE_SIZE)
                        .all(|page| protection_at(page).is_ok_and(|p| p.is_some_and(|p| p.execute)))
                {
                    continue;
                }
                let mut view = view.clone();
                view.offset += (at - mapping.range.start) as u64;
                let mut verified = vec![0; code.len()];
                let read =
                    std::os::unix::fs::FileExt::read_exact_at(&**file, &mut verified, view.offset);
                if read.is_ok() && verified == code {
                    return Some((view, verified));
                }
            }
        }
        None
    }

    pub(in crate::subsystems::linux) fn madvise(&mut self, args: [u64; 6]) -> Result<i64, Pending> {
        let [address, length, advice, ..] = args;
        let advice = advice as i32;
        // A ABI usa um int. O perfil recusa conselhos negativos e não
        // anuncia WIPEONFORK enquanto não oferece duplicação do processo.
        if advice < 0 || advice == MADV_WIPEONFORK {
            return Ok(-EINVAL);
        }
        if address % PAGE_SIZE as u64 != 0 {
            return Ok(-EINVAL);
        }
        let Some(length) = page_align(length) else {
            return Ok(-EINVAL);
        };
        let start = address as usize;
        let Some(end) = start.checked_add(length) else {
            return Ok(-EINVAL);
        };
        if length == 0 {
            return Ok(0);
        }
        let range = start..end;
        let access_pattern = match advice {
            1 => Some(anonymous::Advice::Random),
            2 => Some(anonymous::Advice::Sequential),
            3 => Some(anonymous::Advice::WillNeed),
            _ => None,
        };
        if let Some(access_pattern) = access_pattern {
            return match self.outside(&range)? {
                Outside::Nothing => {
                    // SAFETY: a consulta acima confirmou a posse integral do intervalo.
                    unsafe { anonymous::advise(start, length, access_pattern) }.map_err(host)?;
                    Ok(0)
                }
                Outside::Unmapped => Ok(-ENOMEM),
                Outside::Host => Err(Pending("madvise fora do espaço do convidado")),
            };
        }
        if advice != 4 {
            return Err(Pending("madvise fora do perfil"));
        }
        self.check_unpinned(&range)?;
        let pages = self.image_pages(&range);
        let mut private_index = None;
        if pages.is_empty() {
            match self.outside(&range)? {
                Outside::Unmapped => return Ok(-ENOMEM),
                Outside::Host => return Err(Pending("madvise fora do espaço do convidado")),
                Outside::Nothing => {}
            }
            if let Some(mapping) = self
                .owned
                .iter()
                .find(|m| m.range.start <= start && end <= m.range.end)
                && let Some(FileView {
                    source:
                        ViewSource::Index {
                            _pin: pin,
                            private_file: Some(file),
                            ..
                        },
                    offset,
                    ..
                }) = &mapping.file
            {
                let backed = match mapping.backing {
                    Backing::PendingIndex { backed } => backed,
                    Backing::RecoveryIndex => pin.end,
                    _ => return Ok(-EINVAL),
                };
                if offset
                    .checked_add((end - mapping.range.start) as u64)
                    .is_none_or(|limit| limit > backed)
                {
                    return Ok(-EINVAL);
                }
                private_index = Some((file, offset + (start - mapping.range.start) as u64));
            } else if self.owned.iter().any(|m| {
                m.range.start < end && start < m.range.end && m.backing != Backing::Anonymous
            }) {
                return Err(Pending("MADV_DONTNEED em arquivo fora do perfil"));
            }
        } else {
            let frame = std::ptr::addr_of!(address) as usize;
            if pages.len() != range.len() / PAGE_SIZE
                || !self.image[pages]
                    .iter()
                    .all(|page| page.purpose == ImagePurpose::Stack)
                || !crate::platforms::process::is_initial_thread()
                || end > frame / PAGE_SIZE * PAGE_SIZE
            {
                return Err(Pending(
                    "MADV_DONTNEED fora da parte inativa da pilha inicial",
                ));
            }
        }
        // Uma consulta Mach por região, não por página: o from-space do
        // SemiSpace tem 256 MiB. Toda página precisa estar mapeada.
        let mut runs: Vec<(Range<usize>, Protection)> = Vec::new();
        let mut cursor = start;
        for region in crate::platforms::memory::protections(range.clone()).map_err(host)? {
            let run = start + region.range.start..start + region.range.end;
            if run.start != cursor {
                return Err(Pending("página ausente durante MADV_DONTNEED"));
            }
            let observed = region.protection;
            let protection = match (observed.read, observed.write, observed.execute) {
                (false, false, false) => Protection::None,
                (true, false, false) => Protection::Read,
                (true, true, false) => Protection::ReadWrite,
                _ => return Err(Pending("proteção de página incompatível com MADV_DONTNEED")),
            };
            cursor = run.end;
            if let Some((last, _)) = runs.last_mut().filter(|(_, p)| *p == protection) {
                last.end = run.end;
            } else {
                runs.push((run, protection));
            }
        }
        if cursor != end {
            return Err(Pending("página ausente durante MADV_DONTNEED"));
        }
        for (run, protection) in runs {
            if let Some((file, offset)) = private_index {
                // SAFETY: SPACE holds the private fragment, the inode is
                // pinned against shrinking, and the complete range and
                // page protections were checked above. Re-read the file
                // instead of preserving dirty copy-on-write pages.
                unsafe {
                    file::map(
                        file.as_fd(),
                        Some(run.start),
                        run.len(),
                        (offset + (run.start - start) as u64) as i64,
                        false,
                        protection,
                    )
                }
                .map_err(host)?;
            } else {
                // SAFETY: MAP_FIXED substitui apenas páginas anônimas do convidado.
                // O intervalo e as permissões são os mesmos, e os dados ficam zerados.
                unsafe { anonymous::map(Some(run.start), run.len(), protection) }.map_err(host)?;
            }
        }
        Ok(0)
    }

    pub(in crate::subsystems::linux) fn materialize_array(
        &mut self,
        inode: (u64, u64),
        length: u64,
    ) -> Result<(), Pending> {
        for mapping in &mut self.owned {
            let Backing::PendingIndex { backed } = mapping.backing else {
                continue;
            };
            let Some(FileView {
                source: ViewSource::Index { key, _pin: pin, .. },
                offset,
                ..
            }) = &mapping.file
            else {
                continue;
            };
            let IndexFormat::IcingArray { max_file, .. } = pin.format else {
                continue;
            };
            if *key != inode || length <= backed {
                continue;
            }
            if length > max_file || length % PAGE_SIZE as u64 != 0 {
                return Err(Pending("extensão inválida do índice de pesquisa"));
            }
            // The final growth unit may be larger than the VMA. Only pages
            // in the original mapping may be materialized.
            let length = length.min(pin.end);
            // A partial unmap may have split this view. Offsets are file
            // relative, so a removed or replaced page is never protected.
            let first = backed.saturating_sub(*offset) as usize;
            let last = (length.saturating_sub(*offset) as usize).min(mapping.range.len());
            if first < last {
                // SAFETY: SPACE holds this fragment, FILES has confirmed
                // the length on its pinned inode. Only complete, previously
                // inaccessible pages gain data access. Shrink is excluded.
                unsafe {
                    anonymous::protect(
                        mapping.range.start + first,
                        last - first,
                        Protection::ReadWrite,
                    )
                }
                .map_err(host)?;
            }
            mapping.backing = if last == mapping.range.len() {
                Backing::RecoveryIndex
            } else {
                Backing::PendingIndex { backed: length }
            };
        }
        Ok(())
    }

    pub(in crate::subsystems::linux) fn materialize_header(
        &mut self,
        inode: (u64, u64),
    ) -> Result<(), Pending> {
        for mapping in &mut self.owned {
            if matches!(mapping.backing, Backing::PendingIndex { .. })
                && let Some(FileView {
                    source: ViewSource::Index { key, _pin: pin, .. },
                    ..
                }) = &mapping.file
                && *key == inode
                && pin.format == (IndexFormat::IcingHeader { backed: false })
            {
                // SAFETY: SPACE excludes unmap and replacement. FILES confirmed
                // the pinned inode grew, and truncation remains excluded until
                // this single-page mapping retires. No execute permission.
                unsafe {
                    anonymous::protect(
                        mapping.range.start,
                        mapping.range.len(),
                        Protection::ReadWrite,
                    )
                }
                .map_err(host)?;
                mapping.backing = Backing::RecoveryIndex;
            }
        }
        Ok(())
    }

    pub(in crate::subsystems::linux) fn msync_probe(
        &mut self,
        args: [u64; 6],
    ) -> Result<i64, Pending> {
        let [address, size, flags, ..] = args;
        if address % PAGE_SIZE as u64 != 0 {
            return Ok(-EINVAL);
        }
        const MS_ASYNC: u64 = 1;
        const MS_SYNC: u64 = 4;
        if matches!(flags, MS_ASYNC | MS_SYNC) && size > 0 {
            let start = address as usize;
            let Some(range) = page_align(size)
                .and_then(|size| start.checked_add(size))
                .map(|end| start..end)
            else {
                return Ok(-ENOMEM);
            };
            if self.owned.iter().any(|m| {
                matches!(m.backing, Backing::SharedMemory { .. })
                    && m.range.start <= range.start
                    && range.end <= m.range.end
            }) {
                if flags == MS_ASYNC {
                    return Ok(0); // Linux starts nothing either.
                }
                // SAFETY: the exclusive address-space borrow keeps this shared
                // view mapped until Darwin returns.
                return Ok(match unsafe { file::sync_shared(start, range.len()) } {
                    Ok(()) => 0,
                    Err(_) => -5, // EIO
                });
            }
        }
        if flags == MS_SYNC && size > 0 {
            let start = address as usize;
            let Some(end) = start.checked_add(size as usize) else {
                return Ok(-ENOMEM);
            };
            let Some(mapping) = self
                .owned
                .iter()
                .find(|m| m.range.contains(&start) && end <= m.range.end)
            else {
                return Ok(-ENOMEM);
            };
            if let Some(FileView {
                source:
                    ViewSource::Index {
                        _pin: pin,
                        private_file: None,
                        ..
                    },
                offset,
                ..
            }) = &mapping.file
                && (mapping.backing == Backing::RecoveryIndex
                    || matches!(mapping.backing, Backing::PendingIndex { .. })
                        && matches!(pin.format, IndexFormat::IcingArray { .. }))
                && pin.format != IndexFormat::Wal
            {
                let backed = match mapping.backing {
                    Backing::PendingIndex { backed } => backed,
                    _ => pin.end,
                };
                if offset
                    .checked_add((end - mapping.range.start) as u64)
                    .is_none_or(|limit| limit > backed)
                {
                    return Ok(-EINVAL);
                }
                // SAFETY: the exclusive address-space borrow keeps this entire
                // shared view and its inode pin live until Darwin returns.
                return Ok(match unsafe { file::sync_shared(start, size as usize) } {
                    Ok(()) => 0,
                    Err(_) => -5, // EIO
                });
            }
        }
        if flags != 0 {
            return Err(Pending("msync com sincronização explícita fora do perfil"));
        }
        let start = address as usize;
        let Some(end) = page_align(size).and_then(|size| start.checked_add(size)) else {
            return Ok(-ENOMEM);
        };
        // Com flags zero, Linux consulta as VMAs e não bloqueia em writeback.
        // Ausência na visão do convidado inclui regiões reservadas ao host.
        for page in (start..end).step_by(PAGE_SIZE) {
            if !self.owned.iter().any(|m| m.range.contains(&page))
                && self
                    .image
                    .binary_search_by_key(&page, |p| p.address)
                    .is_err()
            {
                return Ok(-ENOMEM);
            }
        }
        Ok(0)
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

    /// Os nomes pertencem à visão Linux do espaço convidado.
    pub(in crate::subsystems::linux) fn name(&mut self, args: [u64; 6]) -> Result<i64, Pending> {
        let [option, kind, start, len, address, _] = args;
        if option != PR_SET_VMA || kind != PR_SET_VMA_ANON_NAME {
            return Err(Pending("prctl fora do recorte"));
        }
        if start % PAGE_SIZE as u64 != 0 {
            return Ok(-EINVAL);
        }
        let Some(range) = page_align(len).and_then(|len| {
            let start = start as usize;
            Some(start..start.checked_add(len)?)
        }) else {
            return Ok(-EINVAL);
        };
        if range.is_empty() {
            return Ok(0);
        }
        let mut name = Vec::new();
        if address != 0 {
            for index in 0..80 {
                let Some(at) = (address as usize).checked_add(index) else {
                    return Ok(-EFAULT);
                };
                let mut byte = [0];
                if !self.accessible(at, 1, false)?
                    || !crate::platforms::memory::copy::read(at, &mut byte)
                {
                    return Ok(-EFAULT);
                }
                if byte[0] == 0 {
                    break;
                }
                if index == 79 || !(b' '..=b'~').contains(&byte[0]) || b"\\`$[]".contains(&byte[0])
                {
                    return Ok(-EINVAL);
                }
                name.push(byte[0]);
            }
        }
        let named_image;
        let pages = self.image_pages(&range);
        if !pages.is_empty() {
            if pages.len() != range.len() / PAGE_SIZE {
                return Err(Pending("nome cruza a fronteira da imagem"));
            }
            // PT_LOAD de arquivo só permite nomear as páginas inteiramente BSS.
            if !self.image[pages].iter().all(|p| p.bss) {
                return Ok(-EBADF);
            }
            named_image = true;
        } else if self.owned.iter().any(|m| {
            m.range.start < range.end
                && m.range.end > range.start
                && m.backing != Backing::Anonymous
        }) {
            return Ok(-EBADF);
        } else {
            named_image = false;
            match self.outside(&range)? {
                Outside::Nothing => {}
                Outside::Unmapped => return Ok(-ENOMEM),
                Outside::Host => return Err(Pending("prctl fora do espaço do convidado")),
            }
        }
        self.clear_names(&range);
        if named_image && crate::subsystems::linux::trace_enabled() {
            eprintln!(
                "imagem: nome {:#x} {:#x} {}",
                range.start,
                range.len(),
                String::from_utf8_lossy(&name)
            );
        }
        if address != 0 {
            self.names.push((range, name));
        }
        Ok(0)
    }
}
