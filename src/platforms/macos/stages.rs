//! Named times of one opening, across the processes that take part in it.
//!
//! The default build checks one atomic. With telemetry compiled in, a
//! thread-local sink takes precedence over the v1 writer. A session with
//! full logs turns it on. Names are constants of the source, so a record can
//! carry no package, path, account or argument.
use super::process::{Clock, clock_ns};
use std::cell::Cell;
use std::fs::File;
use std::io::{self, Write};
use std::sync::Mutex;
#[cfg(not(feature = "telemetry"))]
use std::sync::atomic::AtomicBool;
#[cfg(feature = "telemetry")]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::{AtomicU64, Ordering};

/// Set for a hosted child whose times belong to the same session.
pub const VARIABLE: &str = "AETHER_HOST_STAGES";

/// An opening has a few dozen stages. More than this is a loop.
const MOST: usize = 4096;

#[cfg(not(feature = "telemetry"))]
static ON: AtomicBool = AtomicBool::new(false);
// The low bit belongs only to the v1 writer. Each thread with an installed
// sink contributes two, regardless of nesting. This word publishes no data:
// only the local slot can supply a sink, so relaxed operations suffice.
#[cfg(feature = "telemetry")]
static ON: AtomicUsize = AtomicUsize::new(0);
const LEGACY: usize = 1;
#[cfg(feature = "telemetry")]
const ROUTE: usize = 2;
static OUTPUT: Mutex<Output> = Mutex::new(Output {
    waiting: Vec::new(),
    file: None,
    records: 0,
});

struct Output {
    /// Written before the directory of the session exists.
    waiting: Vec<u8>,
    file: Option<File>,
    records: usize,
}

impl Output {
    fn full(&self) -> bool {
        self.records >= MOST
    }

    /// Check the last slot once, under the same mutex as the write.
    /// Passing a Record defers PID lookup and formatting until admission.
    /// A failed write costs the record, never the session.
    fn add(&mut self, record: impl Into<String>) {
        if self.full() {
            return;
        }
        let record = record.into();
        self.records += 1;
        match &mut self.file {
            Some(file) => drop(file.write_all(record.as_bytes())),
            None => self.waiting.extend_from_slice(record.as_bytes()),
        }
    }
}

/// `CLOCK_MONOTONIC` has one origin for every process of this Mac.
fn nanos(clock: Clock) -> i64 {
    clock_ns(clock).unwrap_or(0)
}

/// One line of the format. A reader refuses a version that it does not know.
/// `parent` is the stage that was open in the same thread, or 0, so the time
/// that a stage spent by itself is its own less that of its children.
struct Record {
    stage: &'static str,
    id: u64,
    parent: u64,
    start: i64,
    wall: i64,
    cpu: i64,
    bytes: u64,
}

const VERSION: u32 = 1;

static NEXT: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static OPEN: Cell<u64> = const { Cell::new(0) };
}

impl Record {
    fn line(&self) -> String {
        let Self {
            stage,
            id,
            parent,
            start,
            wall,
            cpu,
            bytes,
        } = self;
        let pid = std::process::id();
        format!(
            "{{\"v\":{VERSION},\"pid\":{pid},\"id\":{id},\"parent\":{parent},\"stage\":\"{stage}\",\"start_ns\":{start},\"wall_ns\":{wall},\"cpu_ns\":{cpu},\"bytes\":{bytes}}}\n"
        )
    }

    fn write(&self) {
        if let Ok(mut output) = OUTPUT.lock() {
            output.add(self);
        }
    }
}

impl From<&Record> for String {
    fn from(record: &Record) -> Self {
        record.line()
    }
}

fn moment(stage: &'static str, start: i64, wall: i64) {
    Record {
        stage,
        id: NEXT.fetch_add(1, Ordering::Relaxed),
        parent: OPEN.get(),
        start,
        wall,
        cpu: 0,
        bytes: 0,
    }
    .write();
}

