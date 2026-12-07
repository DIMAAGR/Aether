//! Contadores de chamadas Mach. A plataforma recebe um identificador opaco.
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

const SLOTS: usize = 512;
const PERIOD: u64 = 64;
const NO_SERVICE: usize = usize::MAX;

thread_local! {
    static SERVICE: Cell<usize> = const { Cell::new(NO_SERVICE) };
}

pub(crate) struct Scope(usize);

pub(crate) fn enter(service: usize) -> Scope {
    Scope(SERVICE.replace(service))
}

impl Drop for Scope {
    fn drop(&mut self) {
        SERVICE.set(self.0);
    }
}

#[derive(Clone, Copy)]
pub(super) enum Operation {
    Region,
    Read,
    Write,
}

struct Counters {
    calls: AtomicU64,
    bytes: AtomicU64,
    max_bytes: AtomicU64,
    sizes: [AtomicU64; 4],
    samples: AtomicU64,
    elapsed_ns: AtomicU64,
}

impl Counters {
    const fn new() -> Self {
        Self {
            calls: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
            max_bytes: AtomicU64::new(0),
            sizes: [const { AtomicU64::new(0) }; 4],
            samples: AtomicU64::new(0),
            elapsed_ns: AtomicU64::new(0),
        }
    }
}

static COUNTERS: [[Counters; 3]; SLOTS] = [const { [const { Counters::new() }; 3] }; SLOTS];

pub(super) struct Observation(&'static Counters, Instant);

impl Drop for Observation {
    fn drop(&mut self) {
        self.0
            .elapsed_ns
            .fetch_add(self.1.elapsed().as_nanos() as u64, Relaxed);
        self.0.samples.fetch_add(1, Relaxed);
    }
}

pub(super) fn observe(operation: Operation, bytes: usize) -> Option<Observation> {
    let counters = &COUNTERS.get(SERVICE.get())?[operation as usize];
    let ordinal = counters.calls.fetch_add(1, Relaxed);
    if !matches!(operation, Operation::Region) {
        let bucket = match bytes {
            0..=16 => 0,
            17..=256 => 1,
            257..=16_384 => 2,
            _ => 3,
        };
        counters.bytes.fetch_add(bytes as u64, Relaxed);
        counters.max_bytes.fetch_max(bytes as u64, Relaxed);
        counters.sizes[bucket].fetch_add(1, Relaxed);
    }
    (ordinal % PERIOD == 0).then(|| Observation(counters, Instant::now()))
}

pub(crate) fn report() {
    for (service, row) in COUNTERS.iter().enumerate() {
        for (name, counter) in ["region", "read", "write"].into_iter().zip(row) {
            let calls = counter.calls.load(Relaxed);
            if calls != 0 {
                let [tiny, small, page, large] = counter.sizes.each_ref().map(|n| n.load(Relaxed));
                eprintln!(
                    "mach-diag {service} {name} {calls} {} {} {tiny} {small} {page} {large} {} {}",
                    counter.bytes.load(Relaxed),
                    counter.max_bytes.load(Relaxed),
                    counter.samples.load(Relaxed),
                    counter.elapsed_ns.load(Relaxed)
                );
            }
        }
    }
}
