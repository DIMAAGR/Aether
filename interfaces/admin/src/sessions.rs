//! Sessions reconstructed from the activation journal each run publishes.
//!
//! A live run writes under `activity-<id>.scratch/session`. With `-l` the
//! directory is kept as `activity-<id>`, and the executor moves it into its
//! case. Reading never starts, renews or delays a session.
use crate::{
    format, host,
    journal::{ROOT, clean, id},
    runs::{self, Run},
    workspace::unix,
};
use serde_json::Value;
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

pub(crate) const JOURNAL: &str = "activation.jsonl";
const MAX_EVENTS: usize = 4096;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sample {
    pub cpu_ms: f64,
    pub footprint: u64,
    pub resident: u64,
    pub threads: u32,
    pub idle_wakeups: u64,
    pub interrupt_wakeups: u64,
    pub mach_calls: u64,
    pub unix_calls: u64,
    pub switches: u64,
    pub pageins: u64,
    pub disk_read: u64,
    pub disk_write: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub name: String,
    /// Preserve the owner's clock even if a preceding line arrived late.
    pub monotonic_ns: u64,
    pub snapshot: Option<crate::gates::Snapshot>,
    // Keep schema 2 separate from Health. Ordinary events only pay for
    // an optional pointer, even in a journal with thousands of samples.
    pub(crate) suspend: Option<Box<crate::gates::SuspendEndpoint>>,
    pub(crate) journal_line: usize,
    pub(crate) journal_cut: bool,
    pub ms: f64,
    pub pid: Option<i32>,
    pub code: Option<i64>,
    pub sample: Option<Sample>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Worker {
    pub name: String,
    pub pid: i32,
    /// Darwin start time. A PID alone never identifies a worker.
    pub start: u64,
    pub started: f64,
    pub ended: Option<f64>,
    pub code: Option<i64>,
    /// The runtime samples workers in some regimes only.
    pub last: Option<Sample>,
}

/// Worker that hosts the Activity of an app.
pub const APP: &str = "activity-probe";

/// Who answers the Android services of a session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Regime {
    /// What `aether run` uses without `--regime`.
    #[default]
    SystemServer,
    Hybrid,
    QuickCore,
}
impl Regime {
    pub const ALL: [Self; 3] = [Self::SystemServer, Self::Hybrid, Self::QuickCore];
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.name() == name)
    }
    /// Value of `--regime`.
    pub fn name(self) -> &'static str {
        match self {
            Self::SystemServer => "systemserver",
            Self::Hybrid => "hybrid",
            Self::QuickCore => "quickcore",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::SystemServer => "SystemServer",
            Self::Hybrid => "Hybrid",
            Self::QuickCore => "QuickCore",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    Live,
    Closing,
    #[default]
    Ended,
    /// The journal stops before the withdrawal and no worker is left.
    Interrupted,
}

/// Failure of a session whose journal proves one without naming it.
pub const COLLECTED: &str = "The Core collected this session after a worker or a check failed.";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    pub id: String,
    pub path: PathBuf,
    pub package: String,
    /// `batch · case` for executor runs, empty for the public command.
    pub origin: String,
    pub started: u64,
    pub events: Vec<Event>,
    pub workers: Vec<Worker>,
    pub state: State,
    pub duration: f64,
    /// Absent in records older than the choice of a regime.
    pub regime: Option<Regime>,
    /// Uptime clock at the first event, the zero of every `ms`.
    pub origin_ns: u64,
    /// What the supervisor recorded when the session did not end in order.
    pub failure: Option<String>,
}

fn number(v: &Value, key: &str) -> u64 {
    v[key].as_u64().unwrap_or(0)
}

fn sample(v: &Value) -> Option<Sample> {
    v["threads"].as_u64()?;
    let (n, d) = (
        v["timebase"][0].as_f64().unwrap_or(1.),
        v["timebase"][1].as_f64().unwrap_or(1.).max(1.),
    );
    let ticks = (number(v, "user_ticks") + number(v, "system_ticks")) as f64;
    Some(Sample {
        cpu_ms: ticks * n / d / 1e6,
        footprint: number(v, "footprint_bytes"),
        resident: number(v, "resident_bytes"),
        threads: number(v, "threads") as u32,
        idle_wakeups: number(v, "idle_wakeups"),
        interrupt_wakeups: number(v, "interrupt_wakeups"),
        mach_calls: number(v, "mach_calls"),
        unix_calls: number(v, "unix_calls"),
        switches: number(v, "switches"),
        pageins: number(v, "pageins"),
        disk_read: number(v, "disk_read"),
        disk_write: number(v, "disk_write"),
    })
}

/// `worker.<name>.<step>`, where the step itself can contain dots.
pub fn worker_step(event: &str) -> Option<(&str, &str)> {
    event.strip_prefix("worker.")?.split_once('.')
}

fn event(line: &str) -> Option<(Value, String, u64)> {
    let v = serde_json::from_str::<Value>(line).ok()?;
    let (name, at) = (clean(v["event"].as_str()?), v["monotonic_ns"].as_u64()?);
    Some((v, name, at))
}

pub fn parse(text: &str) -> (Vec<Event>, Vec<Worker>) {
    let mut origin = None;
    let mut events = Vec::new();
    let mut workers: Vec<Worker> = Vec::new();
    // Regimes that supervise only the Activity process name it differently.
    let bare = !text.contains("\"worker.");
    // A short append followed by another producer can end in a newline
    // and still lose a transition. Keep later records, but do not infer
    // current ownership from an incomplete journal.
    let mut lost = false;
    let mut lines = text.split_inclusive('\n');
    for (index, line) in lines.by_ref().take(MAX_EVENTS).enumerate() {
        let Some((v, name, at)) = event(line) else {
            lost |= !line.trim().is_empty();
            continue;
        };
        // Owner records commit at newline. Preserve the legacy parser for
        // non-owner events even when the producer omitted a final newline.
        let (snapshot, suspend) = if name == "qgk.snapshot" {
            match v["schema"].as_u64() {
                Some(1) => {
                    let Some(report) = crate::gates::Snapshot::parse(&v, line, at) else {
                        lost = true;
                        continue;
                    };
                    (Some(report), None)
                }
                Some(2) => {
                    let Some(report) = crate::gates::SuspendEndpoint::parse(&v, line, at) else {
                        lost = true;
                        continue;
                    };
                    (None, Some(Box::new(report)))
                }
                _ => {
                    lost = true;
                    continue;
                }
            }
        } else {
            (None, None)
        };
        let base = *origin.get_or_insert(at);
        let ms = at.saturating_sub(base) as f64 / 1e6;
        let pid = v["pid"].as_i64().map(|p| p as i32);
        let code = v["returncode"].as_i64();
        let taken = sample(&v);
        if let Some((worker, step)) = worker_step(&name)
            && let Some(pid) = pid
        {
            if step == "started" {
                workers.push(Worker {
                    name: worker.into(),
                    pid,
                    start: number(&v, "start_ticks"),
                    started: ms,
                    ended: None,
                    code: None,
                    last: None,
                });
            } else if step.ends_with("reaped")
                && let Some(w) = workers.iter_mut().rfind(|w| w.pid == pid)
            {
                w.ended = Some(ms);
                w.code = code;
            }
        }
        if let (true, Some(pid)) = (bare, pid) {
            if name == "activity.spawn" {
                workers.push(Worker {
                    name: APP.into(),
                    pid,
                    // The journal has no start time. See `Session::load`.
                    start: 0,
                    started: ms,
                    ended: None,
                    code: None,
                    last: None,
                });
            } else if name == "activity.reaped"
                && let Some(w) = workers.iter_mut().rfind(|w| w.pid == pid)
            {
                w.ended = Some(ms);
                w.code = code;
            }
        }
        if let (Some(pid), Some(s)) = (pid, &taken)
            && let Some(w) = workers.iter_mut().rfind(|w| w.pid == pid)
        {
            w.last = Some(s.clone());
        }
        events.push(Event {
            name,
            monotonic_ns: at,
            snapshot,
            suspend,
            journal_line: index + 1,
            journal_cut: false,
            ms,
            pid,
            code,
            sample: taken,
        });
    }
    if let Some(last) = events.last_mut() {
        last.journal_cut = lost || !text.ends_with('\n') || lines.next().is_some();
    }
    (events, workers)
}

