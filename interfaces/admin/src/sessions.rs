//! Sessions reconstructed from the activation journal each run publishes.
//!
//! A live run writes under `activity-<id>.scratch/session`. With `-l` the
//! directory is kept as `activity-<id>`, and the executor moves it into its
//! case. Reading never starts, renews or delays a session.
use crate::{
    format, host,
    journal::{ROOT, clean, id},
    workspace::unix,
};
use serde_json::Value;
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, Read},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

const JOURNAL: &str = "activation.jsonl";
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
    pub last: Sample,
}

/// Worker that hosts the Activity of an app.
pub const APP: &str = "activity-probe";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    Live,
    Closing,
    #[default]
    Ended,
    /// The journal stops before the withdrawal and no worker is left.
    Interrupted,
}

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

pub fn parse(text: &str) -> (Vec<Event>, Vec<Worker>) {
    let mut origin = None;
    let mut events = Vec::new();
    let mut workers: Vec<Worker> = Vec::new();
    for line in text.lines().take(MAX_EVENTS) {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let (Some(name), Some(at)) = (v["event"].as_str(), v["monotonic_ns"].as_u64()) else {
            continue;
        };
        let name = clean(name);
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
                    last: Sample::default(),
                });
            } else if step.ends_with("reaped")
                && let Some(w) = workers.iter_mut().rfind(|w| w.pid == pid)
            {
                w.ended = Some(ms);
                w.code = code;
            }
        }
        if let (Some(pid), Some(s)) = (pid, &taken)
            && let Some(w) = workers.iter_mut().rfind(|w| w.pid == pid)
        {
            w.last = s.clone();
        }
        events.push(Event {
            name,
            ms,
            pid,
            code,
            sample: taken,
        });
    }
    (events, workers)
}

