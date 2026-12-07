//! Operações de memória Linux AArch64 do bootstrap Bionic (AET-015).
//!
//! O convidado enxerga os intervalos que criou por `mmap` e as páginas
//! publicadas pelo loader para operações de proteção. O resto do
//! processo, inclusive o próprio Aether, aparece como não mapeado quando o host
//! também não o mapeia. Quando o host mapeia, a operação fica fora do recorte:
//! o worker para sem executá-la, em vez de devolver um erro inventado.
//!
//! Erros de argumento seguem a ordem das validações do Linux
//! (`arch/arm64/kernel/sys.c`, `mm/mmap.c`, `mm/mprotect.c`, `mm/madvise.c`).
//! `PROT_EXEC` em memória anônima é negado com `EACCES` para preservar W^X:
//! é diferença registrada, porque o Android de referência aceita.

use super::Pending;
use crate::platforms::memory::residency::ResidentPages;
use crate::platforms::memory::{anonymous, protection_at};
use std::ops::Range;
use std::os::unix::fs::MetadataExt;

mod mapping;
pub(super) use mapping::FileMapping;
use mapping::{Backing, Mapping};
mod image;
pub(crate) use image::{ImagePage, ImagePurpose};
mod pins;
mod syscalls;
pub(super) use syscalls::{MMAP, MPROTECT, MREMAP, MUNMAP, PRCTL};

/// Página que o Bionic recebe em `AT_PAGESZ` e que estas operações aplicam.
pub const PAGE_SIZE: usize = 16384;

/// Mapeamentos anônimos administrados pelo convidado e páginas de imagem
/// autorizadas pelo loader. Só os primeiros aceitam `munmap` e `MAP_FIXED`.
#[derive(Debug, Default)]
pub(super) struct AddressSpace {
    owned: Vec<Mapping>,
    image: Vec<ImagePage>,
    stacks: Vec<Range<usize>>,
    thread_mappings: Vec<Range<usize>>,
    names: Vec<(Range<usize>, Vec<u8>)>,
    check_art_address_space: bool,
    initial_sp: usize,
    observed_rss_peak: usize,
}

/// Parte de `range` fora do espaço do convidado.
enum Outside {
    /// Tudo pertence ao convidado.
    Nothing,
    /// Nenhum mapeamento do host toca a parte restante.
    Unmapped,
    /// O host mapeia parte do intervalo.
    Host,
}

fn host(error: std::io::Error) -> Pending {
    eprintln!("linux: falha do host: {error}");
    Pending("operação de memória recusada pelo host")
}

impl AddressSpace {
    pub(super) const fn new() -> Self {
        Self {
            owned: Vec::new(),
            image: Vec::new(),
            stacks: Vec::new(),
            thread_mappings: Vec::new(),
            names: Vec::new(),
            check_art_address_space: false,
            initial_sp: 0,
            observed_rss_peak: 0,
        }
    }

    pub(super) fn check_art_address_space(&mut self) {
        self.check_art_address_space = true;
    }

    pub(super) fn initial_sp(&self) -> Option<usize> {
        (self.initial_sp != 0).then_some(self.initial_sp)
    }

    pub(super) fn virtual_size(&self) -> usize {
        self.image.len() * PAGE_SIZE + self.owned.iter().map(|m| m.range.len()).sum::<usize>()
    }

    pub(super) fn residency(&mut self) -> Result<(Range<usize>, ResidentPages, usize), Pending> {
        let image = self
            .image
            .chunk_by(|a, b| a.address + PAGE_SIZE == b.address)
            .map(|pages| pages[0].address..pages.last().unwrap().address + PAGE_SIZE);
        let mut ranges: Vec<_> = image
            .chain(self.owned.iter().map(|m| m.range.clone()))
            .collect();
        ranges.sort_unstable_by_key(|r| r.start);
        let extent = ranges
            .first()
            .zip(ranges.last())
            .map(|(first, last)| first.start..last.end)
            .ok_or(Pending("procfs: espaço convidado vazio"))?;
        let mut pages = ResidentPages::default();
        // A saída Mach fica no host. Reutiliza um buffer por snapshot.
        let mut buffer = vec![0; 4096];
        for range in ranges {
            // SAFETY: só imagens publicadas e mapeamentos com posse vigente.
            // O lock do espaço impede alterações durante a amostragem.
            unsafe { pages.count(range, &mut buffer) }.map_err(host)?;
        }
        let rss = (pages.internal + pages.external) * PAGE_SIZE;
        self.observed_rss_peak = self.observed_rss_peak.max(rss);
        Ok((extent, pages, self.observed_rss_peak))
    }