/// Start keeping times in this process, until [`attach`] gives them a file.
pub(crate) fn enable() {
    #[cfg(not(feature = "telemetry"))]
    let first = !ON.swap(true, Ordering::Relaxed);
    #[cfg(feature = "telemetry")]
    let first = ON.fetch_or(LEGACY, Ordering::Relaxed) & LEGACY == 0;
    if first {
        // Relates these times to the wall clock of the Android log.
        moment(
            "clock.realtime",
            nanos(Clock::Monotonic),
            nanos(Clock::Realtime),
        );
    }
}

#[inline]
fn routes() -> usize {
    #[cfg(not(feature = "telemetry"))]
    let bits = usize::from(ON.load(Ordering::Relaxed));
    #[cfg(feature = "telemetry")]
    let bits = ON.load(Ordering::Relaxed);
    bits
}

pub(crate) fn enabled() -> bool {
    routes() & LEGACY != 0
}

/// The rest of this process goes to `file`, after what was already kept.
pub(crate) fn attach(mut file: File) -> io::Result<()> {
    let mut output = OUTPUT.lock().map_err(|_| io::Error::other("stages"))?;
    file.write_all(&output.waiting)?;
    output.waiting = Vec::new();
    output.file = Some(file);
    Ok(())
}

/// A hosted child writes to its own error log, next to the session's.
pub fn inherit() {
    use std::os::fd::AsFd;
    if std::env::var_os(VARIABLE).as_deref() == Some("1".as_ref())
        && let Ok(file) = io::stderr().as_fd().try_clone_to_owned()
    {
        enable();
        let _ = attach(file.into());
    }
}

#[cfg(feature = "telemetry")]
pub(crate) mod routing {
    use super::{ON, Ordering, ROUTE};
    use std::{panic::Location, rc::Rc};

    /// The adapter is internal. The public v1 switch remains independent so
    /// that enabling a child log cannot propagate an operator's reservation.
    pub(crate) trait Sink {
        fn timed(
            &self,
            stage: &'static str,
            site: &'static Location<'static>,
            bytes: u64,
            work: &mut dyn FnMut(),
        );
        fn mark(&self, stage: &'static str, site: &'static Location<'static>);
        /// Like [`Sink::timed`]. `work` answers whether the stage failed, or
        /// `None` when its type cannot tell. A sink without verdicts drops it.
        fn settled(
            &self,
            stage: &'static str,
            site: &'static Location<'static>,
            bytes: u64,
            work: &mut dyn FnMut() -> Option<bool>,
        ) {
            self.timed(stage, site, bytes, &mut || {
                work();
            });
        }
        /// What another thread needs to continue the stage open in this one.
        fn carry(&self) -> Option<Box<dyn Carrier>> {
            None
        }
    }

    /// Captured in one thread and consumed once in another.
    pub(crate) trait Carrier: Send {
        fn arrive(self: Box<Self>) -> Rc<dyn Sink>;
    }

    unsafe extern "C" {
        fn pthread_threadid_np(thread: usize, id: *mut u64) -> i32;
    }

    /// The kernel never reuses this number before a reboot, unlike the address
    /// of a pthread. Zero means that the host did not answer.
    pub(crate) fn thread_identity() -> u64 {
        let mut id = 0;
        // SAFETY: A null pthread_t, an integer-sized handle on Darwin, selects
        // the caller. `id` is a live, aligned u64 that the call does not keep.
        let status = unsafe { pthread_threadid_np(0, &mut id) };
        if status == 0 { id } else { 0 }
    }

