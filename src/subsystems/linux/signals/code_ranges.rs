use super::SIGNAL_WORKER;
use crate::subsystems::linux::Pending;
use std::{
    ops::Range,
    sync::atomic::{
        AtomicUsize,
        Ordering::{Acquire, Relaxed, Release, SeqCst},
    },
};

// O fechamento medido do InputManager ocupou 272 faixas. O inventário do
// M06 projeta pouco mais de 300, incluindo as famílias gráficas opcionais.
const MAX_CODE_RANGES: usize = 512;
const FULL: Pending = Pending("limite de janelas executáveis para sinais");
static EXECUTABLE: CodeRanges = CodeRanges::new();

struct Slot {
    generation: AtomicUsize,
    start: AtomicUsize,
    end: AtomicUsize,
}

impl Slot {
    const fn new() -> Self {
        Self {
            generation: AtomicUsize::new(0),
            start: AtomicUsize::new(0),
            end: AtomicUsize::new(0),
        }
    }

    fn set(&self, range: Range<usize>) {
        let generation = self.generation.load(Relaxed);
        self.generation.store(generation.wrapping_add(1), SeqCst);
        self.start.store(range.start, SeqCst);
        self.end.store(range.end, SeqCst);
        self.generation.store(generation.wrapping_add(2), SeqCst);
    }

    fn containing(&self, pc: usize) -> Option<Range<usize>> {
        let hint = self.start.load(Relaxed);
        if hint == 0 || pc < hint || pc >= self.end.load(Relaxed) {
            return None;
        }
        // Uma entrega pode interromper a própria publicação. Uma geração
        // ímpar ou alterada invalida a leitura, sem espera nem nova tentativa.
        let generation = self.generation.load(SeqCst);
        if generation & 1 != 0 {
            return None;
        }
        let start = self.start.load(SeqCst);
        let end = self.end.load(SeqCst);
        (self.generation.load(SeqCst) == generation && start != 0 && (start..end).contains(&pc))
            .then_some(start..end)
    }
}

struct CodeRanges {
    slots: [Slot; MAX_CODE_RANGES],
    limit: AtomicUsize,
}

impl CodeRanges {
    const fn new() -> Self {
        Self {
            slots: [const { Slot::new() }; MAX_CODE_RANGES],
            limit: AtomicUsize::new(0),
        }
    }

    // Os escritores são serializados pelo SPACE. O limite publicado só
    // inclui índices válidos, inclusive quando há lacunas após um unmap.
    fn vacant(&self) -> Result<usize, Pending> {
        let limit = self.limit.load(Relaxed);
        if limit < self.slots.len() {
            return Ok(limit);
        }
        self.slots
            .iter()
            .position(|slot| slot.start.load(Relaxed) == 0)
            .ok_or(FULL)
    }

    fn put(&self, index: usize, range: Range<usize>) {
        self.slots[index].set(range);
        if index == self.limit.load(Relaxed) {
            self.limit.store(index + 1, Release);
        }
    }

    fn map<T>(
        &self,
        range: Range<usize>,
        operation: impl FnOnce() -> Result<T, Pending>,
    ) -> Result<T, Pending> {
        let index = self.vacant()?;
        let mapped = operation()?;
        self.put(index, range);
        Ok(mapped)
    }

    fn add_all(&self, ranges: impl ExactSizeIterator<Item = Range<usize>>) -> Result<(), Pending> {
        let limit = self.limit.load(Relaxed);
        let occupied = self.slots[..limit]
            .iter()
            .filter(|slot| slot.start.load(Relaxed) != 0)
            .count();
        if ranges.len() > self.slots.len() - occupied {
            return Err(FULL);
        }
        for range in ranges {
            self.put(
                self.vacant().expect("capacidade das faixas verificada"),
                range,
            );
        }
        Ok(())
    }

    fn unmap(
        &self,
        piece: &Range<usize>,
        operation: impl FnOnce() -> Result<(), Pending>,
    ) -> Result<(), Pending> {
        let limit = self.limit.load(Relaxed);
        let (index, original) = self.slots[..limit]
            .iter()
            .enumerate()
            .find_map(|(index, slot)| {
                let end = slot.end.load(Relaxed);
                let start = slot.start.load(Relaxed);
                (start != 0 && start <= piece.start && piece.end <= end)
                    .then_some((index, start..end))
            })
            .ok_or(Pending("munmap RX sem faixa de sinais"))?;
        let left = original.start..piece.start;
        let right = piece.end..original.end;
        let extra = if !left.is_empty() && !right.is_empty() {
            Some(self.vacant()?)
        } else {
            None
        };
        // Revoga o trecho antes do host. Em caso de falha, o mapeamento e
        // sua faixa original continuam válidos. O chamador já detém SPACE.
        let surviving = match (left.is_empty(), right.is_empty()) {
            (false, _) => left,
            (true, false) => right.clone(),
            (true, true) => 0..0,
        };
        self.slots[index].set(surviving);
        if let Some(extra) = extra {
            self.put(extra, right);
        }
        if let Err(error) = operation() {
            if let Some(extra) = extra {
                self.slots[extra].set(0..0);
            }
            self.slots[index].set(original);
            self.limit.store(limit, Release);
            return Err(error);
        }
        let limit = self.limit.load(Relaxed);
        if self.slots[limit - 1].start.load(Relaxed) == 0 {
            let last = self.slots[..limit]
                .iter()
                .rposition(|slot| slot.start.load(Relaxed) != 0);
            self.limit.store(last.map_or(0, |i| i + 1), Release);
        }
        Ok(())
    }

