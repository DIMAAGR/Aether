use super::mapping::Backing;
use super::{AddressSpace, Pending};
use std::ops::Range;

impl AddressSpace {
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
            .owned
            .iter()
            .find(|m| m.range.contains(&sp) && m.backing == Backing::Anonymous)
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
        if self
            .thread_mappings
            .iter()
            .any(|r| r.start < range.end && range.start < r.end)
        {
            return Err(Pending("clone: reserva de pilha já em uso"));
        }
        self.thread_mappings.push(range.clone());
        Ok(range)
    }

    pub(in crate::subsystems::linux) fn unpin_thread_mapping(&mut self, range: &Range<usize>) {
        self.thread_mappings.retain(|r| r != range);
    }

    pub(super) fn check_thread_backing(&self, range: &Range<usize>) -> Result<(), Pending> {
        if self
            .thread_mappings
            .iter()
            .any(|r| r.start < range.end && range.start < r.end)
        {
            return Err(Pending("memória pertence à pilha ou TLS de thread ativa"));
        }
        Ok(())
    }

    pub(super) fn check_unpinned(&self, range: &Range<usize>) -> Result<(), Pending> {
        if self.stack_conflicts(range, None) {
            Err(Pending("pilha de sinais ainda registrada"))
        } else {
            Ok(())
        }
    }
}