    pub(super) fn views(&self) -> Result<Vec<super::procfs::Map>, Pending> {
        use super::procfs::Map;
        let mut result = Vec::new();
        for pages in self.image.chunk_by(|a, b| {
            a.address + PAGE_SIZE == b.address
                && a.purpose == b.purpose
                && match (&a.image, &b.image) {
                    (Some((an, ao)), Some((bn, bo))) => an == bn && *ao + PAGE_SIZE as u64 == *bo,
                    (None, None) => true,
                    _ => false,
                }
        }) {
            let first = &pages[0];
            let start = first.address;
            let end = pages.last().unwrap().address + PAGE_SIZE;
            let stack = first.purpose == ImagePurpose::Stack;
            let (name, offset) = first.image.as_ref().map_or(
                (if stack { b"[stack]".as_slice() } else { b"" }, 0),
                |(name, offset)| (name.as_bytes(), *offset),
            );
            self.describe_range(&mut result, start..end, Map::new(name, offset, 0, 0, false))?;
        }
        for mapping in &self.owned {
            let shared = mapping.backing == Backing::SharedReadOnlyFile;
            let view = if let Some(f) = &mapping.file {
                let stat = f.file.metadata().map_err(host)?;
                Map::new(&f.name, f.offset, stat.dev(), stat.ino(), shared)
            } else {
                Map::new(b"", 0, 0, 0, shared)
            };
            self.describe_range(&mut result, mapping.range.clone(), view)?;
        }
        result.sort_unstable_by_key(|m| m.range.start);
        Ok(result)
    }

    fn describe_range(
        &self,
        result: &mut Vec<super::procfs::Map>,
        range: Range<usize>,
        view: super::procfs::Map,
    ) -> Result<(), Pending> {
        // Mach VM só é consultado dentro dos intervalos publicados. A resposta
        // já vem recortada ao intervalo e não leva nomes nem endereços do host.
        for region in crate::platforms::memory::protections(range.clone()).map_err(host)? {
            let start = range.start + region.range.start;
            let end = range.start + region.range.end;
            let mut points = vec![start, end];
            for (named, _) in &self.names {
                points.extend(
                    [named.start, named.end]
                        .into_iter()
                        .filter(|p| start < *p && *p < end),
                );
            }
            points.sort_unstable();
            points.dedup();
            for pair in points.windows(2) {
                let mut row = view.clone();
                row.range = pair[0]..pair[1];
                row.protection = region.protection.to_string();
                if let Some((_, name)) = self.names.iter().find(|(r, _)| r.contains(&pair[0])) {
                    row.name = [b"[anon:", name.as_slice(), b"]"].concat();
                } else if row.name.starts_with(b"/") {
                    row.offset += (pair[0] - range.start) as u64;
                }
                result.push(row);
            }
        }
        Ok(())
    }

    pub(super) fn initial_stack_size(&self) -> Option<u64> {
        let pages = self
            .image
            .iter()
            .filter(|page| matches!(page.purpose, ImagePurpose::Stack))
            .count();
        (pages != 0).then_some(pages as u64 * PAGE_SIZE as u64)
    }

