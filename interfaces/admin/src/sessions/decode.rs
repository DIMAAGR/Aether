//! Decode published events without probing processes or acquiring Gates.
//! Incomplete owner records must not advance the Inspector's proof of state.
use super::{APP, Event, Sample, Worker};
use crate::journal::clean;
use serde_json::Value;

const MAX_EVENTS: usize = 4096;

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