    use std::cell::RefCell;
    thread_local! {
        static DESTINATION:RefCell<Option<Rc<dyn Sink>>>=const {RefCell::new(None)};
    }
    // No borrow of the TLS slot spans guest work. A nested dispatch may
    // install another destination and must restore this one on every exit.
    #[inline]
    pub(super) fn current(routes: usize) -> Option<Rc<dyn Sink>> {
        if routes < ROUTE {
            return None;
        }
        DESTINATION
            .try_with(|slot| slot.borrow().clone())
            .ok()
            .flatten()
    }
    pub(crate) fn scoped<T>(sink: Rc<dyn Sink>, work: impl FnOnce() -> T) -> T {
        struct Restore(Option<Rc<dyn Sink>>);
        impl Drop for Restore {
            fn drop(&mut self) {
                let last = self.0.is_none();
                let removed = DESTINATION.replace(self.0.take());
                if last {
                    ON.fetch_sub(ROUTE, Ordering::Relaxed);
                }
                drop(removed);
            }
        }
        let restore = Restore(DESTINATION.replace(Some(sink)));
        if restore.0.is_none() {
            ON.fetch_add(ROUTE, Ordering::Relaxed);
        }
        work()
    }
}

/// The time of `work`, and the CPU time of the calling thread within it. The
/// rest of the time the thread waited, for a disk, a lock or another process.
#[cfg_attr(feature = "telemetry", track_caller)]
pub fn timed<T>(stage: &'static str, work: impl FnOnce() -> T) -> T {
    timed_bytes(stage, 0, work)
}

/// The same, for work over a known number of bytes.
#[cfg_attr(feature = "telemetry", track_caller)]
pub fn timed_bytes<T>(stage: &'static str, bytes: u64, work: impl FnOnce() -> T) -> T {
    observed(stage, bytes, work, |_| None)
}

/// The same, for work whose own type says whether it failed. [`timed`] cannot
/// inspect its generic result and leaves the outcome of the stage unknown.
#[cfg_attr(feature = "telemetry", track_caller)]
pub fn timed_result<T, E>(
    stage: &'static str,
    bytes: u64,
    work: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    observed(stage, bytes, work, |result| Some(result.is_err()))
}

/// Every span passes here once. The v1 record has no field for the verdict.
#[cfg_attr(feature = "telemetry", track_caller)]
#[cfg_attr(not(feature = "telemetry"), allow(unused_variables))]
fn observed<T>(
    stage: &'static str,
    bytes: u64,
    work: impl FnOnce() -> T,
    failed: impl FnOnce(&T) -> Option<bool>,
) -> T {
    let routes = routes();
    #[cfg(feature = "telemetry")]
    if let Some(sink) = routing::current(routes) {
        // Keep the original return type, including borrowed values, across
        // an object-safe callback. Only one path can take the FnOnce. If a
        // sink declines to measure, the caller still runs the operation.
        let mut pending = Some((work, failed));
        let mut result = None;
        sink.settled(stage, std::panic::Location::caller(), bytes, &mut || {
            let (call, failed) = pending.take()?;
            let value = call();
            let verdict = failed(&value);
            result = Some(value);
            verdict
        });
        return match pending {
            Some((call, _)) => call(),
            None => result.expect("completed stage"),
        };
    }
    if routes & LEGACY == 0 {
        return work();
    }
    /// Closes the stage on every way out.
    struct Outer(u64);
    impl Drop for Outer {
        fn drop(&mut self) {
            OPEN.set(self.0);
        }
    }
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let outer = Outer(OPEN.replace(id));
    let (start, before) = (nanos(Clock::Monotonic), nanos(Clock::ThreadCpuTime));
    let result = work();
    let (end, after) = (nanos(Clock::Monotonic), nanos(Clock::ThreadCpuTime));
    let parent = outer.0;
    drop(outer);
    Record {
        stage,
        id,
        parent,
        start,
        wall: end - start,
        cpu: after - before,
        bytes,
    }
    .write();
    result
}

/// One moment, for what does not begin and end in one function.
#[cfg_attr(feature = "telemetry", track_caller)]
pub fn mark(stage: &'static str) {
    let routes = routes();
    #[cfg(feature = "telemetry")]
    if let Some(sink) = routing::current(routes) {
        return sink.mark(stage, std::panic::Location::caller());
    }
    if routes & LEGACY != 0 {
        moment(stage, nanos(Clock::Monotonic), 0);
    }
}

/// The stage open in this thread, for a thread that it starts and joins before
/// the capture ends. Take one per thread at the spawn. Without a capture this
/// is one relaxed load and an empty value. The v1 writer keeps its own trees.
#[must_use]
pub fn link() -> Link {
    Link {
        #[cfg(feature = "telemetry")]
        carrier: routing::current(routes()).and_then(|sink| sink.carry()),
    }
}

pub struct Link {
    #[cfg(feature = "telemetry")]
    carrier: Option<Box<dyn routing::Carrier>>,
}

impl Link {
    /// Stages of `work` have the captured stage as parent and the identity of
    /// this thread. Their time is concurrent, so it is not taken from it.
    pub fn run<T>(self, work: impl FnOnce() -> T) -> T {
        #[cfg(feature = "telemetry")]
        if let Some(carrier) = self.carrier {
            return routing::scoped(carrier.arrive(), work);
        }
        work()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_before_the_file_come_first_and_the_count_is_bounded() -> io::Result<()> {
        let mut output = Output {
            waiting: Vec::new(),
            file: None,
            records: 0,
        };
        for _ in 0..MOST + 10 {
            output.add("x\n");
        }
        assert_eq!(output.waiting.len(), MOST * 2);
        assert_eq!(output.records, MOST);
        Ok(())
    }

    #[test]
    fn a_stage_returns_what_its_work_returns() {
        assert_eq!(timed("test.value", || 7), 7);
        let failed: io::Result<()> = timed("test.error", || Err(io::ErrorKind::NotFound.into()));
        assert!(failed.is_err());
    }

    /// What one record costs, on and off. Alone, since it turns times on:
    /// `cargo test --release --lib -- --ignored --exact <name> --nocapture`.
    #[test]
    #[ignore = "measurement, changes the state of the process"]
    fn overhead_of_one_stage() -> io::Result<()> {
        const TIMES: usize = MOST / 2;
        let cost = || {
            let start = std::time::Instant::now();
            for _ in 0..TIMES {
                timed("test.overhead", || std::hint::black_box(0));
            }
            start.elapsed().as_nanos() / TIMES as u128
        };
        let off = cost();
        enable();
        attach(File::create("/dev/null")?)?;
        let kept = cost();
        println!("stage-overhead off_ns={off} on_ns={kept}");
        Ok(())
    }
}
#[cfg(all(test, feature = "telemetry"))]
mod reconstrucao_stages {
    use super::{
        mark,
        routing::{Sink, scoped},
        timed, timed_bytes,
    };
    use std::{
        cell::RefCell,
        panic::{AssertUnwindSafe, Location, catch_unwind},
        rc::Rc,
    };

