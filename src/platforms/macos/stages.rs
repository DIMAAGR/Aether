//! Named times of one opening, across the processes that take part in it.
//!
//! Off by default, and then each call costs one atomic load. A session with
//! full logs turns it on. Names are constants of the source, so a record can
//! carry no package, path, account or argument.
use super::process::{Clock, clock_time};
use std::cell::Cell;
use std::fs::File;
use std::io::{self, Write};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Set for a hosted child whose times belong to the same session.
pub const VARIABLE: &str = "AETHER_HOST_STAGES";

/// An opening has a few dozen stages. More than this is a loop.
const MOST: usize = 4096;

static ON: AtomicBool = AtomicBool::new(false);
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
    /// A failed write costs the record, never the session.
    fn add(&mut self, record: &str) {
        if self.records == MOST {
            return;
        }
        self.records += 1;
        match &mut self.file {
            Some(file) => drop(file.write_all(record.as_bytes())),
            None => self.waiting.extend_from_slice(record.as_bytes()),
        }
    }
}

/// `CLOCK_MONOTONIC` has one origin for every process of this Mac.
fn nanos(clock: Clock) -> i64 {
    clock_time(clock).map_or(0, |(seconds, nanos)| seconds * 1_000_000_000 + nanos)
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
            output.add(&self.line());
        }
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
    if !ON.swap(true, Ordering::Relaxed) {
        // Relates these times to the wall clock of the Android log.
        moment(
            "clock.realtime",
            nanos(Clock::Monotonic),
            nanos(Clock::Realtime),
        );
    }
}

pub(crate) fn enabled() -> bool {
    ON.load(Ordering::Relaxed)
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

/// The time of `work`, and the CPU time of the calling thread within it. The
/// rest of the time the thread waited, for a disk, a lock or another process.
pub fn timed<T>(stage: &'static str, work: impl FnOnce() -> T) -> T {
    timed_bytes(stage, 0, work)
}

/// The same, for work over a known number of bytes.
pub fn timed_bytes<T>(stage: &'static str, bytes: u64, work: impl FnOnce() -> T) -> T {
    if !enabled() {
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
pub fn mark(stage: &'static str) {
    if enabled() {
        moment(stage, nanos(Clock::Monotonic), 0);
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