impl Session {
    pub fn load(dir: &Path) -> Option<Self> {
        let journal = dir.join(JOURNAL);
        let meta = journal.symlink_metadata().ok()?;
        if !meta.is_file() || meta.len() > 8 << 20 {
            return None;
        }
        let text = fs::read_to_string(&journal).ok()?;
        let (events, workers) = parse(&text);
        let last = events.last()?;
        let duration = last.ms;
        let ended = events
            .iter()
            .any(|e| e.name == "session.readiness.withdrawn")
            || (!workers.is_empty() && workers.iter().all(|w| w.ended.is_some()));
        let stopping = events.iter().any(|e| e.name == "session.stop.requested");
        let state = if ended {
            State::Ended
        } else if workers
            .iter()
            .any(|w| w.ended.is_none() && host::alive(w.pid, w.start))
            || (workers.is_empty() && meta.modified().ok().is_some_and(recent))
        {
            if stopping {
                State::Closing
            } else {
                State::Live
            }
        } else {
            State::Interrupted
        };
        let (id, origin) = identity(dir)?;
        Some(Self {
            id,
            path: dir.to_owned(),
            package: package(dir, &workers),
            origin,
            started: meta.created().map(unix).unwrap_or(meta.ctime() as u64),
            events,
            workers,
            state,
            duration,
        })
    }
    pub fn at(&self, name: &str) -> Option<f64> {
        self.events.iter().find(|e| e.name == name).map(|e| e.ms)
    }
    pub fn short(&self) -> &str {
        &self.id[..self.id.len().min(8)]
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
    pub fn totals(&self) -> Sample {
        let mut t = Sample::default();
        for s in self.workers.iter().map(|w| &w.last) {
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
        t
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
fn package(dir: &Path, workers: &[Worker]) -> String {
    let find = |file: &str, needle: &str| {
        let mut text = String::new();
        File::open(dir.join(file))
            .ok()?
            .take(65536)
            .read_to_string(&mut text)
            .ok()?;
        text.lines()
            .find_map(|l| {
                let (_, p) = l.split_once(needle)?;
                Some(clean(p.split('\'').next()?.trim()))
            })
            .filter(|p| p.contains('.') && !p.contains(' '))
    };
    find("activity-probe.stdout", "visual: observing ")
        .or_else(|| find("activity-probe.stdout", "observing "))
        .or_else(|| {
            let w = workers.iter().rfind(|w| w.name == APP)?;
            let text = fs::read_to_string(dir.join("lmkd.stderr")).ok()?;
            registered(&text, w.pid)
        })
        .unwrap_or_default()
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
        .filter_map(|p| Some((p.join(JOURNAL).metadata().ok()?.created().ok()?, p)))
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

/// Parsed sessions, reused while the journal has not changed.
#[derive(Default)]
pub struct Sessions {
    cache: HashMap<PathBuf, (u64, Session)>,
    pub items: Vec<Session>,
}

impl Sessions {
    /// Returns whether anything visible changed.
    pub fn refresh(&mut self, limit: usize) -> bool {
        let mut items = Vec::new();
        let mut seen = HashMap::new();
        for dir in discover(true).into_iter().take(limit) {
            let len = dir.join(JOURNAL).metadata().map_or(0, |m| m.len());
            let cached = self
                .cache
                .remove(&dir)
                .filter(|(l, s)| *l == len && !s.is_live())
                .map(|(_, s)| s);
            let Some(s) = cached.or_else(|| Session::load(&dir)) else {
                continue;
            };
            seen.insert(dir, (len, s.clone()));
            items.push(s);
        }
        self.cache = seen;
        let changed = items != self.items;
        self.items = items;
        changed
    }
    pub fn live(&self) -> impl Iterator<Item = &Session> {
        self.items.iter().filter(|s| s.is_live())
    }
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

impl Frames {
    pub fn read(session: &Session) -> Self {
        fs::read_to_string(session.path.join("preview.stdout"))
            .map(|t| Self::parse(&t))
            .unwrap_or_default()
    }
    pub fn parse(text: &str) -> Self {
        let mut f = Self::default();
        let after = |l: &str, key: &str| {
            l.split_once(key)
                .and_then(|(_, v)| v.split_whitespace().next()?.parse::<f64>().ok())
        };
        for l in text.lines().take(65536) {
            if l.starts_with("presented=") {
                f.times.extend(after(l, "time="));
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
        l.tag = clean(tag.trim());
        l.text = clean(body);
    } else {
        l.text = redact(&clean(text));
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
    l.text = redact(&l.text);
    l
}

/// Values that look like secrets never reach an interface.
fn redact(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    for key in ["token=", "password=", "secret=", "authorization: "] {
        if let Some(at) = lower.find(key)
            && text.is_char_boundary(at + key.len())
        {
            let end = at + key.len();
            let stop = text[end..].find(' ').map_or(text.len(), |n| end + n);
            return format!("{}[redacted]{}", &text[..end], &text[stop..]);
        }
    }
    text.into()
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
    let (first, bytes) = window(file).unwrap_or_default();
    let lines: Vec<_> = bytes
        .split(|b| *b == b'\n')
        .enumerate()
        .filter(|(_, raw)| !raw.is_empty())
        .collect();
    lines[lines.len().saturating_sub(limit)..]
        .iter()
        .map(|(n, raw)| line(source, &String::from_utf8_lossy(raw), file, first + n))
        .collect()
}

/// End of the file and the number of its first whole line. What comes before
/// is only counted, so a long log costs no allocation per line.
fn window(file: &Path) -> io::Result<(usize, Vec<u8>)> {
    let mut f = File::open(file)?;
    let mut left = f.metadata()?.len().saturating_sub(WINDOW);
    let cut = left > 0;
    let mut number = 1;
    let mut chunk = vec![0; if cut { 1 << 16 } else { 0 }];
    while left > 0 {
        let size = chunk.len().min(left as usize);
        let n = f.read(&mut chunk[..size])?;
        if n == 0 {
            break;
        }
        number += chunk[..n].iter().filter(|b| **b == b'\n').count();
        left -= n as u64;
    }
    let mut bytes = Vec::new();
    f.take(2 * WINDOW).read_to_end(&mut bytes)?;
    if cut {
        // The window starts inside a line.
        let end = bytes.iter().position(|b| *b == b'\n').unwrap_or(0);
        bytes.drain(..=end.min(bytes.len().saturating_sub(1)));
        number += 1;
    }
    Ok((number, bytes))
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
        assert!((w.last.cpu_ms - 0.001).abs() < 1e-9);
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