    #[derive(Default)]
    struct Seen(RefCell<Vec<(&'static str, u32, u64)>>);
    impl Sink for Seen {
        fn timed(
            &self,
            stage: &'static str,
            site: &'static Location<'static>,
            bytes: u64,
            work: &mut dyn FnMut(),
        ) {
            self.0.borrow_mut().push((stage, site.line(), bytes));
            work()
        }
        fn mark(&self, stage: &'static str, site: &'static Location<'static>) {
            self.0.borrow_mut().push((stage, site.line(), 0));
        }
    }

    #[test]
    fn scopes_route_once_and_restore_after_unwind() {
        let parent = Rc::new(Seen::default());
        let child = Rc::new(Seen::default());
        let mut calls = 0;
        scoped(parent.clone(), || {
            // Same label, different sites. A wrapper must forward the caller.
            assert_eq!(
                timed("select.signature", || {
                    calls += 1;
                    42
                }),
                42
            );
            timed_bytes("select.signature", 27, || {
                calls += 1;
                let failure = catch_unwind(AssertUnwindSafe(|| {
                    scoped(child.clone(), || {
                        mark("quickcore.planned");
                        panic!("stop test scope");
                    })
                }));
                assert!(failure.is_err());
                std::thread::spawn(|| mark("not.inherited")).join().unwrap();
                mark("process.main");
            });
        });
        mark("after.scope");
        assert_eq!(calls, 2);
        let seen = parent.0.borrow();
        assert_eq!(seen.len(), 3);
        assert_ne!(seen[0].1, seen[1].1);
        assert_eq!(seen[1].2, 27);
        assert_eq!(seen[2].0, "process.main");
        assert_eq!(child.0.borrow().len(), 1);
    }
}