/// Both Binder and the compositor share these two streams. Keep the
/// per-file cap and the final unterminated line for either consumer.
pub(crate) const BROKER_LOGS: [&str; 2] = ["authority.stderr", "manager.stderr"];

pub(crate) fn broker_lines(file: File, mut visit: impl FnMut(&[u8])) -> io::Result<()> {
    use std::io::{BufRead, BufReader};
    let mut input = BufReader::new(file.take(32 << 20));
    let mut line = Vec::new();
    while input.read_until(b'\n', &mut line)? != 0 {
        visit(&line);
        line.clear();
    }
    Ok(())
}

// A rename can preserve both length and modification time. Device and
// inode detect replacement, while change time also covers in-place edits.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct FileVersion {
    device: u64,
    inode: u64,
    length: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl FileVersion {
    fn eligible(meta: &fs::Metadata) -> bool {
        meta.is_file() && meta.len() <= 8 << 20
    }

    fn journal(meta: &fs::Metadata) -> Option<Self> {
        Self::eligible(meta).then(|| Self::of(meta))
    }

    // Traces can read the tail of logs larger than the journal limit.
    // Share the identity check without imposing the journal's size policy.
    pub(crate) fn of(meta: &fs::Metadata) -> Self {
        Self {
            device: meta.dev(),
            inode: meta.ino(),
            length: meta.len(),
            modified: (meta.mtime(), meta.mtime_nsec()),
            changed: (meta.ctime(), meta.ctime_nsec()),
        }
    }
}

struct Journal {
    path: PathBuf,
    version: FileVersion,
}

impl FileVersion {
    /// Probe and read are separate operations. Require an opened regular
    /// file with the expected identity before consuming even the first byte.
    pub(crate) fn open(self, path: &Path) -> io::Result<(File, fs::Metadata)> {
        let file = File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)?;
        let meta = file.metadata()?;
        if !meta.is_file() || Self::of(&meta) != self {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok((file, meta))
    }
}

impl Journal {
    fn probe(dir: &Path) -> Option<Self> {
        let path = dir.join(JOURNAL);
        let version = FileVersion::journal(&path.symlink_metadata().ok()?)?;
        Some(Self { path, version })
    }

    fn read(self) -> Option<(String, fs::Metadata)> {
        // A link or FIFO can replace the candidate after discovery. Check
        // the opened file before reading, then the name while still pinned.
        // A concurrent append or rename will be picked up on the next beat.
        // The expected length already passed the journal cap at probe.
        let (file, meta) = self.version.open(&self.path).ok()?;
        let limit = self.version.length + 1;
        let mut text = String::with_capacity(limit as usize);
        (&file).take(limit).read_to_string(&mut text).ok()?;
        if text.len() as u64 != self.version.length
            || FileVersion::journal(&self.path.symlink_metadata().ok()?)? != self.version
        {
            return None;
        }
        Some((text, meta))
    }
}

impl Session {
    /// Standalone readers have no host scan. Only retained directories can
    /// be loaded this way, never a scratch record or a link to one.
    pub fn load(dir: &Path) -> Option<Self> {
        if open(dir) || dir.canonicalize().ok()? != std::env::current_dir().ok()?.join(dir) {
            return None;
        }
        let (mut session, mut details) = Self::from_journal(dir, Journal::probe(dir)?)?;
        details.refresh(&mut session);
        Some(session)
    }

