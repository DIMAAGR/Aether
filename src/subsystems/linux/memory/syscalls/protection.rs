//! Transições de permissão e selagem. Só este caminho de mprotect deve
//! decidir quando uma cópia privada pode ser publicada como código.
use super::super::mapping::{Backing, FileView, Mapping, ViewSource};
use super::super::{AddressSpace, Outside, PAGE_SIZE, Pending, host};
use super::{
    EINVAL, ENOMEM, PROT_ARM64, PROT_EXEC, PROT_GROWSDOWN, PROT_GROWSUP, PROT_READ, PROT_WRITE,
    data_protection, page_align,
};
use crate::platforms::memory::{Protection, anonymous, protection_at};
use crate::platforms::thread_pointer::{publish_fixed_code, sealed_code};
use crate::subsystems::linux::errno::EACCES;
use crate::subsystems::linux::signals;
use std::ops::Range;

impl AddressSpace {
    /// O despacho distingue erros do convidado (Ok com errno negativo)
    /// de uma capacidade ausente (Pending). Ambos encerram o percurso.
    /// Só o sucesso do prefixo autoriza tocar na página seguinte.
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
            // Guest errors are negative return values inside Ok. The ?
            // operator only propagates Pending. Do not seal a later page
            // after the prefix was refused, or mask its errno with a second
            // failure. The suffix is subject to the same ordering rule.
            let prefix = self.mprotect(part(range.start, page.start))?;
            if prefix != 0 {
                return Ok(prefix);
            }
            let sealed = self.seal_late_code(page.clone())?;
            if sealed != 0 {
                return Ok(sealed);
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
        let protection = match data_protection(prot) {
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
}