    fn outside(&self, range: &Range<usize>) -> Result<Outside, Pending> {
        let mut cursor = range.start;
        let mut gaps = Vec::new();
        for Mapping { range: owned, .. } in &self.owned {
            if owned.end <= cursor || owned.start >= range.end {
                continue;
            }
            if owned.start > cursor {
                gaps.push(cursor..owned.start);
            }
            cursor = cursor.max(owned.end);
        }
        if cursor < range.end {
            gaps.push(cursor..range.end);
        }
        if gaps.is_empty() {
            return Ok(Outside::Nothing);
        }
        for gap in gaps {
            if !anonymous::is_free(gap.start, gap.len()).map_err(host)? {
                return Ok(Outside::Host);
            }
        }
        Ok(Outside::Unmapped)
    }

    // Valida a origem e a proteção efetiva enquanto SPACE impede alterações
    // concorrentes no mapa. Imagens publicadas têm vida útil da sessão.
    pub(super) fn accessible(&self, at: usize, len: usize, write: bool) -> Result<bool, Pending> {
        let Some(end) = at.checked_add(len) else {
            return Ok(false);
        };
        let Some(stop) = end.checked_next_multiple_of(PAGE_SIZE) else {
            return Ok(false);
        };
        for page in (at / PAGE_SIZE * PAGE_SIZE..stop).step_by(PAGE_SIZE) {
            let owned = self.owned.iter().any(|m| m.range.contains(&page))
                || self
                    .image
                    .binary_search_by_key(&page, |p| p.address)
                    .is_ok();
            if !owned
                || !protection_at(page)
                    .map_err(host)?
                    .is_some_and(|p| if write { p.write } else { p.read })
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    // Futex precisa de uma palavra residente com acesso atômico. Este perfil
    // usa anon e páginas copiadas pelo loader, sem a possibilidade de SIGBUS
    // decorrente de truncar um arquivo mapeado.
    pub(super) fn atomic_word(&self, at: usize, write: bool) -> Result<bool, Pending> {
        let page = at / PAGE_SIZE * PAGE_SIZE;
        let anonymous = self
            .owned
            .iter()
            .any(|m| m.range.contains(&page) && m.backing == Backing::Anonymous)
            || self
                .image
                .binary_search_by_key(&page, |p| p.address)
                .is_ok();
        Ok(at % 4 == 0 && anonymous && self.accessible(at, 4, write)?)
    }
}

#[cfg(test)]
mod tests {
    use super::syscalls::{
        EACCES, EBADF, EFAULT, EINVAL, ENOMEM, MAP_ANONYMOUS, MAP_FIXED, MAP_PRIVATE, MREMAP_FIXED,
        MREMAP_MAYMOVE, PR_SET_VMA, PROT_EXEC, PROT_READ, PROT_WRITE,
    };
    use super::*;

    const RW: u64 = PROT_READ | PROT_WRITE;
    const ANON: u64 = MAP_PRIVATE | MAP_ANONYMOUS;

    fn call(
        op: fn(&mut AddressSpace, [u64; 6]) -> Result<i64, Pending>,
        s: &mut AddressSpace,
        a: &[u64],
    ) -> i64 {
        let mut args = [0; 6];
        args[..a.len()].copy_from_slice(a);
        op(s, args).unwrap()
    }

    #[test]
    fn guest_ranges_track_mapping_protection_and_release() {
        crate::shared::testing::isolated(
            module_path!(),
            "guest_ranges_track_mapping_protection_and_release",
            || {
                let mut s = AddressSpace::new();
                let p = PAGE_SIZE as u64;
                let a = call(
                    AddressSpace::mmap,
                    &mut s,
                    &[0, 3 * p, 0, ANON, u64::MAX, 0],
                );
                assert!(a > 0 && a as u64 % p == 0);
                let a = a as u64;
                assert_eq!(call(AddressSpace::mprotect, &mut s, &[a + p, p, RW]), 0);
                assert_eq!(
                    call(
                        AddressSpace::mmap,
                        &mut s,
                        &[a + p, 1, PROT_READ, ANON | MAP_FIXED, u64::MAX, 0]
                    ),
                    (a + p) as i64
                );
                assert_eq!(call(AddressSpace::munmap, &mut s, &[a + p, p]), 0);
                assert_eq!(
                    s.owned.iter().map(|m| m.range.clone()).collect::<Vec<_>>(),
                    [
                        a as usize..(a + p) as usize,
                        (a + 2 * p) as usize..(a + 3 * p) as usize
                    ]
                );
                assert_eq!(
                    call(AddressSpace::mprotect, &mut s, &[a, 2 * p, PROT_READ]),
                    -ENOMEM
                );
                let observed = |at: u64| {
                    crate::platforms::memory::protection_at(at as usize)
                        .unwrap()
                        .unwrap()
                        .to_string()
                };
                assert_eq!(observed(a), "r--");
                assert_eq!(
                    call(AddressSpace::mprotect, &mut s, &[a + p, 2 * p, 0]),
                    -ENOMEM
                );
                assert_eq!(observed(a + 2 * p), "---");
                assert_eq!(call(AddressSpace::name, &mut s, &[PR_SET_VMA, 0, a, 1]), 0);
                assert_eq!(call(AddressSpace::munmap, &mut s, &[a, 3 * p]), 0);
                assert!(s.owned.is_empty());
            },
        );
    }

    #[test]
    fn dontneed_zeroes_mixed_runs_and_keeps_their_protection() {
        let mut s = AddressSpace::new();
        let p = PAGE_SIZE as u64;
        let a = call(
            AddressSpace::mmap,
            &mut s,
            &[0, 4 * p, RW, ANON, u64::MAX, 0],
        ) as u64;
        for page in 0..4 {
            // SAFETY: a página pertence ao mapeamento RW recém-criado.
            unsafe { *((a + page * p) as *mut u8) = 0x5a };
        }
        assert_eq!(
            call(AddressSpace::mprotect, &mut s, &[a + p, p, PROT_READ]),
            0
        );
        assert_eq!(call(AddressSpace::mprotect, &mut s, &[a + 2 * p, p, 0]), 0);
        assert_eq!(call(AddressSpace::madvise, &mut s, &[a, 4 * p, 4]), 0);
        let observed = |at: u64| {
            crate::platforms::memory::protection_at(at as usize)
                .unwrap()
                .unwrap()
                .to_string()
        };
        assert_eq!(
            [
                observed(a),
                observed(a + p),
                observed(a + 2 * p),
                observed(a + 3 * p)
            ],
            ["rw-", "r--", "---", "rw-"]
        );
        // SAFETY: páginas legíveis do mesmo mapeamento.
        unsafe {
            assert_eq!(*(a as *const u8), 0);
            assert_eq!(*((a + p) as *const u8), 0);
            assert_eq!(*((a + 3 * p) as *const u8), 0);
        }
        assert_eq!(call(AddressSpace::munmap, &mut s, &[a + p, p]), 0);
        assert_eq!(call(AddressSpace::madvise, &mut s, &[a, 4 * p, 4]), -ENOMEM);
        assert_eq!(call(AddressSpace::munmap, &mut s, &[a, 4 * p]), 0);
    }

    #[test]
    fn linux_argument_errors_come_before_the_profile() {
        let mut s = AddressSpace::new();
        let p = PAGE_SIZE as u64;
        assert_eq!(
            call(AddressSpace::mmap, &mut s, &[0, 0, RW, ANON, u64::MAX, 0]),
            -EINVAL
        );
        assert_eq!(
            call(
                AddressSpace::mmap,
                &mut s,
                &[0, p, RW, MAP_ANONYMOUS, u64::MAX, 0]
            ),
            -EINVAL
        );
        assert_eq!(
            call(AddressSpace::mmap, &mut s, &[0, p, RW, ANON, u64::MAX, 1]),
            -EINVAL
        );
        assert_eq!(
            call(
                AddressSpace::mmap,
                &mut s,
                &[1, p, RW, ANON | MAP_FIXED, u64::MAX, 0]
            ),
            -EINVAL
        );
        assert_eq!(call(AddressSpace::mprotect, &mut s, &[1, p, RW]), -EINVAL);
        assert_eq!(call(AddressSpace::mprotect, &mut s, &[p, 0, 0x40]), 0);
        assert_eq!(call(AddressSpace::munmap, &mut s, &[1, p]), -EINVAL);
        assert_eq!(call(AddressSpace::munmap, &mut s, &[p, 0]), -EINVAL);
        assert_eq!(
            call(
                AddressSpace::mmap,
                &mut s,
                &[0, p, RW | PROT_EXEC, ANON, u64::MAX, 0]
            ),
            -EACCES
        );
        assert!(s.owned.is_empty());
    }

    #[test]
    fn mremap_moves_guest_pages_and_checks_the_source_first() {
        crate::shared::testing::isolated(
            module_path!(),
            "mremap_moves_guest_pages_and_checks_the_source_first",
            || {
                let mut s = AddressSpace::new();
                let p = PAGE_SIZE as u64;
                let fixed = MREMAP_MAYMOVE | MREMAP_FIXED;
                let r = call(
                    AddressSpace::mmap,
                    &mut s,
                    &[0, 4 * p, 0, ANON, u64::MAX, 0],
                ) as u64;
                let a = call(AddressSpace::mmap, &mut s, &[0, p, RW, ANON, u64::MAX, 0]) as u64;
                assert_eq!(
                    call(AddressSpace::mremap, &mut s, &[a, p, p, fixed, r + p]),
                    (r + p) as i64
                );
                assert_eq!(
                    call(AddressSpace::mremap, &mut s, &[a, p, p, fixed, r]),
                    -EFAULT
                );
                assert_eq!(
                    call(
                        AddressSpace::mremap,
                        &mut s,
                        &[r, p, p, MREMAP_FIXED, r + p]
                    ),
                    -EINVAL
                );
                assert_eq!(
                    call(
                        AddressSpace::mremap,
                        &mut s,
                        &[r, 2 * p, 2 * p, fixed, r + p]
                    ),
                    -EINVAL
                );
                assert!(s.mremap([r, p, 2 * p, fixed, r + 2 * p, 0]).is_err());
                assert_eq!(
                    s.owned.iter().map(|r| r.range.len()).sum::<usize>(),
                    4 * PAGE_SIZE
                );
                assert_eq!(call(AddressSpace::munmap, &mut s, &[r, 4 * p]), 0);
                assert!(s.owned.is_empty());
            },
        );
    }

    #[test]
    fn host_memory_is_outside_the_guest() {
        let mut s = AddressSpace::new();
        let host = vec![0u8; 4 * PAGE_SIZE];
        let at = (host.as_ptr() as u64).next_multiple_of(PAGE_SIZE as u64);
        let p = PAGE_SIZE as u64;
        assert!(s.munmap([at, p, 0, 0, 0, 0]).is_err());
        assert!(s.mprotect([at, p, PROT_READ, 0, 0, 0]).is_err());
        assert!(s.mmap([at, p, RW, ANON | MAP_FIXED, u64::MAX, 0]).is_err());
        assert_eq!(s.mmap([0, p, RW, MAP_PRIVATE, 3, 0]).unwrap(), -EBADF);
        assert_eq!(host[PAGE_SIZE], 0);
    }
}

#[cfg(test)]
mod image_tests {
    use super::syscalls::{EACCES, PR_SET_VMA, PROT_READ};
    use super::*;
    use crate::platforms::memory::{Protection, Reservation, protection_at};

    #[test]
    fn procfs_only_observes_authorized_guest_regions() {
        let mut host_only = Reservation::new(PAGE_SIZE).unwrap();
        host_only
            .load(0..PAGE_SIZE, 0, &[42], Protection::ReadWrite)
            .unwrap();
        let mut space = AddressSpace::new();
        let start = space
            .mmap([0, PAGE_SIZE as u64, 3, 0x22, u64::MAX, 0])
            .unwrap() as usize;
        let view = space.views().unwrap();
        assert_eq!(view.len(), 1);
        assert_eq!(view[0].range, start..start + PAGE_SIZE);
        assert!(!view[0].range.contains(&host_only.base()));
        assert_eq!(view[0].protection, "rw-");
        let (extent, resident, _) = space.residency().unwrap();
        assert_eq!(extent, start..start + PAGE_SIZE);
        assert_eq!(resident.internal, 0);
        // SAFETY: a faixa é RW e possui uma página que segue sob controle do teste.
        unsafe { std::ptr::write_volatile(start as *mut u8, 42) };
        let (_, resident, peak) = space.residency().unwrap();
        assert_eq!(
            (resident.internal, resident.internal_dirty, peak),
            (1, 1, PAGE_SIZE)
        );
        assert_eq!(
            space.munmap([start as u64, PAGE_SIZE as u64, 0, 0, 0, 0]),
            Ok(0)
        );
        assert!(space.views().unwrap().is_empty());
    }

    #[test]
    fn protects_guest_image_by_purpose_and_seal() {
        crate::shared::testing::isolated(
            module_path!(),
            "protects_guest_image_by_purpose_and_seal",
            || {
                let p = PAGE_SIZE;
                let mut image = Reservation::new(5 * p).unwrap();
                for (i, protection) in [
                    Protection::ReadWrite,
                    Protection::ReadWrite,
                    Protection::ReadExecute,
                    Protection::Read,
                ]
                .into_iter()
                .enumerate()
                {
                    image
                        .load(i * p..(i + 1) * p, i * p, &[], protection)
                        .unwrap();
                }
                let base = image.base();
                let mut space = AddressSpace::new();
                space
                    .publish_image(vec![
                        ImagePage {
                            address: base,
                            purpose: ImagePurpose::Data,
                            bss: true,
                            image: None,
                        },
                        ImagePage {
                            address: base + p,
                            purpose: ImagePurpose::Relro { sealed: false },
                            bss: false,
                            image: None,
                        },
                        ImagePage {
                            address: base + 2 * p,
                            purpose: ImagePurpose::Code,
                            bss: false,
                            image: None,
                        },
                        ImagePage {
                            address: base + 3 * p,
                            purpose: ImagePurpose::ReadOnly,
                            bss: false,
                            image: None,
                        },
                    ])
                    .unwrap();
                let args = |offset: usize, len: usize, prot| {
                    [(base + offset) as u64, len as u64, prot, 0, 0, 0]
                };
                let observed = |offset| protection_at(base + offset).unwrap().unwrap().to_string();
                assert_eq!(space.mprotect(args(0, 2 * p, PROT_READ)).unwrap(), 0);
                assert_eq!(observed(0), "r--");
                assert_eq!(observed(p), "r--");
                assert_eq!(space.mprotect(args(0, 2 * p, 3)).unwrap(), -EACCES);
                assert_eq!(observed(0), "r--");
                assert_eq!(space.mprotect(args(0, p, 3)).unwrap(), 0);
                assert_eq!(observed(0), "rw-");
                assert_eq!(space.mprotect(args(0, p, 7)).unwrap(), -EACCES);
                assert_eq!(space.mprotect(args(2 * p, p, 3)).unwrap(), -EACCES);
                assert_eq!(observed(2 * p), "r-x");
                assert_eq!(space.mprotect(args(3 * p, p, 3)).unwrap(), -EACCES);
                assert_eq!(observed(3 * p), "r--");
                assert!(space.mprotect(args(3 * p, 2 * p, PROT_READ)).is_err());
                assert!(space.munmap(args(0, p, 0)).is_err());
                assert!(
                    space
                        .mmap([base as u64, p as u64, 3, 0x32, u64::MAX, 0])
                        .is_err()
                );
                assert_eq!(
                    space
                        .name([PR_SET_VMA, 0, base as u64, p as u64, 0, 0])
                        .unwrap(),
                    0
                );
                assert_eq!(
                    space
                        .name([PR_SET_VMA, 0, (base + p) as u64, p as u64, 0, 0])
                        .unwrap(),
                    -9
                );
                assert_eq!(observed(4 * p), "---");
                image.release().unwrap();
            },
        );
    }
}