    fn from_journal(dir: &Path, journal: Journal) -> Option<(Self, Details)> {
        let (text, meta) = journal.read()?;
        let (events, mut workers) = parse(&text);
        // Only an accepted event can establish the clock used by parse.
        let origin_ns = events.first()?.monotonic_ns;
        for w in workers.iter_mut().filter(|w| w.start == 0) {
            w.start = started(w.pid, origin_ns, w.started);
        }
        let last = events.last()?;
        let duration = last.ms;
        let ended = events
            .iter()
            .any(|e| e.name == "session.readiness.withdrawn" || e.name == "session.core.collected")
            || (!workers.is_empty() && workers.iter().all(|w| w.ended.is_some()));
        let stopping = events.iter().any(|e| e.name == "session.stop.requested");
        let state = if ended {
            State::Ended
        } else if workers
            .iter()
            .any(|w| w.ended.is_none() && host::alive(w.pid, w.start))
            || (workers.is_empty() && open(dir) && meta.modified().ok().is_some_and(recent))
        {
            if stopping {
                State::Closing
            } else {
                State::Live
            }
        } else {
            State::Interrupted
        };
        let seen = |name: &str| events.iter().any(|e| e.name == name);
        // With supervised workers the Core writes this event only for a run
        // that failed. A good one ends with its readiness withdrawn.
        let refused = seen("session.core.collected")
            && !seen("session.readiness.withdrawn")
            && events.iter().any(|e| e.name.starts_with("worker."));
        let details = Details {
            refused,
            app_pid: workers.iter().rfind(|w| w.name == APP).map(|w| w.pid),
            ..Details::default()
        };
        let (id, origin) = identity(dir)?;
        let session = Self {
            id,
            path: dir.to_owned(),
            package: String::new(),
            origin,
            started: meta.created().map(unix).unwrap_or(meta.ctime() as u64),
            events,
            workers,
            state,
            duration,
            regime: None,
            origin_ns,
            failure: None,
        };
        Some((session, details))
    }
    /// Adds the processes of the run that owns this session. A journal of the
    /// core-only regimes names one process, and the run has all of them.
    pub fn adopt(&mut self, run: &crate::runs::Run) {
        for p in &run.processes {
            let own = |w: &Worker| w.pid == p.pid && (w.start == p.start || w.start == 0);
            if !self.workers.iter().any(own) {
                self.workers.push(Worker {
                    name: p.name.clone(),
                    pid: p.pid,
                    start: p.start,
                    started: (host::nanoseconds(p.start) as f64 - self.origin_ns as f64).max(0.)
                        / 1e6,
                    ended: None,
                    code: None,
                    last: None,
                });
            }
        }
        self.regime.get_or_insert(run.regime);
        if self.package.is_empty() && run.target.contains('.') && !run.target.ends_with(".apk") {
            self.package = run.target.clone();
        }
    }
    pub fn at(&self, name: &str) -> Option<f64> {
        self.events.iter().find(|e| e.name == name).map(|e| e.ms)
    }
    pub fn short(&self) -> &str {
        let mut end = self.id.len().min(8);
        while !self.id.is_char_boundary(end) {
            end -= 1;
        }
        &self.id[..end]
    }
    /// Milliseconds so far. A quiet journal does not stop a live session.
    pub fn elapsed(&self) -> f64 {
        if self.is_live() {
            let now = unix(std::time::SystemTime::now());
            self.duration
                .max(now.saturating_sub(self.started) as f64 * 1000.)
        } else {
            self.duration
        }
    }
    pub fn is_live(&self) -> bool {
        matches!(self.state, State::Live | State::Closing)
    }
    pub fn running(&self) -> impl Iterator<Item = &Worker> {
        self.workers.iter().filter(|w| w.ended.is_none())
    }
    /// Sum of the last sample of each worker. Samples are not simultaneous.
    /// Nothing when the runtime sampled no worker, which is not zero.
    pub fn totals(&self) -> Option<Sample> {
        self.workers.iter().find_map(|w| w.last.as_ref())?;
        let mut t = Sample::default();
        for s in self.workers.iter().filter_map(|w| w.last.as_ref()) {
            t.cpu_ms += s.cpu_ms;
            t.footprint += s.footprint;
            t.resident += s.resident;
            t.threads += s.threads;
            t.idle_wakeups += s.idle_wakeups;
            t.interrupt_wakeups += s.interrupt_wakeups;
            t.mach_calls += s.mach_calls;
            t.unix_calls += s.unix_calls;
            t.switches += s.switches;
            t.pageins += s.pageins;
            t.disk_read += s.disk_read;
            t.disk_write += s.disk_write;
        }
        Some(t)
    }
    /// Preparation sessions run the system without an application.
    pub fn app(&self) -> String {
        if self.package.is_empty() && self.workers.iter().any(|w| w.name == APP) {
            "Opening app".into()
        } else if self.package.is_empty() {
            "System only".into()
        } else {
            app_name(&self.package)
        }
    }
}

/// Start time of the process a journal spawned at `ms`, or zero when the PID
/// is gone or belongs to another process.
fn started(pid: i32, origin_ns: u64, ms: f64) -> u64 {
    let spawn = origin_ns as f64 + ms * 1e6;
    host::started_ns(pid)
        .filter(|(_, ns)| (*ns as f64 - spawn).abs() < 2e9)
        .map_or(0, |(start, _)| start)
}

/// Only a scratch directory can belong to a session in progress. The runtime
/// renames it when it keeps the record and removes it otherwise.
fn open(dir: &Path) -> bool {
    dir.iter()
        .any(|p| p.to_str().is_some_and(|p| p.ends_with(".scratch")))
}

/// A positive cache entry uses the value already owned by Session. Negative
/// entries remember that this version did not provide a usable value.
#[derive(Default)]
struct Attachment {
    version: Option<FileVersion>,
    supplied: bool,
}

enum Sampled<T> {
    Retained,
    New(T),
}

impl Attachment {
    fn sample<T>(
        &mut self,
        path: PathBuf,
        read: impl FnOnce(io::Take<File>) -> io::Result<Option<T>>,
    ) -> Option<Sampled<T>> {
        let current = path.symlink_metadata().ok().filter(|m| m.is_file());
        let stamp = current.as_ref().map(FileVersion::of);
        if self.version == stamp {
            return self.supplied.then_some(Sampled::Retained);
        }
        // A failed replacement cannot inherit a prior success. A transient
        // error leaves no version, so a regular file is retried next turn.
        *self = Self::default();
        let stamp = stamp?;
        let (file, _) = stamp.open(&path).ok()?;
        let value = read(file.take(stamp.length)).ok()?;
        let after = path.symlink_metadata().ok()?;
        if !after.is_file() || FileVersion::of(&after) != stamp {
            return None;
        }
        self.version = Some(stamp);
        self.supplied = value.is_some();
        value.map(Sampled::New)
    }

    fn prefix<T>(
        &mut self,
        path: PathBuf,
        limit: u64,
        parse: impl FnOnce(&[u8]) -> Option<T>,
    ) -> Option<Sampled<T>> {
        self.sample(path, |file| {
            let mut bytes = Vec::new();
            file.take(limit).read_to_end(&mut bytes)?;
            Ok(parse(&bytes))
        })
    }
}

#[derive(Default)]
struct Details {
    refused: bool,
    app_pid: Option<i32>,
    manifest: Attachment,
    supervision: Attachment,
    activity: Attachment,
    registration: Attachment,
    broker: Attachment,
}

impl Details {
    /// Query only the dependencies that can affect the visible answer.
    /// A promoted source invalidates lower stamps: Session no longer owns
    /// their strings if this answer is later withdrawn.
    fn package(&mut self, dir: &Path) -> Option<Sampled<String>> {
        if let Some(value) = self
            .activity
            .prefix(dir.join("activity-probe.stdout"), 65536, package)
        {
            if matches!(value, Sampled::New(_)) {
                self.registration = Attachment::default();
                self.broker = Attachment::default();
            }
            return Some(value);
        }
        if let Some(pid) = self.app_pid
            && let Some(value) = self
                .registration
                .sample(dir.join("lmkd.stderr"), |file| registration(file, pid))
        {
            if matches!(value, Sampled::New(_)) {
                self.broker = Attachment::default();
            }
            return Some(value);
        }
        self.broker
            .prefix(dir.join("authority.stderr"), 1 << 20, |bytes| {
                role(&String::from_utf8_lossy(bytes))
            })
    }

