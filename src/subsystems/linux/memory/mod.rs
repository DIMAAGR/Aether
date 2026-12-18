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
use crate::platforms::memory::{anonymous, protection_at};
use std::ops::Range;

// First SQLite WAL index block, two guest pages on this profile.
pub(super) const RECOVERY_INDEX_BYTES: u64 = 32 * 1024;
mod mapping;
use mapping::{Backing, Mapping};
pub(super) use mapping::{FileMapping, IndexPin, MappingSource};
mod image;
pub(crate) use image::{ImagePage, ImagePurpose};
mod pins;
mod syscalls;
pub(super) use syscalls::{MMAP, MPROTECT, MREMAP, MUNMAP, PRCTL};
mod observation;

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
    shared_waits: std::collections::BTreeMap<usize, usize>,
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
            shared_waits: std::collections::BTreeMap::new(),
            names: Vec::new(),
            check_art_address_space: false,
            initial_sp: 0,
            observed_rss_peak: 0,
        }
    }

    pub(super) fn check_art_address_space(&mut self) {
        self.check_art_address_space = true;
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

    pub(super) fn binder_receiver_at(
        &self,
        address: usize,
        file: &std::sync::Arc<std::fs::File>,
        offset: usize,
    ) -> bool {
        self.owned.iter().any(|mapping| {
            mapping.range.start <= address
                && address
                    .checked_add(PAGE_SIZE)
                    .is_some_and(|end| end <= mapping.range.end)
                && mapping.backing == Backing::BinderReceiver
                && mapping.file.as_ref().is_some_and(|view| {
                    matches!(&view.source, mapping::ViewSource::File(source) if std::sync::Arc::ptr_eq(source, file))
                        && view
                            .offset
                            .checked_add((address - mapping.range.start) as u64)
                            == Some(offset as u64)
                })
        })
    }

    /// Copy ART's encoded string (including its terminator) to the worker's
    /// nonmovable heap. Both ends must be in private guest anonymous mappings.
    pub(super) fn copy_encoded_string(
        &self,
        destination: usize,
        source: usize,
        count: usize,
    ) -> Result<i64, Pending> {
        self.copy_string_bytes(destination, source, count, true)
    }

    pub(super) fn copy_string_bytes(
        &self,
        destination: usize,
        source: usize,
        count: usize,
        terminated: bool,
    ) -> Result<i64, Pending> {
        use crate::platforms::memory::copy;
        if !(1..=i32::MAX as usize).contains(&count) {
            return Ok(-22);
        }
        for (address, write) in [(destination, true), (source, false)] {
            let Some(end) = address.checked_add(count) else {
                return Ok(-14);
            };
            // ART can span adjacent guest VMAs. Validate every fragment
            // under SPACE before writing, including the terminating byte.
            let mut cursor = address;
            let first = self.owned.partition_point(|m| m.range.end <= address);
            for mapping in &self.owned[first..] {
                if mapping.range.start > cursor || mapping.backing != Backing::Anonymous {
                    break;
                }
                cursor = mapping.range.end;
                if cursor >= end {
                    break;
                }
            }
            if cursor < end || !self.accessible(address, count, write)? {
                eprintln!(
                    "charset: denied guest range write={write} covered={}",
                    cursor >= end
                );
                return Ok(-14);
            }
        }
        let mut last = [0u8];
        if terminated && (!copy::read(source + count - 1, &mut last) || last[0] != 0) {
            return Ok(-14);
        }
        // ART owns two distinct buffers. Reject aliases before the first write.
        if destination < source + count && source < destination + count {
            return Ok(-22);
        }
        let mut buffer = vec![0; count.min(PAGE_SIZE)];
        for offset in (0..count).step_by(buffer.len()) {
            let len = buffer.len().min(count - offset);
            let chunk = &mut buffer[..len];
            if !copy::read(source + offset, chunk) {
                return Ok(-14);
            }
            // SAFETY: SPACE pins the checked guest ranges. The temporary is
            // owned by the host and cannot alias either range.
            if !unsafe { copy::write(destination + offset, chunk) } {
                return Ok(-14);
            }
        }
        Ok(0)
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
        let start = at / PAGE_SIZE * PAGE_SIZE;
        #[cfg(feature = "coalesced-guest-memory-diagnostics")]
        if stop - start > PAGE_SIZE
            && (start..stop)
                .step_by(PAGE_SIZE)
                .all(|page| self.owns_page(page))
            && let Ok(regions) = crate::platforms::memory::protections(start..stop)
        {
            let mut covered = 0;
            for region in regions {
                let effective = region.effective_protection();
                if region.range.start != covered
                    || (if write {
                        !effective.write
                    } else {
                        !effective.read
                    })
                {
                    return Ok(false);
                }
                covered = region.range.end;
            }
            return Ok(covered == stop - start);
        }
        for page in (start..stop).step_by(PAGE_SIZE) {
            if !self.owns_page(page)
                || !protection_at(page)
                    .map_err(host)?
                    .is_some_and(|p| if write { p.write } else { p.read })
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn owns_page(&self, page: usize) -> bool {
        self.owned.iter().any(|m| m.range.contains(&page))
            || self
                .image
                .binary_search_by_key(&page, |p| p.address)
                .is_ok()
    }

    pub(super) fn shared_file_word(&self, at: usize) -> bool {
        self.owned.iter().any(|mapping| {
            mapping.range.contains(&at) && mapping.backing == Backing::SharedReadOnlyFile
        })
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
        EINVAL, ENOMEM, MAP_ANONYMOUS, MAP_FIXED, MAP_PRIVATE, MREMAP_FIXED, MREMAP_MAYMOVE,
        PR_SET_VMA, PROT_EXEC, PROT_READ, PROT_WRITE,
    };
    use super::*;
    use crate::subsystems::linux::errno::{EACCES, EBADF, EFAULT};

    const RW: u64 = PROT_READ | PROT_WRITE;
    const ANON: u64 = MAP_PRIVATE | MAP_ANONYMOUS;

    #[test]
    fn shared_wait_pins_mapping_until_the_last_wait_exits() {
        crate::shared::testing::isolated(
            module_path!(),
            "shared_wait_pins_mapping_until_the_last_wait_exits",
            || {
                let space = &crate::subsystems::linux::SPACE;
                let page = PAGE_SIZE as u64;
                let address = space
                    .lock()
                    .unwrap()
                    .mmap([0, page, PROT_READ, ANON, u64::MAX, 0])
                    .unwrap() as u64;
                let first = AddressSpace::pin_shared_wait(space.lock().unwrap(), address as usize);
                let second = AddressSpace::pin_shared_wait(space.lock().unwrap(), address as usize);
                assert!(
                    space
                        .lock()
                        .unwrap()
                        .mprotect([address, page, RW, 0, 0, 0])
                        .is_err()
                );
                drop(first);
                assert!(
                    space
                        .lock()
                        .unwrap()
                        .munmap([address, page, 0, 0, 0, 0])
                        .is_err()
                );
                drop(second);
                assert_eq!(
                    space.lock().unwrap().munmap([address, page, 0, 0, 0, 0]),
                    Ok(0)
                );
            },
        );
    }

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
    fn encoded_string_copy_validates_both_guest_ranges_before_writing() {
        crate::shared::testing::isolated(
            module_path!(),
            "encoded_string_copy_validates_both_guest_ranges_before_writing",
            || {
                use crate::platforms::memory::copy;
                let mut space = AddressSpace::new();
                let size = 5 * PAGE_SIZE;
                let address = call(
                    AddressSpace::mmap,
                    &mut space,
                    &[0, (2 * size) as u64, RW, ANON, u64::MAX, 0],
                );
                assert!(address > 0);
                let source = address as usize;
                let destination = source + size;
                let mut input = vec![0x42; size];
                // SAFETY: the mapping above is exclusively owned by this test.
                assert!(unsafe { copy::write(source, &input) });
                assert_eq!(
                    space.copy_encoded_string(destination, source, size),
                    Ok(-14)
                );
                input[size - 1] = 0;
                // SAFETY: same mapped source.
                assert!(unsafe { copy::write(source, &input) });
                let foreign = input.as_ptr() as usize;
                for (dst, src) in [
                    (foreign, source),
                    (destination, foreign),
                    (usize::MAX, source),
                ] {
                    assert_eq!(space.copy_encoded_string(dst, src, size), Ok(-14));
                }
                assert_eq!(space.copy_encoded_string(source + 1, source, size), Ok(-22));
                assert_eq!(
                    call(
                        AddressSpace::mprotect,
                        &mut space,
                        &[
                            (destination + size - PAGE_SIZE) as u64,
                            PAGE_SIZE as u64,
                            PROT_READ
                        ]
                    ),
                    0
                );
                assert_eq!(
                    space.copy_encoded_string(destination, source, size),
                    Ok(-14)
                );
                let mut output = vec![0; size];
                assert!(copy::read(destination, &mut output));
                assert!(output.iter().all(|&b| b == 0));
                assert_eq!(
                    call(
                        AddressSpace::mprotect,
                        &mut space,
                        &[
                            (destination + size - PAGE_SIZE) as u64,
                            PAGE_SIZE as u64,
                            RW
                        ]
                    ),
                    0
                );
                assert_eq!(space.copy_encoded_string(destination, source, size), Ok(0));
                assert!(copy::read(destination, &mut output));
                assert_eq!(output, input);
                // Fragment the guest metadata without changing the host
                // mapping. A hole or foreign backing must fail before byte 0.
                let middle = destination + PAGE_SIZE..destination + 2 * PAGE_SIZE;
                space.remove(&middle);
                input[0] = 0x41;
                // SAFETY: the test still exclusively owns the source.
                assert!(unsafe { copy::write(source, &input) });
                assert_eq!(
                    space.copy_encoded_string(destination, source, size),
                    Ok(-14)
                );
                space.insert(middle.clone(), Backing::BinderReceiver, None, None);
                assert_eq!(
                    space.copy_encoded_string(destination, source, size),
                    Ok(-14)
                );
                assert!(copy::read(destination, &mut output));
                assert_eq!(output[0], 0x42);
                space.insert(middle, Backing::Anonymous, None, None);
                assert_eq!(space.copy_encoded_string(destination, source, size), Ok(0));
                assert!(copy::read(destination, &mut output));
                assert_eq!(output, input);
                assert_eq!(
                    call(
                        AddressSpace::munmap,
                        &mut space,
                        &[source as u64, (2 * size) as u64]
                    ),
                    0
                );
            },
        );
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
    use super::syscalls::{PR_SET_VMA, PROT_READ};
    use super::*;
    use crate::platforms::memory::{Protection, Reservation, protection_at};
    use crate::subsystems::linux::errno::EACCES;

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
                let mut image = Reservation::new(6 * p).unwrap();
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
                image
                    .load(5 * p..6 * p, 5 * p, &[], Protection::ReadWrite)
                    .unwrap();
                let base = image.base();
                let mut space = AddressSpace::new();
                space
                    .publish_image(
                        vec![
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
                                purpose: ImagePurpose::Code(base + 2 * p),
                                bss: false,
                                image: None,
                            },
                            ImagePage {
                                address: base + 3 * p,
                                purpose: ImagePurpose::ReadOnly,
                                bss: false,
                                image: None,
                            },
                            ImagePage {
                                address: base + 5 * p,
                                purpose: ImagePurpose::Stack,
                                bss: false,
                                image: None,
                            },
                        ],
                        base + 6 * p - 16,
                    )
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