    fn get(&self, pc: usize) -> Option<Range<usize>> {
        self.slots[..self.limit.load(Acquire)]
            .iter()
            .find_map(|slot| slot.containing(pc))
    }
}

pub(in crate::subsystems::linux) fn map_code<T>(
    range: Range<usize>,
    operation: impl FnOnce() -> Result<T, Pending>,
) -> Result<T, Pending> {
    if SIGNAL_WORKER.load(Relaxed) {
        EXECUTABLE.map(range, operation)
    } else {
        operation()
    }
}

pub(in crate::subsystems::linux) fn add_codes(
    ranges: impl ExactSizeIterator<Item = Range<usize>>,
) -> Result<(), Pending> {
    if SIGNAL_WORKER.load(Relaxed) {
        EXECUTABLE.add_all(ranges)
    } else {
        Ok(())
    }
}

pub(in crate::subsystems::linux) fn unmap_code(
    piece: &Range<usize>,
    operation: impl FnOnce() -> Result<(), Pending>,
) -> Result<(), Pending> {
    if SIGNAL_WORKER.load(Relaxed) {
        EXECUTABLE.unmap(piece, operation)
    } else {
        operation()
    }
}

pub(super) fn code_range(pc: usize) -> Option<Range<usize>> {
    EXECUTABLE.get(pc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saturates_before_touching_guest_memory_and_reuses_a_slot() {
        let table = CodeRanges::new();
        let range = |i| (i + 1) * 0x10000..(i + 1) * 0x10000 + 0xc000;
        let last = MAX_CODE_RANGES - 1;
        table.add_all((0..last).map(range)).unwrap();
        assert_eq!(table.add_all((last..last + 2).map(range)), Err(FULL));
        assert_eq!(table.get(range(last).start), None);
        table.map(range(last), || Ok(())).unwrap();
        assert_eq!(table.get(range(last).start), Some(range(last)));
        assert_eq!(table.get(range(last).end), None);
        assert_eq!(
            table.map(range(last + 1), || panic!("mmap ran")),
            Err::<(), _>(FULL)
        );
        let hole = range(0).start + 0x4000..range(0).end - 0x4000;
        assert_eq!(table.unmap(&hole, || panic!("munmap ran")), Err(FULL));
        assert_eq!(table.get(hole.start), Some(range(0)));

        table.unmap(&range(1), || Ok(())).unwrap();
        assert_eq!(table.get(range(1).start), None);
        table.map(range(last + 1), || Ok(())).unwrap();
        assert_eq!(table.get(range(last + 1).start), Some(range(last + 1)));
        assert_eq!(table.limit.load(Relaxed), MAX_CODE_RANGES);
    }

    #[test]
    fn publishes_after_mapping_and_restores_ranges_on_unmap_failure() {
        let table = CodeRanges::new();
        let failed = Err(Pending("host error"));
        let original = 0x4000..0x10000;
        let hole = 0x8000..0xc000;
        assert_eq!(table.map(original.clone(), || failed), failed);
        assert_eq!(table.limit.load(Relaxed), 0);
        table
            .map(original.clone(), || {
                assert_eq!(table.get(original.start), None);
                Ok(())
            })
            .unwrap();

        assert_eq!(
            table.unmap(&hole, || {
                assert_eq!(table.get(hole.start), None);
                assert_eq!(table.get(original.start), Some(0x4000..0x8000));
                assert_eq!(table.get(hole.end), Some(0xc000..0x10000));
                failed
            }),
            failed
        );
        assert_eq!(table.get(hole.start), Some(original));
        table.unmap(&hole, || Ok(())).unwrap();
        table.map(hole.clone(), || Ok(())).unwrap();
        assert_eq!(table.get(hole.start), Some(hole));
        assert_eq!(table.get(0xc000), Some(0xc000..0x10000));
        for range in [0xc000..0x10000, 0x8000..0xc000, 0x4000..0x8000] {
            table.unmap(&range, || Ok(())).unwrap();
        }
        assert_eq!(table.limit.load(Relaxed), 0);
    }

    #[test]
    fn skips_a_slot_when_a_signal_interrupts_its_writer() {
        let table = CodeRanges::new();
        table
            .add_all([0x4000..0x8000, 0x8000..0xc000].into_iter())
            .unwrap();
        table.slots[0].generation.store(3, SeqCst);
        assert_eq!(table.get(0x4000), None);
        assert_eq!(table.get(0x8000), Some(0x8000..0xc000));
    }

    #[test]
    fn parallel_readers_observe_only_coherent_ranges_during_reuse() {
        let table = CodeRanges::new();
        let first = 0x4000..0x10000;
        let second = 0x8000..0x14000;
        let barrier = std::sync::Barrier::new(3);
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    barrier.wait();
                    for _ in 0..100_000 {
                        if let Some(observed) = table.get(0xc000) {
                            assert!(observed == first || observed == second, "{observed:?}");
                        }
                        assert_eq!(table.get(0x2000), None);
                    }
                });
            }
            barrier.wait();
            for _ in 0..50_000 {
                for range in [&first, &second] {
                    table.map(range.clone(), || Ok(())).unwrap();
                    table.unmap(range, || Ok(())).unwrap();
                }
            }
        });
    }
}