    fn refresh(&mut self, s: &mut Session) -> bool {
        let mut changed = false;
        let dir = &s.path;
        let manifest = self
            .manifest
            .prefix(dir.join("regime.json"), 1 << 18, regime);
        let reason = self
            .supervision
            .prefix(dir.join("supervision.stderr"), 4096, failure);
        let app = self.package(dir);
        // A live row was just adopted and may have a run-provided target
        // and regime. Only a retained row can have stale attachment values.
        let retained = s.state == State::Ended;
        if let Some(Sampled::New(value)) = manifest {
            changed |= s.regime != Some(value);
            s.regime = Some(value);
        } else if manifest.is_none() && retained {
            changed |= s.regime.take().is_some();
        }
        match reason {
            Some(Sampled::New(value)) => {
                changed |= s.failure.as_ref() != Some(&value);
                s.failure = Some(value);
            }
            None => {
                let fallback = self.refused.then_some(COLLECTED);
                if s.failure.as_deref() != fallback {
                    s.failure = fallback.map(str::to_owned);
                    changed = true;
                }
            }
            Some(Sampled::Retained) => (),
        }
        match app {
            Some(Sampled::New(value)) => {
                changed |= s.package != value;
                s.package = value;
            }
            None if retained => {
                changed |= !s.package.is_empty();
                s.package.clear();
            }
            Some(Sampled::Retained) | None => (),
        }
        changed
    }
}

fn regime(bytes: &[u8]) -> Option<Regime> {
    let v: Value = serde_json::from_str(&String::from_utf8_lossy(bytes)).ok()?;
    Regime::parse(v["regime"].as_str()?)
}

fn failure(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    let line = text.lines().find(|l| !l.trim().is_empty())?;
    Some(
        clean(line)
            .replace("domínio: ", "domain: ")
            .replace("apresentador: ", "presenter: "),
    )
}

fn recent(t: std::time::SystemTime) -> bool {
    t.elapsed().is_ok_and(|e| e.as_secs() < 120)
}

pub fn app_name(package: &str) -> String {
    let stem = package.rsplit('.').next().unwrap_or("");
    let mut c = stem.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_else(|| "Unidentified app".into())
}

fn identity(dir: &Path) -> Option<(String, String)> {
    let mut parts: Vec<&str> = dir
        .strip_prefix(ROOT)
        .ok()?
        .iter()
        .filter_map(|p| p.to_str())
        .collect();
    if parts.last() == Some(&"session") {
        parts.pop();
    }
    let name = parts.pop()?.trim_end_matches(".scratch");
    let id = name.strip_prefix("activity-")?;
    let origin = match parts[..] {
        [.., batch, case] => format!("{} · {case}", batch.rsplit('-').next().unwrap_or(batch)),
        [one] => one.to_string(),
        [] => String::new(),
    };
    Some((id.into(), origin))
}

/// The Activity names its package in the worker's own output.
///
/// That output is buffered until the Activity ends. While it runs, the name
/// comes from the registration of the same process with the memory daemon.
fn package(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    let find = |needle: &str| {
        text.lines()
            .find_map(|l| {
                let (_, p) = l.split_once(needle)?;
                Some(clean(p.split('\'').next()?.trim()))
            })
            .filter(|p| p.contains('.') && !p.contains(' '))
    };
    find("visual: observing ").or_else(|| find("observing "))
}

/// Keep the last registration for this PID. Invalid UTF-8 anywhere
/// invalidates the stream just as with the former full-file string.
fn registration(file: io::Take<File>, pid: i32) -> io::Result<Option<String>> {
    use std::io::{BufRead, BufReader};
    let mut input = BufReader::new(file);
    let mut line = String::new();
    let mut last = None;
    let end = format!("' ({pid})");
    loop {
        match input.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => (),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => return Ok(None),
            Err(e) => return Err(e),
        }
        if line.contains(&end)
            && let Some(name) = registered(&line, pid)
        {
            last = Some(name);
        }
        line.clear();
    }
    Ok(last)
}

/// `lmkd: registered 'dev.example.app' (75778) at 0`
fn registered(text: &str, pid: i32) -> Option<String> {
    let end = format!("' ({pid})");
    text.lines().rev().find_map(|l| {
        let (_, rest) = l.split_once("registered '")?;
        let name = rest.split_once(&end)?.0;
        name.contains('.').then(|| clean(name))
    })
}

/// The broker names a client of its own with a role and an app with its package.
fn role(text: &str) -> Option<String> {
    text.lines()
        .filter(|l| l.starts_with("binder-interest ") || l.starts_with("binder-first "))
        .filter_map(|l| l.split_once(" role=")?.1.split(' ').next())
        .find(|r| r.contains('.'))
        .map(clean)
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect()
}

fn named(p: &Path, prefix: &str) -> bool {
    p.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with(prefix))
}

/// Candidate directories, newest first. Only directory entries are read.
pub fn discover(with_batches: bool) -> Vec<PathBuf> {
    let root = Path::new(ROOT);
    let mut found = Vec::new();
    for dir in subdirs(root) {
        if named(&dir, "activity-") {
            let scratch = dir.extension().is_some_and(|e| e == "scratch");
            found.push(if scratch { dir.join("session") } else { dir });
        }
    }
    if with_batches {
        for suite in subdirs(&root.join("suites")) {
            for batch in subdirs(&suite) {
                for case in subdirs(&batch) {
                    found.extend(subdirs(&case).into_iter().filter(|d| named(d, "activity-")));
                }
            }
        }
    }
    let mut dated: Vec<_> = found
        .into_iter()
        .filter_map(|p| {
            let meta = p.join(JOURNAL).symlink_metadata().ok()?;
            FileVersion::eligible(&meta).then_some(())?;
            Some((meta.created().ok()?, p))
        })
        .collect();
    dated.sort_by(|a, b| b.cmp(a));
    dated.into_iter().map(|(_, p)| p).collect()
}

/// Directories of runs that started and have no journal yet. Watching them
/// is how an interface notices the first event.
pub fn opening() -> Vec<PathBuf> {
    subdirs(Path::new(ROOT))
        .into_iter()
        .filter(|d| named(d, "activity-") && d.extension().is_some_and(|e| e == "scratch"))
        .filter(|d| d.metadata().and_then(|m| m.modified()).is_ok_and(recent))
        .flat_map(|d| [d.join("session"), d])
        .filter(|d| d.is_dir() && !d.join(JOURNAL).exists())
        .collect()
}

#[derive(Clone, Copy)]
pub struct Scan(pub fn() -> Vec<Run>);
impl Default for Scan {
    fn default() -> Self {
        Self(runs::list)
    }
}

