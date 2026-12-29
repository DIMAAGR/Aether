use super::mapping::Backing;
use super::{AddressSpace, Pending};
use std::ops::Range;

pub(in crate::subsystems::linux) struct SharedWaitPin(usize);

impl Drop for SharedWaitPin {
    fn drop(&mut self) {
        let mut space = crate::subsystems::linux::SPACE
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let count = space
            .shared_waits
            .get_mut(&self.0)
            .expect("shared wait pin");
        *count -= 1;
        if *count == 0 {
            space.shared_waits.remove(&self.0);
        }
    }
}

impl AddressSpace {
    pub(in crate::subsystems::linux) fn pin_shared_wait(
        mut space: std::sync::MutexGuard<'static, Self>,
        at: usize,
    ) -> SharedWaitPin {
        *space.shared_waits.entry(at).or_default() += 1;
        SharedWaitPin(at)
    }

    pub(in crate::subsystems::linux) fn pin_stack(&mut self, range: Range<usize>) {
        self.stacks.push(range);
    }

    pub(in crate::subsystems::linux) fn unpin_stack(&mut self, range: &Range<usize>) {
        self.stacks.retain(|entry| entry != range);
    }

    pub(in crate::subsystems::linux) fn stack_conflicts(
        &self,
        range: &Range<usize>,
        keep: Option<&Range<usize>>,
    ) -> bool {
        self.stacks
            .iter()
            .any(|entry| Some(entry) != keep && entry.start < range.end && range.start < entry.end)
    }

    pub(in crate::subsystems::linux) fn pin_thread_mapping(
        &mut self,
        sp: usize,
        tls: usize,
        parent_tid: usize,
        child_tid: usize,
    ) -> Result<Range<usize>, Pending> {
        let Some(mapping) = self
            .mapping_at(sp)
            .filter(|m| m.backing == Backing::Anonymous)
        else {
            return Err(Pending("clone sem reserva anônima própria"));
        };
        let range = mapping.range.clone();
        let contains = |at: usize, size: usize| {
            at >= range.start && at.checked_add(size).is_some_and(|end| end <= range.end)
        };
        if sp % 16 != 0
            || tls % 16 != 0
            || !contains(sp, 16)
            || !contains(tls, 16)
            || !contains(parent_tid, 4)
            || !contains(child_tid, 4)
            || !self.accessible(sp, 16, true)?
            || !self.accessible(tls, 16, true)?
            || !self.atomic_word(parent_tid, true)?
            || !self.atomic_word(child_tid, true)?
        {
            return Err(Pending("clone: pilha, TID ou TLS fora da reserva RW"));
        }
        let at = self
            .thread_position(&range)
            .ok_or(Pending("clone: reserva de pilha já em uso"))?;
        self.thread_mappings.insert(at, range.clone());
        Ok(range)
    }

    pub(in crate::subsystems::linux) fn unpin_thread_mapping(&mut self, range: &Range<usize>) {
        let at = self
            .thread_mappings
            .partition_point(|r| r.start < range.start);
        if self.thread_mappings.get(at) == Some(range) {
            self.thread_mappings.remove(at);
        }
    }

    // Only pin_thread_mapping inserts, always at a free position. Disjoint
    // reservations ordered by start are also ordered by end, so only the
    // first reservation reaching past range.start can block insertion.
    fn thread_position(&self, range: &Range<usize>) -> Option<usize> {
        let at = self
            .thread_mappings
            .partition_point(|r| r.end <= range.start);
        self.thread_mappings
            .get(at)
            .is_none_or(|r| r.start >= range.end)
            .then_some(at)
    }

    pub(super) fn check_thread_backing(&self, range: &Range<usize>) -> Result<(), Pending> {
        self.thread_position(range)
            .map(|_| ())
            .ok_or(Pending("memória pertence à pilha ou TLS de thread ativa"))
    }

    pub(super) fn check_unpinned(&self, range: &Range<usize>) -> Result<(), Pending> {
        if self.stack_conflicts(range, None) {
            Err(Pending("pilha de sinais ainda registrada"))
        } else if self.shared_waits.range(range.clone()).next().is_some() {
            Err(Pending("mapeamento compartilhado com espera futex ativa"))
        } else {
            Ok(())
        }
    }
}
