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
//! é diferença registrada, porque o Android de referência aceita. A exceção é
//! a cópia fiel de código já admitido neste processo (ADR 121).

use super::Pending;
use crate::platforms::memory::{anonymous, protection_at};
use std::ops::Range;

// First SQLite WAL index block, two guest pages on this profile.
pub(super) const RECOVERY_INDEX_BYTES: u64 = crate::core::contracts::bytes::kibibytes(32);
mod access;
pub(super) use access::{read_control, write_control};
mod mapping;
use mapping::{Backing, Mapping};
pub(super) use mapping::{FileMapping, IndexFormat, IndexPin, MappingSource};
mod image;
pub(crate) use image::{ImagePage, ImagePurpose};
mod pins;
mod syscalls;
pub(super) use syscalls::{MMAP, MPROTECT, MREMAP, MUNMAP, PRCTL};
mod observation;

pub use crate::subsystems::guest_abi::PAGE_SIZE;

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

    /// The parts of `range` that no owned mapping covers, in order. Starts at
    /// the first mapping that ends after `range.start` and stops at the first
    /// that begins at or after its end, since `owned` is sorted without overlap.
    fn gaps(&self, range: &Range<usize>) -> Vec<Range<usize>> {
        let mut cursor = range.start;
        let mut gaps = Vec::new();
        let first = self.owned.partition_point(|m| m.range.end <= range.start);
        for Mapping { range: owned, .. } in &self.owned[first..] {
            if owned.start >= range.end {
                break;
            }
            if owned.start > cursor {
                gaps.push(cursor..owned.start);
            }
            cursor = cursor.max(owned.end);
        }
        if cursor < range.end {
            gaps.push(cursor..range.end);
        }
        gaps
    }

    fn outside(&self, range: &Range<usize>) -> Result<Outside, Pending> {
        let gaps = self.gaps(range);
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
        // The page must still fit a single receiver fragment. Adjacent
        // mappings cannot authorize a range that straddles the boundary.
        self.mapping_at(address).is_some_and(|mapping| {
            address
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

    /// The owned mapping that contains `address`, in O(log n). `owned` is
    /// sorted by start without overlap (`insert` removes its range first),
    /// so the ends are sorted as well.
    fn mapping_at(&self, address: usize) -> Option<&Mapping> {
        let at = self.owned.partition_point(|m| m.range.end <= address);
        self.owned.get(at).filter(|m| m.range.start <= address)
    }

    fn owns_page(&self, page: usize) -> bool {
        self.mapping_at(page).is_some()
            || self
                .image
                .binary_search_by_key(&page, |p| p.address)
                .is_ok()
    }

    pub(super) fn shared_file_word(&self, at: usize) -> bool {
        self.mapping_at(at)
            .is_some_and(|mapping| mapping.backing == Backing::SharedReadOnlyFile)
    }

    // Futex precisa de uma palavra residente com acesso atômico. Este perfil
    // usa anon e páginas copiadas pelo loader, sem a possibilidade de SIGBUS
    // decorrente de truncar um arquivo mapeado.
    pub(super) fn atomic_word(&self, at: usize, write: bool) -> Result<bool, Pending> {
        let page = at / PAGE_SIZE * PAGE_SIZE;
        let anonymous = self
            .mapping_at(page)
            .is_some_and(|m| m.backing == Backing::Anonymous)
            || self
                .image
                .binary_search_by_key(&page, |p| p.address)
                .is_ok();
        Ok(at % 4 == 0 && anonymous && self.accessible(at, 4, write)?)
    }

    /// A word of a writable private file view, such as the `.data` of a
    /// library mapped by the linker. Linux waits on it as on private memory.
    /// Without the wait, a contended lock there becomes a busy loop. A view
    /// the guest cannot write has no waker in this process and stays refused.
    pub(super) fn private_file_word(&self, at: usize) -> Result<bool, Pending> {
        Ok(at % 4 == 0
            && self
                .mapping_at(at)
                .is_some_and(|m| m.backing == Backing::PrivateFile)
            && self.accessible(at, 4, true)?)
    }
}

#[cfg(test)]
mod private_file_tests {
    use super::*;
    use crate::platforms::memory::Protection;
    use crate::subsystems::linux::{SPACE, threads::futex};
    use std::os::fd::AsFd;

    const WAIT: u64 = 128;
    const WAKE: u64 = 129;
    const REQUEUE: u64 = 131;

    fn view(name: &str, protection: Protection) -> usize {
        let path = std::env::temp_dir().join(format!("aether-{name}-{}", std::process::id()));
        std::fs::write(&path, vec![0; PAGE_SIZE]).unwrap();
        let file = std::fs::File::open(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        // SAFETY: no fixed address, so Darwin picks an unused range.
        let at = unsafe {
            crate::platforms::memory::file::map(file.as_fd(), None, PAGE_SIZE, 0, false, protection)
        }
        .unwrap();
        SPACE.lock().unwrap_or_else(|e| e.into_inner()).insert(
            at..at + PAGE_SIZE,
            Backing::PrivateFile,
            None,
            None,
        );
        at
    }

    fn call(at: usize, op: u64, value: u64, time: u64, other: usize) -> i64 {
        let Ok(result) = futex([at as u64, op, value, time, other as u64, 0]) else {
            panic!("futex operation outside the profile");
        };
        result
    }

    #[test]
    fn a_contended_word_in_a_library_data_page_sleeps_until_its_wake() {
        let at = view("futex-data", Protection::ReadWrite);
        assert_eq!(call(at, WAIT, 1, 0, 0), -11, "stale value");
        assert_eq!(call(at + 2, WAIT, 0, 0, 0), -22, "misaligned word");
        let waiter = std::thread::spawn(move || call(at, WAIT, 0, 0, 0));
        while call(at, WAKE, 1, 0, 0) == 0 {
            assert!(!waiter.is_finished(), "the wait returned without a wake");
            std::thread::yield_now();
        }
        assert_eq!(waiter.join().unwrap(), 0);
        // The same word can be the source and the target of a requeue.
        let waiter = std::thread::spawn(move || call(at, WAIT, 0, 0, 0));
        while call(at, REQUEUE, 0, 1, at + 64) == 0 {
            assert!(!waiter.is_finished(), "the wait returned without a wake");
            std::thread::yield_now();
        }
        assert_eq!(call(at, WAKE, 1, 0, 0), 0);
        assert_eq!(call(at + 64, WAKE, 1, 0, 0), 1);
        assert_eq!(waiter.join().unwrap(), 0);
    }

    #[test]
    fn a_private_view_the_guest_cannot_write_is_still_refused() {
        let at = view("futex-readonly", Protection::Read);
        assert_eq!(call(at, WAIT, 0, 0, 0), -14);
        assert_eq!(call(at, REQUEUE, 0, 1, at), -14);
    }
}

#[cfg(test)]
mod lookup_tests {
    use super::*;

    // Deterministic xorshift, so a failure names its sequence.
    fn next(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    fn invariant(space: &AddressSpace) {
        for pair in space.owned.windows(2) {
            assert!(pair[0].range.start < pair[0].range.end);
            assert!(pair[0].range.end <= pair[1].range.start, "{:?}", pair);
        }
    }

    fn linear(space: &AddressSpace, address: usize) -> Option<Range<usize>> {
        space
            .owned
            .iter()
            .find(|m| m.range.contains(&address))
            .map(|m| m.range.clone())
    }

    #[test]
    fn binary_lookup_matches_the_linear_scan_through_inserts_and_removes() {
        const PAGES: usize = 512;
        let base = 1 << 32;
        let mut space = AddressSpace::new();
        let mut state = 0x9e37_79b9_7f4a_7c15;
        for step in 0..4000 {
            let start = (next(&mut state) as usize) % PAGES;
            let len = 1 + (next(&mut state) as usize) % 24;
            let range = base + start * PAGE_SIZE..base + (start + len).min(PAGES) * PAGE_SIZE;
            let backing = if next(&mut state) % 3 == 0 {
                Backing::SharedReadOnlyFile
            } else {
                Backing::Anonymous
            };
            if next(&mut state) % 3 == 0 {
                space.remove(&range);
            } else {
                space.insert(range, backing, None, None);
            }
            invariant(&space);
            if step % 50 == 0 {
                // Every page, plus the gaps before the first and after the last.
                for page in
                    (base - 2 * PAGE_SIZE..base + (PAGES + 2) * PAGE_SIZE).step_by(PAGE_SIZE)
                {
                    for address in [page, page + 1, page + PAGE_SIZE - 1] {
                        let found = space.mapping_at(address).map(|m| m.range.clone());
                        assert_eq!(
                            found,
                            linear(&space, address),
                            "step {step} address {address:#x}"
                        );
                        assert_eq!(space.owns_page(page), linear(&space, page).is_some());
                        let shared = space.owned.iter().any(|m| {
                            m.range.contains(&address) && m.backing == Backing::SharedReadOnlyFile
                        });
                        assert_eq!(space.shared_file_word(address), shared);
                    }
                }
            }
        }
        assert!(!space.owned.is_empty());
    }

    // The scan `outside` used before build 45, kept as the reference.
    fn linear_gaps(space: &AddressSpace, range: &Range<usize>) -> Vec<Range<usize>> {
        let mut cursor = range.start;
        let mut gaps = Vec::new();
        for m in &space.owned {
            if m.range.end <= cursor || m.range.start >= range.end {
                continue;
            }
            if m.range.start > cursor {
                gaps.push(cursor..m.range.start);
            }
            cursor = cursor.max(m.range.end);
        }
        if cursor < range.end {
            gaps.push(cursor..range.end);
        }
        gaps
    }

    #[test]
    fn windowed_gaps_match_the_linear_scan() {
        const PAGES: usize = 256;
        let base = 1 << 32;
        let mut space = AddressSpace::new();
        let mut state = 0x2545_f491_4f6c_dd1d;
        for step in 0..3000 {
            let start = (next(&mut state) as usize) % PAGES;
            let len = 1 + (next(&mut state) as usize) % 16;
            let range = base + start * PAGE_SIZE..base + (start + len).min(PAGES) * PAGE_SIZE;
            if next(&mut state) % 3 == 0 {
                space.remove(&range);
            } else {
                space.insert(range, Backing::Anonymous, None, None);
            }
            // Ranges that start and end in gaps, inside mappings, on their
            // edges, before the first and after the last, and empty ones.
            for _ in 0..20 {
                let a = (next(&mut state) as usize) % (PAGES + 8);
                let b = a + (next(&mut state) as usize) % 40;
                let probe =
                    base - 4 * PAGE_SIZE + a * PAGE_SIZE..base - 4 * PAGE_SIZE + b * PAGE_SIZE;
                assert_eq!(
                    space.gaps(&probe),
                    linear_gaps(&space, &probe),
                    "step {step} {probe:x?}"
                );
            }
        }
        // A fully covered range has no gap; an empty range has none either.
        let page = |n: usize| base + n * PAGE_SIZE;
        let mut space = AddressSpace::new();
        space.insert(page(0)..page(4), Backing::Anonymous, None, None);
        space.insert(page(4)..page(6), Backing::Anonymous, None, None);
        assert!(space.gaps(&(page(1)..page(6))).is_empty());
        assert!(space.gaps(&(page(3)..page(3))).is_empty());
        let gaps = space.gaps(&(page(5)..page(8)));
        assert_eq!((gaps.len(), gaps.first()), (1, Some(&(page(6)..page(8)))));
    }

    #[test]
    fn remove_splits_only_the_mappings_it_meets() {
        let mut space = AddressSpace::new();
        let page = |n: usize| (1 << 32) + n * PAGE_SIZE;
        for (a, b) in [(0, 4), (4, 8), (10, 12), (20, 30)] {
            space.insert(page(a)..page(b), Backing::Anonymous, None, None);
        }
        space.remove(&(page(2)..page(11)));
        let ranges: Vec<_> = space.owned.iter().map(|m| m.range.clone()).collect();
        assert_eq!(
            ranges,
            [page(0)..page(2), page(11)..page(12), page(20)..page(30)]
        );
        // A range in a gap, and one past the last mapping, change nothing.
        space.remove(&(page(14)..page(16)));
        space.remove(&(page(40)..page(41)));
        assert_eq!(space.owned.len(), 3);
        space.remove(&(page(0)..page(100)));
        assert!(space.owned.is_empty());
        assert!(space.mapping_at(page(1)).is_none());
    }

    #[test]
    fn lookups_still_refuse_gaps_partial_ranges_file_words_and_the_tail() {
        // Addresses the host does not map: a refusal here can only come
        // from the guest bookkeeping.
        let page = |n: usize| (1 << 40) + n * PAGE_SIZE;
        let mut space = AddressSpace::new();
        space.insert(page(0)..page(2), Backing::Anonymous, None, None);
        space.insert(page(4)..page(6), Backing::SharedReadOnlyFile, None, None);
        // A gap between mappings and an address after the last one.
        assert!(!space.owns_page(page(3)));
        assert!(!space.owns_page(page(6)));
        assert!(!space.accessible(page(3), 8, false).unwrap());
        assert!(!space.accessible(page(6) + 16, 4, true).unwrap());
        // A range that starts in a mapping and runs into the gap.
        assert!(!space.accessible(page(2) - 8, 16, false).unwrap());
        // A futex word in a file mapping, and one past the end.
        assert!(space.shared_file_word(page(4) + 8));
        assert!(!space.atomic_word(page(4) + 8, false).unwrap());
        assert!(!space.atomic_word(page(7), false).unwrap());
        assert!(!space.shared_file_word(page(6)));
    }

    /// The measured cost of both searches is in AET-150.
    #[test]
    fn owned_lookup_agrees_with_a_linear_scan() {
        let mut space = AddressSpace::new();
        let base = 1usize << 32;
        // Every other page is mapped, so each probe sits on a boundary.
        for i in 0..256 {
            let start = base + 2 * i * PAGE_SIZE;
            space.insert(start..start + PAGE_SIZE, Backing::Anonymous, None, None);
        }
        for page in 0..=512 {
            for address in [base + page * PAGE_SIZE - 1, base + page * PAGE_SIZE] {
                let scan = space.owned.iter().any(|m| m.range.contains(&address));
                assert_eq!(space.owns_page(address), scan, "{address:#x}");
            }
        }
        assert!(space.owns_page(base) && !space.owns_page(base + PAGE_SIZE));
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
    fn a_late_page_runs_only_after_the_linker_seals_it() {
        crate::shared::testing::isolated(
            module_path!(),
            "a_late_page_runs_only_after_the_linker_seals_it",
            || {
                const RET: [u8; 4] = 0xd65f_03c0u32.to_le_bytes();
                const SVC: [u8; 4] = 0xd400_0001u32.to_le_bytes();
                let p = PAGE_SIZE;
                let mut bytes = vec![0; 2 * p];
                bytes[..4].copy_from_slice(&RET);
                let file = crate::platforms::memory::file::anonymous(2 * p as u64).unwrap();
                std::os::unix::fs::FileExt::write_all_at(&file, &bytes, 0).unwrap();
                let file = std::sync::Arc::new(file);
                let late = crate::platforms::thread_pointer::CodeSegment {
                    offset: 0,
                    size: 4,
                    data: 0,
                };
                let is = |at: usize, wanted: &str| {
                    protection_at(at).unwrap().unwrap().to_string() == wanted
                };
                let mut space = AddressSpace::new();
                let mut load = |late| {
                    let free = space.mmap([0, 2 * p as u64, 0, 0x22, u64::MAX, 0]).unwrap() as u64;
                    let at = space.map([free, 2 * p as u64, 3, 0x12, 9, 0], |_| {
                        Some(mapping::MappingSource::File(mapping::FileMapping {
                            file: file.clone(),
                            relro: None,
                            late,
                            name: b"/lib.so".as_slice().into(),
                        }))
                    });
                    assert_eq!(at, Ok(free as i64));
                    free as usize
                };
                let (good, moved, call, plain) =
                    (load(Some(late)), load(Some(late)), load(Some(late)), load(None));
                // What the linker would leave: a relocated word after the code,
                // code that is not the one in the file, and a system call.
                // SAFETY: all of them are writable pages of this test.
                unsafe {
                    ((good + 8) as *mut u64).write(0x7000_1234);
                    (moved as *mut [u8; 4]).write(SVC);
                    ((call + 8) as *mut [u8; 4]).write(SVC);
                }
                let mut seal = |at: usize| space.mprotect([at as u64, 2 * p as u64, 1, 0, 0, 0]);
                assert!(is(good, "rw-"));
                assert_eq!(seal(good), Ok(0));
                assert!(is(good, "r-x"));
                assert!(is(good + p, "r--"));
                // SAFETY: the page holds `ret` and the word above.
                unsafe {
                    std::mem::transmute::<usize, extern "C" fn()>(good)();
                    assert_eq!(((good + 8) as *const u64).read(), 0x7000_1234);
                }
                for refused in [moved, call] {
                    assert_eq!(seal(refused), Ok(-EACCES));
                    assert!(is(refused, "rw-"));
                }
                // Without a place that the host has published, it is data.
                assert_eq!(seal(plain), Ok(0));
                assert!(is(plain, "r--"));
                // Sealed is for good.
                let write = space.mprotect([good as u64, p as u64, 3, 0, 0, 0]);
                assert_ne!(write, Ok(0));
                assert!(is(good, "r-x"));
            },
        );
    }

    #[test]
    fn a_copy_runs_only_when_it_is_code_already_admitted() {
        crate::shared::testing::isolated(
            module_path!(),
            "a_copy_runs_only_when_it_is_code_already_admitted",
            || {
                const RET: [u8; 4] = 0xd65f_03c0u32.to_le_bytes();
                const NOP: [u8; 4] = 0xd503_201fu32.to_le_bytes();
                let p = PAGE_SIZE;
                // The second page of a library, admitted through the linker's path.
                let mut bytes = vec![0; p];
                for word in bytes.chunks_exact_mut(4) {
                    word.copy_from_slice(&NOP);
                }
                bytes[8..12].copy_from_slice(&RET);
                let file = crate::platforms::memory::file::anonymous(p as u64).unwrap();
                std::os::unix::fs::FileExt::write_all_at(&file, &bytes, 0).unwrap();
                let late = crate::platforms::thread_pointer::CodeSegment {
                    offset: 0,
                    size: p,
                    data: 0,
                };
                let is = |at: usize, wanted: &str| {
                    protection_at(at).unwrap().unwrap().to_string() == wanted
                };
                let mut space = AddressSpace::new();
                let library = space.mmap([0, p as u64, 0, 0x22, u64::MAX, 0]).unwrap() as u64;
                let file = std::sync::Arc::new(file);
                let source = |_| {
                    Some(mapping::MappingSource::File(mapping::FileMapping {
                        file: file.clone(),
                        relro: None,
                        late: Some(late),
                        name: b"/lib.so".as_slice().into(),
                    }))
                };
                assert_eq!(
                    space.map([library, p as u64, 3, 0x12, 9, 0], source),
                    Ok(library as i64)
                );
                let page = |space: &mut AddressSpace, bytes: &[u8]| {
                    // Data follows, as in the trampolines of the Dart VM.
                    let at = space.mmap([0, 2 * p as u64, 3, 0x22, u64::MAX, 0]).unwrap() as usize;
                    // SAFETY: a writable page of this test, larger than `bytes`.
                    unsafe {
                        std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len());
                    }
                    at
                };
                let run = |space: &mut AddressSpace, at: usize, prot| {
                    space.mprotect([at as u64, p as u64, prot, 0, 0, 0])
                };
                // Before the library is admitted, its bytes are only data.
                let early = page(&mut space, &bytes);
                assert_eq!(run(&mut space, early, 5), Ok(-EACCES));
                assert_eq!(run(&mut space, library as usize, 1), Ok(0));
                assert!(is(library as usize, "r-x"));

                let whole = page(&mut space, &bytes);
                let start = page(&mut space, &bytes[..12]);
                for copy in [whole, start] {
                    assert_eq!(run(&mut space, copy, 5), Ok(0));
                    assert!(is(copy, "r-x"));
                    assert!(is(copy + p, "rw-"));
                    // SAFETY: the page holds two `nop` and `ret`.
                    unsafe { std::mem::transmute::<usize, extern "C" fn()>(copy)() };
                    // It is code for good.
                    assert_eq!(run(&mut space, copy, 3), Ok(-EACCES));
                }

                let mut changed = bytes.clone();
                changed[4..8].copy_from_slice(&RET);
                let mut tail = bytes[..12].to_vec();
                tail.extend([0; 4]);
                tail.extend(RET);
                for refused in [&changed[..], &tail, &bytes[4..], &[]] {
                    let at = page(&mut space, refused);
                    assert_eq!(run(&mut space, at, 5), Ok(-EACCES));
                    assert!(is(at, "rw-"));
                }
                // Never writable and executable, even with the right bytes.
                let at = page(&mut space, &bytes);
                assert_eq!(run(&mut space, at, 7), Ok(-EACCES));
                assert!(is(at, "rw-"));
            },
        );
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