/// Parsed sessions, reused while the journal has not changed.
#[derive(Default)]
pub struct Sessions {
    // The visible items own the event vectors. Only a finished, retained
    // journal can be reused without another liveness and ownership check.
    cache: HashMap<PathBuf, (FileVersion, usize, Details)>,
    dirs: Vec<PathBuf>,
    /// Lists the runs of the host. Tests replace it, because another checkout
    /// may be running an app at the same time.
    pub scan: Scan,
    pub items: Vec<Session>,
    /// Runs in progress, with or without a session that can be read.
    pub runs: Vec<Run>,
}

impl Sessions {
    /// Returns whether anything visible changed.
    pub fn refresh(&mut self, limit: usize) -> bool {
        self.dirs = discover(true);
        self.dirs.truncate(limit);
        self.read(None)
    }
    /// The same without looking for new directories, for a timer. A file
    /// event announces those, and walking every batch costs more than the rest.
    pub fn beat(&mut self, limit: usize) -> bool {
        if self.dirs.is_empty() || self.unread().any(|r| !r.private) {
            return self.refresh(limit);
        }
        self.read(Some(limit))
    }
    fn read(&mut self, rediscover: Option<usize>) -> bool {
        // Probe before moving any rows. The same observation detects a
        // missing journal on a timer and supplies its cache key on a hit.
        let journals: Vec<_> = self.dirs.iter().map(|dir| Journal::probe(dir)).collect();
        if let Some(limit) = rediscover
            && journals.iter().any(Option::is_none)
        {
            return self.refresh(limit);
        }
        let mut items = Vec::with_capacity(self.dirs.len());
        let mut seen = HashMap::with_capacity(self.cache.len());
        let runs = (self.scan.0)();
        let mut changed = runs != self.runs;
        for (dir, journal) in self.dirs.iter().zip(journals) {
            let Some(journal) = journal else {
                continue;
            };
            let version = journal.version;
            if let Some((path, (prior, index, mut details))) = self.cache.remove_entry(dir)
                && prior == version
                && let Some(s) = self.items.get_mut(index)
                && s.path == path
                && s.state == State::Ended
            {
                // Insertion or removal can move an otherwise unchanged row.
                // A cache entry is consumed once. Keep old indexes stable
                // until all remaining rows have been compared.
                changed |= index != items.len();
                changed |= details.refresh(s);
                seen.insert(path, (version, items.len(), details));
                items.push(std::mem::take(s));
                continue;
            }
            let Some((s, mut details)) = Session::from_journal(dir, journal) else {
                continue;
            };
            // Resolve private ownership before opening any ancillary file.
            let Some(mut s) = owned(s, &runs) else {
                continue;
            };
            details.refresh(&mut s);
            if !changed {
                changed = self.items.get(items.len()) != Some(&s);
            }
            if s.state == State::Ended && !open(dir) {
                seen.insert(dir.clone(), (version, items.len(), details));
            }
            items.push(s);
        }
        self.cache = seen;
        changed |= items.len() != self.items.len();
        self.items = items;
        self.runs = runs;
        changed
    }
    /// Runs that no readable session describes: just started, private or
    /// waiting for the first event.
    pub fn unread(&self) -> impl Iterator<Item = &Run> {
        self.runs
            .iter()
            .filter(|r| !self.live().any(|s| s.workers.iter().any(|w| r.owns(w))))
    }
    /// Run that owns a live session.
    pub fn run(&self, s: &Session) -> Option<&Run> {
        self.runs
            .iter()
            .find(|r| s.is_live() && s.workers.iter().any(|w| r.owns(w)))
    }
    pub fn live(&self) -> impl Iterator<Item = &Session> {
        self.items.iter().filter(|s| s.is_live())
    }
}

/// Withdrawal can precede scratch cleanup. Neither a terminal event nor a
/// missing process makes a private journal public. Check before attachments.
fn owned(mut s: Session, runs: &[Run]) -> Option<Session> {
    if !open(&s.path) {
        return Some(s);
    }
    if s.workers.is_empty() {
        // Keep early journal progress only while no private run can own it.
        return (s.state != State::Ended && !runs.iter().any(|r| r.private)).then_some(s);
    }
    // A zero start means the process could not be identified. Do not let
    // the order of the host scan decide between conflicting owners.
    let mut owners = runs
        .iter()
        .filter(|r| s.workers.iter().any(|w| w.pid > 0 && w.start != 0 && r.owns(w)));
    let owner = owners.next()?;
    if owner.private || owners.next().is_some() {
        return None;
    }
    if s.is_live() {
        s.adopt(owner);
    }
    Some(s)
}

/// Presentation receipts printed by the host presenter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frames {
    pub times: Vec<f64>,
    pub dropped: usize,
    pub first_frame_ms: Option<f64>,
    pub window_prepare_ms: Option<f64>,
    pub receipt_ms: Option<f64>,
}

/// The preview can grow after the last journal entry. A missing file is a
/// cacheable observation. A failed probe must retire the previous reading.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PreviewVersion(Option<FileVersion>);

// The preview-only chart and the multi-file Inspector must agree on
// admissible paths, including when an optional file has not appeared yet.
pub(crate) fn session_dir(session: &Session) -> io::Result<&Path> {
    let dir = &session.path;
    if !dir.starts_with(ROOT) || dir.canonicalize()? != std::env::current_dir()?.join(dir) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(dir)
}

