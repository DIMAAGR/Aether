//! The processes lmkd knows, the order it would end them in, and how many it
//! ended. Ported from `lmkd.cpp`.
use crate::android::binder::refusal::note;
use crate::platforms::process_identity::{ProcessIdentity, Usage};
use std::{
    collections::{BTreeMap, btree_map::Entry},
    io,
};

pub(super) const MIN_ADJ: i32 = -1000;
pub(super) const MAX_ADJ: i32 = 1000;
/// From here down the user notices the loss, so one large process goes instead
/// of several small ones.
const PERCEPTIBLE_ADJ: i32 = 200;
const MAX_COUNTED_ADJ: usize = 32;

/// What the registry needs from a process.
pub(super) trait Process {
    fn usage(&self) -> io::Result<Usage>;
    fn kill(&self) -> io::Result<()>;
    fn is_alive(&self) -> bool;
}

impl Process for ProcessIdentity {
    fn usage(&self) -> io::Result<Usage> {
        self.usage()
    }

    fn kill(&self) -> io::Result<()> {
        self.kill()
    }

    fn is_alive(&self) -> bool {
        self.is_alive()
    }
}

struct Record<P> {
    process: P,
    uid: i32,
    adj: i32,
    /// The client that registered it. None once that client disconnects.
    owner: Option<u32>,
    /// Grows each time a process enters a priority.
    entered: u64,
}

pub(super) struct Registry<P> {
    records: BTreeMap<i32, Record<P>>,
    clock: u64,
    kills: BTreeMap<i32, i32>,
    total_kills: i32,
}

/// The process that was just ended.
#[derive(Debug, PartialEq)]
pub(super) struct Kill<P> {
    pub(super) pid: i32,
    pub(super) uid: i32,
    pub(super) adj: i32,
    pub(super) usage: Usage,
    pub(super) process: P,
}

/// The record belongs to another client.
#[derive(Debug, PartialEq)]
pub(super) struct NotOwner;

impl<P> Default for Registry<P> {
    fn default() -> Self {
        Self {
            records: BTreeMap::new(),
            clock: 0,
            kills: BTreeMap::new(),
            total_kills: 0,
        }
    }
}

impl<P> Record<P> {
    /// A record whose client left belongs to the next one that touches it.
    fn claim(&mut self, client: u32) -> bool {
        *self.owner.get_or_insert(client) == client
    }
}

impl<P: Process> Registry<P> {
    fn tick(clock: &mut u64) -> u64 {
        *clock += 1;
        *clock
    }

    pub(super) fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Change the priority of a known process. None if it has to be admitted
    /// first.
    pub(super) fn update(
        &mut self,
        pid: i32,
        adj: i32,
        client: u32,
    ) -> Option<Result<(), NotOwner>> {
        let Entry::Occupied(mut slot) = self.records.entry(pid) else {
            return None;
        };
        let record = slot.get_mut();
        if !record.process.is_alive() {
            // The PID may belong to a new process. Admission must run again.
            slot.remove();
            return None;
        }
        if !record.claim(client) {
            return Some(Err(NotOwner));
        }
        // Only accepted changes affect tie-breaking. Keep the original UID.
        record.adj = adj;
        record.entered = Self::tick(&mut self.clock);
        Some(Ok(()))
    }

    pub(super) fn register(&mut self, pid: i32, uid: i32, adj: i32, client: u32, process: P) {
        let entered = Self::tick(&mut self.clock);
        self.records.insert(
            pid,
            Record {
                process,
                uid,
                adj,
                owner: Some(client),
                entered,
            },
        );
    }

    pub(super) fn remove(&mut self, pid: i32, client: u32) -> Result<(), NotOwner> {
        if let Entry::Occupied(mut slot) = self.records.entry(pid) {
            if !slot.get_mut().claim(client) {
                return Err(NotOwner);
            }
            slot.remove();
        }
        Ok(())
    }

    pub(super) fn purge(&mut self, client: u32) {
        self.records.retain(|_, record| !record.claim(client));
    }

    /// The client is gone. Its processes stay registered.
    pub(super) fn release_claims(&mut self, client: u32) {
        for record in self.records.values_mut() {
            if record.owner == Some(client) {
                record.owner = None;
            }
        }
    }

