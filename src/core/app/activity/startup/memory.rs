//! A single observer per --bench invocation. Its own thread and footprint
//! are part of the CLI in every regime. Do not sum independently timed peaks.
use super::*;
use crate::platforms::process::session_usage::{self, Process};
use std::{sync::mpsc, time::Instant};

pub const PERIOD_MS: u64 = 100;

#[derive(Debug, PartialEq)]
pub struct Snapshot {
    pub processes: Vec<Process>,
    pub bytes: u64,
    pub threads: u64,
    pub fds: Option<u64>,
}

impl Snapshot {
    fn new(processes: Vec<Process>) -> Self {
        // A single missing FD count invalidates that total only. Keep
        // accumulating memory and threads for the entire concurrent tree.
        let (bytes, threads, fds) = processes.iter().fold(
            (0, 0, Some(0)),
            |(bytes, threads, fds), p| {
                (
                    bytes + p.footprint,
                    threads + u64::from(p.threads),
                    fds.zip(p.fds).map(|(n, value)| n + u64::from(value)),
                )
            },
        );
        Self {
            bytes,
            threads,
            fds,
            processes,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Memory {
    pub peak: Snapshot,
    pub max_processes: usize,
    pub max_threads: u64,
    pub max_fds: Option<u64>,
    pub fd_samples: usize,
    pub individual: Vec<Process>,
    pub idle: Snapshot,
    pub shared_bytes: Option<u64>,
    pub samples: usize,
    pub idle_ns: i64,
    pub inspection_ns: i64,
}

#[derive(PartialEq)]
pub(super) struct Idle {
    pub at: i64,
    pub end: i64,
    snapshot: Snapshot,
    shared: Option<u64>,
}

impl Record {
    /// Both supervisors call this after a verified close request, while the
    /// actual app is still alive and before allowing Activity finish.
    pub(in crate::core::app::activity) fn idle(&self) {
        let result = self.idle.get_or_init(|| {
            let at = uptime_ns().map_err(|e| e.to_string())?;
            let tree = session_usage::snapshot().map_err(|e| e.to_string())?;
            let shared = session_usage::shared_bytes(&tree)
                .map_err(|e| {
                    // A closed diagnostic stream must not interrupt retirement.
                    let _ = writeln!(
                        io::stderr(),
                        "bench: regiões compartilhadas indisponíveis: {e}"
                    );
                })
                .ok();
            let end = uptime_ns().map_err(|e| e.to_string())?;
            Ok(Idle {
                at,
                end,
                snapshot: Snapshot::new(tree),
                shared,
            })
        });
        if let Err(error) = result {
            let _ = writeln!(io::stderr(), "bench: repouso indisponível: {error}");
        }
    }
}

#[derive(Default)]
pub(super) struct Observer {
    peak: Option<Snapshot>,
    max_processes: usize,
    max_threads: u64,
    max_fds: Option<u64>,
    fd_samples: usize,
    individual: std::collections::BTreeMap<(u32, u64), Process>,
    samples: usize,
}

impl Observer {
    fn add(&mut self, snapshot: Snapshot) {
        if self.observe(&snapshot) {
            self.peak = Some(snapshot);
        }
    }

    // Account for every sample. Only a strict physical peak needs a new
    // owned snapshot, and finish still owes callers the original idle tree.
    fn observe(&mut self, snapshot: &Snapshot) -> bool {
        self.max_processes = self.max_processes.max(snapshot.processes.len());
        self.max_threads = self.max_threads.max(snapshot.threads);
        if let Some(fds) = snapshot.fds {
            self.max_fds = self.max_fds.max(Some(fds));
            self.fd_samples += 1;
        }
        for p in &snapshot.processes {
            self.individual
                .entry((p.pid, p.start))
                .and_modify(|old| {
                    if old.footprint < p.footprint {
                        old.clone_from(p);
                    }
                })
                .or_insert_with(|| p.clone());
        }
        self.samples += 1;
        self.peak.as_ref().is_none_or(|p| p.bytes < snapshot.bytes)
    }

    pub(super) fn launch(run: impl FnOnce() -> io::Result<bool>) -> io::Result<(Self, i64)> {
        std::thread::scope(|scope| {
            let (stop, rx) = mpsc::channel::<()>();
            let observer = std::thread::Builder::new()
                .name("bench-memory".into())
                .spawn_scoped(scope, move || {
                    let mut observer = Self::default();
                    loop {
                        let before = Instant::now();
                        observer.add(Snapshot::new(session_usage::snapshot()?));
                        let wait =
                            Duration::from_millis(PERIOD_MS).saturating_sub(before.elapsed());
                        if !matches!(rx.recv_timeout(wait), Err(mpsc::RecvTimeoutError::Timeout)) {
                            return Ok::<_, io::Error>(observer);
                        }
                    }
                })?;
            let result = run();
            let end = uptime_ns();
            drop(stop);
            let sampled = observer
                .join()
                .map_err(|_| io::Error::other("observador de memória"))?;
            if !result? {
                return Err(io::Error::other("sessão incompleta"));
            }
            Ok((sampled?, end?))
        })
    }

    pub(super) fn finish(
        mut self,
        idle: Idle,
        presented: i64,
        pid: u32,
        identity: u64,
    ) -> io::Result<Memory> {
        if idle
            .at
            .checked_sub(presented)
            .is_none_or(|elapsed| elapsed < 10_000_000_000)
            || idle.end < idle.at
            || identity == 0
            || !idle
                .snapshot
                .processes
                .iter()
                .any(|p| p.pid == pid && p.start == identity && p.threads > 0)
            || self.samples == 0
        {
            return Err(io::Error::other("repouso incompleto ou processo ausente"));
        }
        if self.observe(&idle.snapshot) {
            self.peak = Some(Snapshot {
                processes: idle.snapshot.processes.clone(),
                ..idle.snapshot
            });
        }
        Ok(Memory {
            peak: self.peak.take().ok_or_else(invalid)?,
            max_processes: self.max_processes,
            max_threads: self.max_threads,
            max_fds: self.max_fds,
            fd_samples: self.fd_samples,
            individual: self.individual.into_values().collect(),
            idle: idle.snapshot,
            shared_bytes: idle.shared,
            samples: self.samples,
            idle_ns: idle.at - presented,
            inspection_ns: idle.end - idle.at,
        })
    }
}

#[cfg(test)]
pub(super) fn fixture(pid: u32) -> (Observer, Idle) {
    let process = |pid, footprint| Process {
        pid,
        start: 1,
        name: "test".into(),
        footprint,
        resident: 500,
        threads: 2,
        fds: Some(3),
    };
    let mut observer = Observer::default();
    observer.add(Snapshot::new(vec![process(pid, 100), process(pid + 1, 50)]));
    observer.add(Snapshot::new(vec![process(pid, 20), process(pid + 1, 120)]));
    (
        observer,
        Idle {
            at: 10_000_000_100,
            end: 10_000_000_150,
            snapshot: Snapshot::new(vec![process(pid, 90)]),
            shared: Some(17),
        },
    )
}

#[test]
fn concurrent_peak_is_not_the_sum_of_process_peaks() {
    let (observer, idle) = fixture(7);
    let m = observer.finish(idle, 100, 7, 1).unwrap();
    assert_eq!(
        m.individual.iter().map(|p| p.footprint).collect::<Vec<_>>(),
        [100, 120]
    );
    assert_eq!(
        (m.peak.bytes, m.peak.threads, m.idle.bytes, m.shared_bytes),
        (150, 4, 90, Some(17))
    );
    for (presented, pid, identity) in [(101, 7, 1), (100, 8, 1), (100, 7, 2), (100, 7, 0)] {
        let (observer, idle) = fixture(7);
        assert!(observer.finish(idle, presented, pid, identity).is_err());
    }
}

#[test]
fn concurrent_counts_can_peak_separately_from_memory_and_each_other() {
    let (mut observer, mut idle) = fixture(7);
    let app = &mut idle.snapshot.processes[0];
    let mut small = app.clone();
    small.footprint = 1;
    small.threads = 1;
    small.fds = Some(4);
    observer.add(Snapshot::new(
        (7..10)
            .map(|pid| Process {
                pid,
                ..small.clone()
            })
            .collect(),
    ));
    app.threads = 8;
    idle.snapshot = Snapshot::new(idle.snapshot.processes);
    let m = observer.finish(idle, 100, 7, 1).unwrap();
    assert_eq!((m.peak.processes.len(), m.peak.threads), (2, 4));
    assert_eq!((m.max_processes, m.max_threads), (3, 8));
    assert_eq!(
        (m.max_fds, m.peak.fds, m.idle.fds, m.fd_samples),
        (Some(12), Some(6), Some(3), 4)
    );
}

#[test]
fn fd_totals_require_a_complete_population_and_report_coverage() {
    let (mut observer, mut idle) = fixture(7);
    idle.snapshot.processes[0].fds = None;
    idle.snapshot = Snapshot::new(idle.snapshot.processes);
    let mut zero = idle.snapshot.processes[0].clone();
    zero.fds = Some(0);
    observer.add(Snapshot::new(vec![zero.clone()]));
    let m = observer.finish(idle, 100, 7, 1).unwrap();
    assert_eq!(
        (m.max_fds, m.idle.fds, m.fd_samples, m.samples),
        (Some(6), None, 3, 4)
    );
    let mut observer = Observer::default();
    zero.fds = None;
    observer.add(Snapshot::new(vec![zero]));
    assert_eq!((observer.max_fds, observer.fd_samples), (None, 0));
}