pub(crate) fn optional_version(path: &Path) -> io::Result<Option<FileVersion>> {
    match path.symlink_metadata() {
        Ok(m) if m.is_file() => Ok(Some(FileVersion::of(&m))),
        Ok(_) => Err(io::ErrorKind::InvalidData.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

impl PreviewVersion {
    pub fn probe(session: &Session) -> io::Result<Self> {
        optional_version(&session_dir(session)?.join("preview.stdout")).map(Self)
    }

    /// Only a complete, unchanged preview can supply a series. Avoid reading
    /// a prefix as if it represented the session's entire presentation.
    pub fn read(self, session: &Session) -> io::Result<Frames> {
        let Some(version) = self.0 else {
            return Ok(Frames::default());
        };
        if version.length > crate::windows::LIMIT {
            return Ok(Frames::default());
        }
        let (file, _) = version.open(&session.path.join("preview.stdout"))?;
        let mut bytes = Vec::with_capacity(version.length as usize);
        file.take(version.length).read_to_end(&mut bytes)?;
        if Self::probe(session)? != self || bytes.len() as u64 != version.length {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Frames::from_bytes(&bytes))
    }
}

impl Frames {
    pub fn read(session: &Session) -> Self {
        PreviewVersion::probe(session)
            .and_then(|version| version.read(session))
            .unwrap_or_default()
    }

    pub(crate) fn from_bytes(bytes: &[u8]) -> Self {
        std::str::from_utf8(bytes).map(Self::parse).unwrap_or_default()
    }

    pub fn parse(text: &str) -> Self {
        let mut f = Self::default();
        let after = |l: &str, key: &str| {
            let mut fields = l.split_ascii_whitespace().filter_map(|s| s.strip_prefix(key));
            let number = fields.next()?.parse::<f64>().ok()?;
            (fields.next().is_none() && number.is_finite() && number >= 0.).then_some(number)
        };
        let mut valid = true;
        for l in text.lines().take(65536) {
            if let Some(rest) = l.strip_prefix("presented=") {
                if valid {
                    let frame = rest.split_once(' ').and_then(|(n, _)| n.parse::<u64>().ok());
                    if let Some(time) = after(l, "time=")
                        && frame.is_some_and(|n| (1..(1 << 62)).contains(&n))
                        && f.times.last().is_none_or(|prev| {
                            time >= *prev && ((time - prev) * 1000.) <= f32::MAX as f64
                        })
                    {
                        f.times.push(time);
                    } else {
                        // Dropping only the bad receipt would invent an interval
                        // spanning the gap. Keep independent window diagnostics.
                        valid = false;
                        f.times.clear();
                    }
                }
            } else if l.starts_with("drawable dropped") {
                f.dropped += 1;
            } else if l.starts_with("first_frame_ms=") {
                f.first_frame_ms = after(l, "first_frame_ms=");
            } else if l.starts_with("window_prepare_ms=") {
                f.window_prepare_ms = after(l, "window_prepare_ms=");
            } else if l.starts_with("displayed=") {
                f.receipt_ms = after(l, "mean_receipt_to_display_ms=");
            }
        }
        f
    }
    /// Intervals between consecutive receipts, in milliseconds.
    pub fn intervals(&self) -> Vec<f64> {
        self.times
            .windows(2)
            .map(|w| (w[1] - w[0]) * 1000.)
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Info,
    Warn,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Clock of the host. The guest changes its own time zone during boot.
    pub time: String,
    /// Milliseconds since the epoch. Lines without a clock inherit it.
    pub at: u64,
    pub level: Level,
    /// Worker, test case or interface that produced the line.
    pub source: String,
    pub pid: String,
    pub tid: String,
    pub tag: String,
    pub text: String,
    pub file: PathBuf,
    pub number: usize,
}

const MASK: &str = "[redacted]";

/// Android threadtime format, with plain text as the fallback.
pub fn line(source: &str, text: &str, file: &Path, number: usize) -> Line {
    let mut l = Line {
        time: String::new(),
        at: 0,
        level: Level::Info,
        source: source.into(),
        pid: String::new(),
        tid: String::new(),
        tag: String::new(),
        text: String::new(),
        file: file.into(),
        number,
    };
    let mut rest = text;
    let mut next = || {
        rest = rest.trim_start();
        let end = rest.find(' ').unwrap_or(rest.len());
        let (word, tail) = rest.split_at(end);
        rest = tail;
        word
    };
    let (date, time, pid, tid, level) = (next(), next(), next(), next(), next());
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let mut authorization = false;
    if date.len() == 5
        && date.as_bytes()[2] == b'-'
        && digits(pid)
        && digits(tid)
        && level.len() == 1
    {
        l.level = match level {
            "E" | "F" => Level::Error,
            "W" => Level::Warn,
            _ => Level::Info,
        };
        l.time = clean(time);
        l.pid = pid.into();
        l.tid = tid.into();
        let body = rest.trim_start();
        let (tag, body) = body.split_once(": ").unwrap_or(("", body));
        // Threadtime can split a header into its name (tag) and value
        // (body). A key=value in a tag is also visible to the UI.
        let tag = tag.trim();
        l.tag = clean(tag);
        authorization = ends_with_key(&l.tag, "authorization")
            || (tag.len() != l.tag.len() && ends_with_key(tag, "authorization"));
        if l.tag.contains(['=', ':']) {
            let (masked, incomplete) = redact(l.tag, false);
            l.tag = masked;
            if incomplete {
                // The separator may fall inside a quoted value. Its tail
                // has no independent key for another pass to recognize.
                l.text = MASK.into();
                return l;
            }
        }
        l.text = clean(body);
    } else {
        l.text = clean(text);
        let head = text
            .get(..text.len().min(160))
            .unwrap_or(text)
            .to_lowercase();
        l.level = if ["error", "failed", "exception", "traceback", "fatal"]
            .iter()
            .any(|w| head.contains(w))
        {
            Level::Error
        } else if head.contains("warn") || head.starts_with("policy ") || head.contains("denied") {
            Level::Warn
        } else {
            Level::Info
        };
    }
    l.text = redact(l.text, authorization).0;
    l
}

// Keep spaces inside quoted values. A truncated quote, including a cut
// at clean's length limit, makes the remaining text part of the value.
fn value_len(value: &str) -> Option<usize> {
    if let Some(quote @ (b'"' | b'\'')) = value.as_bytes().first().copied() {
        let mut escaped = false;
        for (i, &b) in value.as_bytes().iter().enumerate().skip(1) {
            if !escaped && b == quote {
                return Some(i + 1);
            }
            escaped = !escaped && b == b'\\';
        }
        return None;
    }
    Some(value.find(' ').unwrap_or(value.len()))
}

fn authorization_len(value: &str) -> Option<usize> {
    let Some((scheme, rest)) = value.split_once(' ') else {
        return None;
    };
    if scheme.eq_ignore_ascii_case("basic") || scheme.eq_ignore_ascii_case("bearer") {
        let credentials = rest.trim_start_matches(' ');
        if !credentials.is_empty() {
            return Some(value.len() - credentials.len() + value_len(credentials)?);
        }
    }
    // Unknown schemes may carry multiple parameters. Do not expose a suffix.
    None
}

fn ends_with_key(text: &str, key: &str) -> bool {
    text.as_bytes()[text.len().saturating_sub(key.len())..].eq_ignore_ascii_case(key.as_bytes())
}

/// Mask every recognized field in source order. Reuse clean's owned buffer
/// unchanged on the ordinary path without allocating a lowercase copy.
/// A true flag means the value may continue beyond this fragment.
fn redact(text: String, authorization: bool) -> (String, bool) {
    let mut result = String::new();
    let mut copied = 0;
    let mut incomplete = false;
    let mut mask = |at: usize, header: bool| {
        if !result.is_empty() && at <= copied {
            return;
        }
        let value = text[at..].trim_start_matches(' ');
        let start = text.len() - value.len();
        if result.is_empty() {
            result.reserve(text.len());
        }
        result.push_str(&text[copied..start]);
        result.push_str(MASK);
        let len = if header {
            authorization_len(value)
        } else {
            value_len(value)
        };
        incomplete = len.is_none();
        copied = start + len.unwrap_or(value.len());
    };
    if authorization {
        mask(0, true);
    }
    for (i, separator) in text.match_indices(['=', ':']) {
        // Only slice the original string at ASCII delimiters. A fixed
        // lookbehind can start in the middle of a UTF-8 code point.
        let ends = |key: &str| ends_with_key(&text[..i], key);
        if separator == "=" && (ends("token") || ends("password") || ends("secret")) {
            mask(i + 1, false);
        } else if separator == ":" && ends("authorization") {
            mask(i + 1, true);
        }
    }
    if result.is_empty() {
        return (text, false);
    }
    result.push_str(&text[copied..]);
    (result, incomplete)
}

/// Milliseconds since midnight of `hh:mm:ss.mmm`.
fn of_day(time: &str) -> Option<u64> {
    let (clock, ms) = time.split_once('.').unwrap_or((time, "0"));
    let mut p = clock.split(':').map(|n| n.parse::<u64>().ok());
    let (h, m, s) = (p.next()??, p.next()??, p.next()??);
    Some(((h * 60 + m) * 60 + s) * 1000 + ms.get(..3).unwrap_or(ms).parse::<u64>().ok()?)
}

/// Moment of a guest clock reading, given the previous line of the same file.
/// The first lines use the zone of the host and the rest the zone of the guest.
fn place(day: u64, last: u64, end: u64) -> u64 {
    const DAY: i64 = 86_400_000;
    const SLACK: i64 = 60_000;
    const QUARTER: i64 = 900_000;
    let (day, last, end) = (day as i64, last as i64, end as i64);
    let host = of_day(&format::time(last as u64 / 1000))
        .map_or(0, |h| h as i64 - last / 1000 * 1000 % DAY);
    let found = [0, host]
        .into_iter()
        .flat_map(|zone| [-1, 0, 1].map(|n| (last / DAY + n) * DAY + day - zone))
        .filter(|at| *at >= last - SLACK && *at <= end.saturating_add(SLACK))
        .min();
    // Any other zone is a whole number of quarters of an hour away.
    found.unwrap_or_else(|| last - SLACK + (day - last + SLACK).rem_euclid(QUARTER)) as u64
}

/// Last `limit` lines of each worker of one session, in time order.
pub fn logs(session: &Session, limit: usize) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut files: Vec<_> = fs::read_dir(&session.path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|e| e == "stderr" || e == "stdout")
                && p.symlink_metadata().is_ok_and(|m| m.is_file())
        })
        .collect();
    files.sort();
    for file in files {
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        if !id(&name) {
            continue;
        }
        let end = file
            .metadata()
            .and_then(|m| m.modified())
            .map(unix)
            .unwrap_or(u64::MAX / 2000);
        let mut last = session.started * 1000;
        lines.extend(tail(&file, &name, limit).into_iter().map(|mut l| {
            if let Some(day) = of_day(&l.time) {
                last = place(day, last, end * 1000);
                l.time = format!("{}.{:03}", format::time(last / 1000), last % 1000);
            }
            l.at = last;
            l
        }));
    }
    lines.retain(|l| !l.text.is_empty());
    // Stable, so the lines of one worker keep the order of their file.
    lines.sort_by_key(|l| l.at);
    lines
}

/// Bytes of a file that can hold the lines an interface keeps.
const WINDOW: u64 = 1 << 20;

/// Last `limit` lines that are not empty, with their number in the file.
pub fn tail(file: &Path, source: &str, limit: usize) -> Vec<Line> {
    if limit == 0 {
        return Vec::new();
    }
    let Ok((first, bytes, offset)) = window(file) else {
        return Vec::new();
    };
    let whole = &bytes[offset..];
    // Traces uses physical numbers for selection. Count the empty segment
    // after a final LF as well, then skip blanks only after numbering.
    let last = first + whole.iter().filter(|b| **b == b'\n').count();
    let mut lines: Vec<_> = whole
        .rsplit(|b| *b == b'\n')
        .enumerate()
        .filter(|(_, raw)| !raw.is_empty())
        .take(limit)
        .map(|(n, raw)| line(source, &String::from_utf8_lossy(raw), file, last - n))
        .collect();
    lines.reverse();
    lines
}

/// Physical line number, bounded suffix and offset of its first whole line.
/// EOF before the measured end invalidates the entire snapshot.
fn window(file: &Path) -> io::Result<(usize, Vec<u8>, usize)> {
    let mut f = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(file)?;
    let before = f.metadata()?;
    if !before.is_file() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // Reuse the suffix buffer to count the prefix. No writer can extend
    // this read past the length observed on the open regular file.
    let mut bytes = vec![0; before.len().min(WINDOW) as usize];
    let mut left = before.len().saturating_sub(WINDOW);
    let mut number = 1;
    let mut boundary = true;
    while left > 0 {
        let size = left.min(1 << 16).min(WINDOW) as usize;
        let chunk = &mut bytes[..size];
        f.read_exact(chunk)?;
        number += chunk.iter().filter(|b| **b == b'\n').count();
        boundary = chunk[size - 1] == b'\n';
        left -= size as u64;
    }
    f.read_exact(&mut bytes)?;
    // Discovery precedes opening. Discard replacement or mutation, including
    // growth that might also be a truncate and rewrite. Retry on refresh.
    let after = file.symlink_metadata()?;
    if !after.is_file() || FileVersion::of(&before) != FileVersion::of(&after) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // A continuation could have lost the key needed by redact.
    let offset = if boundary {
        0
    } else {
        number += 1;
        bytes
            .iter()
            .position(|b| *b == b'\n')
            .map_or(bytes.len(), |i| i + 1)
    };
    Ok((number, bytes, offset))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_numbers_lines_of_a_long_file() {
        let path = std::env::temp_dir().join(format!("aether-tail-{}", std::process::id()));
        let mut text: String = (1..=90_000).map(|n| format!("plain line {n}\n")).collect();
        text += "\nlast";
        assert!(text.len() as u64 > WINDOW);
        fs::write(&path, &text).unwrap();
        let lines = tail(&path, "x", 3);
        let seen: Vec<_> = lines.iter().map(|l| (l.number, l.text.as_str())).collect();
        assert_eq!(
            seen,
            [
                (89_999, "plain line 89999"),
                (90_000, "plain line 90000"),
                (90_002, "last")
            ]
        );
        fs::write(&path, "a\nb\n").unwrap();
        assert_eq!(tail(&path, "x", 9)[1].number, 2);
        fs::remove_file(&path).unwrap();
        assert!(tail(&path, "x", 9).is_empty());
    }

    const JOURNAL: &str = r#"{"event":"session.prepare","monotonic_ns":1000000}
{"event":"worker.vold.started","monotonic_ns":3000000,"pid":7,"timebase":[125,3],"user_ticks":24,"system_ticks":0,"threads":2,"footprint_bytes":10,"start_ticks":99}
bad
{"event":"worker.vold.before_cleanup","monotonic_ns":5000000,"pid":7,"returncode":-15}
{"event":"worker.vold.already_exited.reaped","monotonic_ns":6000000,"pid":7,"returncode":-15}
"#;

    #[test]
    fn workers_follow_the_journal() {
        let (events, workers) = parse(JOURNAL);
        assert_eq!(events.len(), 4);
        assert_eq!(workers.len(), 1);
        let w = &workers[0];
        assert_eq!((w.name.as_str(), w.pid, w.start), ("vold", 7, 99));
        assert_eq!((w.started, w.ended, w.code), (2., Some(5.), Some(-15)));
        assert!((w.last.as_ref().unwrap().cpu_ms - 0.001).abs() < 1e-9);
    }

    #[test]
    fn a_core_only_journal_still_has_its_app() {
        let text = r#"{"event":"activity.spawn","monotonic_ns":75403494862041,"pid":17664}
{"event":"activity.reaped","monotonic_ns":75403994862041,"pid":17664}
{"event":"session.core.collected","monotonic_ns":75404494862041}"#;
        let (_, w) = parse(text);
        assert_eq!(
            (w.len(), w[0].name.as_str(), w[0].ended),
            (1, APP, Some(500.))
        );
        let s = Session {
            workers: w,
            ..Default::default()
        };
        assert_eq!(s.totals(), None, "no sample is not zero");
        // A journal with supervised workers names the Activity by itself.
        let (_, w) = parse(&format!("{JOURNAL}{text}"));
        assert!(w.iter().all(|w| w.name == "vold"));
    }

    #[test]
    fn only_the_spawned_process_counts_as_alive() {
        let pid = std::process::id() as i32;
        let (start, ns) = host::started_ns(pid).unwrap();
        assert_eq!(started(pid, ns, 1.), start);
        assert_eq!(started(pid, ns + 60_000_000_000, 0.), 0);
        assert_eq!(started(-1, ns, 0.), 0);
    }

    fn live(path: &str, pid: i32) -> Session {
        Session {
            path: path.into(),
            state: State::Live,
            workers: vec![Worker {
                name: APP.into(),
                pid,
                start: 5,
                started: 0.,
                ended: None,
                code: None,
                last: None,
            }],
            ..Default::default()
        }
    }
    #[test]
    fn a_private_run_hides_the_record_it_is_writing() {
        let process = |name: &str, pid| crate::runs::Process {
            name: name.into(),
            pid,
            start: 5,
        };
        let run = |private| Run {
            pid: 8,
            start: 5,
            at: 0,
            target: "org.a.calc".into(),
            regime: Regime::QuickCore,
            bench: false,
            private,
            processes: vec![process("aether", 8), process(APP, 9)],
        };
        let path = "target/differential/activity-a.scratch/session";
        assert_eq!(owned(live(path, 9), &[run(true)]), None);
        assert_eq!(owned(live(path, 77), &[run(true)]), None, "not known yet");
        assert!(owned(live("target/differential/activity-a", 77), &[run(true)]).is_some());
        let s = owned(live(path, 9), &[run(false)]).unwrap();
        assert_eq!(s.workers.len(), 2);
        assert_eq!(
            (s.package.as_str(), s.regime),
            ("org.a.calc", Some(Regime::QuickCore))
        );
    }

    #[test]
    fn the_broker_names_the_app_with_its_package() {
        let text = "binder-interest us=1 pid=2 role=quickcore_activity name=vold code=2\nbinder-first us=1 pid=3 role=org.fossify.math name=activity code=25\n";
        assert_eq!(role(text).as_deref(), Some("org.fossify.math"));
        assert_eq!(role("binder-offer us=1 pid=2 name=a.b\n"), None);
    }

    #[test]
    fn frames_use_receipts() {
        let f = Frames::parse(
            "first_frame_ms=50.5\ndrawable dropped frame=1\npresented=1 time=10.0\npresented=2 time=10.5\ndisplayed=2 mean_map_ms=0.1 mean_receipt_to_display_ms=34.5\n",
        );
        assert_eq!(f.intervals(), [500.]);
        assert_eq!(
            (f.dropped, f.first_frame_ms, f.receipt_ms),
            (1, Some(50.5), Some(34.5))
        );
    }

    #[test]
    fn threadtime_and_plain_lines() {
        let p = Path::new("x");
        let l = line(
            "managed",
            "12-17 11:55:54.424 70377 70380 W art-launch: no: page",
            p,
            3,
        );
        assert_eq!(
            (l.level, l.tid.as_str(), l.tag.as_str()),
            (Level::Warn, "70380", "art-launch")
        );
        assert_eq!(l.text, "no: page");
        assert_eq!(
            line("x", "request failed token=abc next", p, 1).text,
            "request failed token=[redacted] next"
        );
        assert_eq!(line("x", "ready", p, 1).level, Level::Info);
    }

    #[test]
    fn guest_zone_changes_do_not_move_a_line() {
        // 2026-12-17 12:14:10 UTC, whatever the zone of the host.
        let start = 1_797_509_650_000;
        let end = start + 40_000;
        let utc = of_day("12:14:13.201").unwrap();
        assert_eq!(place(utc, start, end), start + 3_201);
        let host = of_day(&format::time(start / 1000 + 4)).unwrap();
        assert_eq!(place(host, start + 3_201, end), start + 4_000);
        // A third zone, 45 minutes past the hour.
        assert_eq!(
            place(of_day("17:59:20.500").unwrap(), start, end),
            start + 10_500
        );
        // Midnight in between.
        let late = 1_797_551_990_000;
        assert_eq!(
            place(of_day("00:00:05").unwrap(), late, late + 60_000),
            late + 15_000
        );
        assert_eq!(of_day("—"), None);
    }

    #[test]
    fn a_live_app_is_named_by_its_own_registration() {
        let text = "lmkd: registered 'system' (7) at -900\nlmkd: registered 'dev.aether.probes.counter' (8) at 0\n";
        assert_eq!(
            registered(text, 8).as_deref(),
            Some("dev.aether.probes.counter")
        );
        assert_eq!((registered(text, 7), registered(text, 9)), (None, None));
    }

    #[test]
    fn identity_of_live_kept_and_batch_sessions() {
        let root = Path::new(ROOT);
        assert_eq!(
            identity(&root.join("activity-ab.scratch/session")),
            Some(("ab".into(), "".into()))
        );
        assert_eq!(
            identity(&root.join("activity-ab")),
            Some(("ab".into(), "".into()))
        );
        assert_eq!(
            identity(&root.join("suites/m06/20261217-fc59/v6-public/activity-ab")),
            Some(("ab".into(), "fc59 · v6-public".into()))
        );
        assert_eq!(app_name("dev.aether.probes.counter"), "Counter");
    }
}