    /// Forget the processes that left the session.
    pub(super) fn retain(&mut self, mut keep: impl FnMut(i32, &P) -> bool) {
        self.records
            .retain(|pid, record| keep(*pid, &record.process));
    }

    pub(super) fn processes(&self) -> impl Iterator<Item = &P> {
        self.records.values().map(|record| &record.process)
    }

    /// Memory of the processes at a priority or above it, in bytes.
    pub(super) fn footprint(&self, min_adj: i32) -> u64 {
        self.records
            .values()
            .filter(|record| record.adj >= min_adj)
            .filter_map(|record| record.process.usage().ok())
            .map(|usage| usage.footprint)
            .sum()
    }

    fn victim(&mut self, adj: i32, heaviest: bool) -> Option<i32> {
        let mut ended = Vec::new();
        let mut best = None;
        for (pid, record) in self.records.iter().filter(|(_, record)| record.adj == adj) {
            let rank = if heaviest {
                match record.process.usage() {
                    Ok(usage) => (usage.footprint, record.entered),
                    Err(_) => {
                        ended.push(*pid);
                        continue;
                    }
                }
            } else {
                // The one that has been here the longest.
                (u64::MAX - record.entered, 0)
            };
            if best.is_none_or(|(chosen, _)| rank > chosen) {
                best = Some((rank, *pid));
            }
        }
        for pid in ended {
            self.records.remove(&pid);
        }
        best.map(|(_, pid)| pid)
    }

    /// End one process of priority `min_adj` or above.
    pub(super) fn kill(&mut self, min_adj: i32, heaviest: bool) -> Option<Kill<P>> {
        loop {
            let adj = self
                .records
                .values()
                .map(|record| record.adj)
                .filter(|adj| *adj >= min_adj)
                .max()?;
            let Some(pid) = self.victim(adj, heaviest || adj <= PERCEPTIBLE_ADJ) else {
                continue;
            };
            // A process that cannot be ended leaves too, or it would be chosen
            // forever.
            let record = self.records.remove(&pid)?;
            let Ok(usage) = record.process.usage() else {
                continue;
            };
            if let Err(error) = record.process.kill() {
                note(format_args!("lmkd: could not end {pid}: {error}"));
                continue;
            }
            if self.kills.len() < MAX_COUNTED_ADJ || self.kills.contains_key(&adj) {
                *self.kills.entry(adj).or_default() += 1;
            }
            self.total_kills += 1;
            return Some(Kill {
                pid,
                uid: record.uid,
                adj,
                usage,
                process: record.process,
            });
        }
    }

