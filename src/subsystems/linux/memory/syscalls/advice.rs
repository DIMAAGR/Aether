//! Operações sobre uma visão existente. A origem da página determina
//! se o descarte pode remapear dados e se a sincronização atinge o arquivo.
use super::super::mapping::{Backing, FileView, IndexFormat, ViewSource};
use super::super::{AddressSpace, ImagePurpose, Outside, PAGE_SIZE, Pending, host};
use super::{EINVAL, ENOMEM, MADV_WIPEONFORK, PR_SET_VMA, PR_SET_VMA_ANON_NAME, page_align};
use crate::platforms::memory::{Protection, anonymous, file};
use crate::subsystems::linux::errno::{EBADF, EFAULT};
use std::{ops::Range, os::fd::AsFd};

impl AddressSpace {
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
            if let [mapping] = self.overlapping(&range)
                && mapping.range.start <= start
                && end <= mapping.range.end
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
            } else if (self.overlapping(&range).iter()).any(|m| m.backing != Backing::Anonymous) {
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
            let owner = self.mapping_at(start);
            if owner.is_some_and(|m| {
                matches!(m.backing, Backing::SharedMemory { .. }) && range.end <= m.range.end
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
            if flags == MS_SYNC {
                // The checked page-rounded end above bounds the exact index write.
                let end = start + size as usize;
                let Some(mapping) = owner.filter(|m| end <= m.range.end) else {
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
            if !self.owns_page(page) {
                return Ok(-ENOMEM);
            }
        }
        Ok(0)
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
            // Ask for each page of the name once and judge its bytes before
            // the next page: the first fault or bad byte in order answers.
            let mut bytes = [0; 80];
            let mut used = 0;
            loop {
                let Some(at) = (address as usize).checked_add(used) else {
                    return Ok(-EFAULT);
                };
                let part = (PAGE_SIZE - at % PAGE_SIZE).min(bytes.len() - used);
                let part = &mut bytes[used..used + part];
                if !self.accessible(at, part.len(), false)?
                    || !crate::platforms::memory::copy::read(at, part)
                {
                    return Ok(-EFAULT);
                }
                let end = part.iter().position(|&byte| byte == 0);
                let text = &part[..end.unwrap_or(part.len())];
                if (text.iter()).any(|b| !(b' '..=b'~').contains(b) || b"\\`$[]".contains(b)) {
                    return Ok(-EINVAL);
                }
                used += text.len();
                if end.is_some() {
                    break;
                }
                if used == bytes.len() {
                    return Ok(-EINVAL);
                }
            }
            name.extend_from_slice(&bytes[..used]);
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
        } else if (self.overlapping(&range).iter()).any(|m| m.backing != Backing::Anonymous) {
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