    pub(super) fn kill_count(&self, min: i32, max: i32) -> i32 {
        if min > max {
            0
        } else if min > MAX_ADJ {
            self.total_kills
        } else {
            self.kills.range(min..=max).map(|(_, count)| count).sum()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const AMS: u32 = 1;
    const OTHER: u32 = 2;

    #[derive(Debug, PartialEq)]
    struct Fake {
        footprint: u64,
        alive: Cell<bool>,
        killable: bool,
    }

    impl Process for Fake {
        fn usage(&self) -> io::Result<Usage> {
            if !self.alive.get() {
                return Err(io::Error::from_raw_os_error(libc::ESRCH));
            }
            Ok(Usage {
                footprint: self.footprint,
                ..Usage::default()
            })
        }

        fn kill(&self) -> io::Result<()> {
            if !self.killable {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            self.alive.set(false);
            Ok(())
        }

        fn is_alive(&self) -> bool {
            self.alive.get()
        }
    }

    fn fake(footprint: u64) -> Fake {
        Fake {
            footprint,
            alive: Cell::new(true),
            killable: true,
        }
    }

    fn registry(processes: &[(i32, i32, u64)]) -> Registry<Fake> {
        let mut registry = Registry::default();
        for &(pid, adj, footprint) in processes {
            registry.register(pid, 10_000 + pid, adj, AMS, fake(footprint));
        }
        registry
    }

    fn order(registry: &mut Registry<Fake>, min_adj: i32, heaviest: bool) -> Vec<i32> {
        std::iter::from_fn(|| registry.kill(min_adj, heaviest))
            .map(|kill| kill.pid)
            .collect()
    }

    #[test]
    fn the_least_important_process_goes_first() {
        let mut processes = registry(&[(1, -900, 9), (2, 900, 1), (3, 999, 1), (4, 800, 1)]);
        assert_eq!(order(&mut processes, 800, false), [3, 2, 4]);
        assert_eq!(order(&mut processes, 0, false), []);
        assert_eq!(processes.footprint(MIN_ADJ), 9);
    }

    #[test]
    fn the_oldest_of_a_priority_goes_first() {
        let mut processes = registry(&[(1, 900, 1), (2, 900, 9), (3, 900, 5)]);
        // A new priority, or the same one again, makes a process the newest.
        processes.update(1, 900, AMS).unwrap().unwrap();
        assert_eq!(order(&mut processes, 900, false), [2, 3, 1]);
    }

    #[test]
    fn the_heaviest_goes_first_where_the_user_notices() {
        let notices = [
            (1, 200, 1),
            (2, 200, 9),
            (3, 200, 5),
            (4, 201, 1),
            (5, 201, 9),
        ];
        assert_eq!(order(&mut registry(&notices), 0, false), [4, 5, 2, 3, 1]);
        assert_eq!(order(&mut registry(&notices), 0, true), [5, 4, 2, 3, 1]);
        // Between equals, the newest, as in the upstream list.
        assert_eq!(
            order(&mut registry(&[(1, 0, 4), (2, 0, 4)]), 0, true),
            [2, 1]
        );
    }

    #[test]
    fn a_process_that_does_not_end_does_not_block_the_others() {
        for heaviest in [false, true] {
            let mut processes = registry(&[(1, 900, 9), (2, 900, 5)]);
            processes.records.get_mut(&1).unwrap().process.killable = false;
            processes.register(3, 0, 950, AMS, fake(1));
            processes.records[&3].process.alive.set(false);
            assert_eq!(order(&mut processes, 900, heaviest), [2]);
            assert!(processes.is_empty());
            assert_eq!(processes.kill_count(MAX_ADJ + 1, MAX_ADJ + 1), 1);
        }
    }

    #[test]
    fn only_the_client_that_registered_changes_a_process() {
        let mut processes = registry(&[(1, 900, 1), (2, 900, 1)]);
        assert_eq!(processes.update(1, 0, OTHER), Some(Err(NotOwner)));
        assert_eq!(processes.remove(1, OTHER), Err(NotOwner));
        assert_eq!(processes.remove(9, OTHER), Ok(()));
        processes.purge(OTHER);
        assert_eq!(processes.records.len(), 2);

        processes.release_claims(AMS);
        assert_eq!(processes.update(1, 0, OTHER), Some(Ok(())));
        assert_eq!(processes.update(1, 900, AMS), Some(Err(NotOwner)));
        processes.purge(AMS);
        assert_eq!(processes.records.keys().collect::<Vec<_>>(), [&1]);
        assert_eq!(processes.remove(1, OTHER), Ok(()));
        assert!(processes.is_empty());
    }

    #[test]
    fn a_reused_pid_is_a_new_process() {
        let mut processes = registry(&[(1, 900, 1)]);
        processes.records[&1].process.alive.set(false);
        assert_eq!(processes.update(1, 0, AMS), None);
        processes.register(1, 5, 0, OTHER, fake(1));
        assert_eq!(processes.update(1, 100, OTHER), Some(Ok(())));
        assert_eq!(processes.records[&1].uid, 5);
    }

    #[test]
    fn kills_are_counted_by_priority() {
        let mut processes = registry(&[(1, 900, 1), (2, 900, 1), (3, 0, 1)]);
        assert_eq!(order(&mut processes, 0, false).len(), 3);
        for (range, count) in [
            ((900, 900), 2),
            ((MIN_ADJ, MAX_ADJ), 3),
            ((0, 899), 1),
            ((1, 899), 0),
            ((900, 0), 0),
            ((1001, 1001), 3),
            ((i32::MIN, i32::MAX), 3),
        ] {
            assert_eq!(processes.kill_count(range.0, range.1), count, "{range:?}");
        }
        // Only the total covers more priorities than upstream has counters for.
        for adj in 100..140 {
            processes.register(adj, 0, adj, AMS, fake(1));
        }
        assert_eq!(order(&mut processes, 0, false).len(), 40);
        assert_eq!(processes.kill_count(MIN_ADJ, MAX_ADJ), 3 + 30);
        assert_eq!(processes.kill_count(1001, 1001), 43);
    }
}
