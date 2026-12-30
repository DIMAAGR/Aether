//! What ART wrote about its heap, per process of a session.
//!
//! ART logs a collection only when it was slow or explicitly requested, so
//! this is what was reported and never the number of collections that ran.
//! Lines come from the logs a session kept. Nothing asks the runtime.
use crate::sessions::{self, Session};
use std::{
    fs::File,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
};

const LIMIT: u64 = 16 * crate::units::MIB;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Runtime {
    /// Name of the log the process wrote to, such as `activity-probe`.
    pub source: String,
    /// Name ART printed, which is cut by Android.
    pub process: String,
    pub pid: String,
    /// `CollectorTypeSS`, without the common prefix.
    pub collector: String,
    pub reported: usize,
    pub freed: u64,
    pub paused_ms: f64,
    pub longest_ms: f64,
    /// Heap in use and its size after the last reported collection.
    pub heap: Option<(u64, u64)>,
    /// Guest clock of the last reported collection.
    pub last: String,
    pub file: PathBuf,
    /// Line of the last reported collection, or of the start of the runtime.
    pub line: usize,
}

/// Runtimes of the session, in the order in which their logs name them.
pub fn read(session: &Session) -> Vec<Runtime> {
    let mut all = Vec::new();
    for path in logs(&session.path) {
        let source = path.file_stem().unwrap_or_default().to_string_lossy();
        let Ok(file) = File::open(&path) else {
            continue;
        };
        let mut found = Vec::new();
        let mut input = BufReader::new(file.take(LIMIT));
        let (mut line, mut number) = (Vec::new(), 0);
        while input.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
            number += 1;
            if holds(&line, b"heap.cc:") {
                let l = sessions::line(&source, &String::from_utf8_lossy(&line), &path, number);
                add(&mut found, &l);
            }
            line.clear();
        }
        all.append(&mut found);
    }
    all
}

/// Bytes of the logs, to tell whether they must be read again.
pub fn size(session: &Session) -> u64 {
    logs(&session.path)
        .iter()
        .filter_map(|p| Some(p.metadata().ok()?.len()))
        .sum()
}

fn logs(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_some_and(|e| e == "stderr")
                && p.symlink_metadata().is_ok_and(|m| m.is_file())
        })
        .collect();
    all.sort();
    all
}

fn holds(line: &[u8], what: &[u8]) -> bool {
    line.windows(what.len()).any(|w| w == what)
}

fn add(all: &mut Vec<Runtime>, l: &sessions::Line) {
    // ART puts its own place in the source before the message.
    let Some((_, text)) = l
        .text
        .strip_prefix("heap.cc:")
        .and_then(|t| t.split_once(' '))
    else {
        return;
    };
    let collector = text
        .strip_prefix("Using CollectorType")
        .and_then(|t| t.strip_suffix(" GC."));
    let cycle = cycle(text);
    if collector.is_none() && cycle.is_none() {
        return;
    }
    let at = all.iter().position(|r| r.pid == l.pid).unwrap_or_else(|| {
        all.push(Runtime {
            source: l.source.clone(),
            process: l.tag.clone(),
            pid: l.pid.clone(),
            file: l.file.clone(),
            line: l.number,
            ..Default::default()
        });
        all.len() - 1
    });
    let r = &mut all[at];
    if let Some(name) = collector {
        r.collector = name.into();
    }
    if let Some((freed, used, limit, paused, longest)) = cycle {
        r.reported += 1;
        r.freed += freed;
        r.paused_ms += paused;
        r.longest_ms = r.longest_ms.max(longest);
        r.heap = Some((used, limit));
        r.last = l.time.clone();
        r.line = l.number;
    }
}

/// `… GC freed 8412KB AllocSpace bytes, 10(368KB) LOS objects, 76% free,
/// 7603KB/31MB, paused 1.2ms,45us total 11.654ms`
fn cycle(text: &str) -> Option<(u64, u64, u64, f64, f64)> {
    let freed = bytes(text.split_once(" GC freed ")?.1.split(' ').next()?)?;
    let (before, after) = text.split_once(", paused ")?;
    let (used, limit) = before.rsplit(", ").next()?.split_once('/')?;
    // Sum in input order per cycle. A malformed tail must discard all pauses.
    let mut paused = -0.0;
    let mut longest = 0.0_f64;
    for field in after.split(" total").next()?.split(',') {
        let value = millis(field)?;
        paused += value;
        longest = longest.max(value);
    }
    Some((freed, bytes(used)?, bytes(limit)?, paused, longest))
}
/// ART prints whole units: `GB`, `MB`, `KB` and `B`.
fn bytes(text: &str) -> Option<u64> {
    let digits = text.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let unit = match &text[digits.len()..] {
        "GB" => crate::units::GIB,
        "MB" => crate::units::MIB,
        "KB" => crate::units::KIB,
        "B" => 1,
        _ => return None,
    };
    digits.parse::<u64>().ok()?.checked_mul(unit)
}
fn millis(text: &str) -> Option<f64> {
    let digits = text.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let scale = match &text[digits.len()..] {
        "s" => 1e3,
        "ms" => 1.,
        "us" => 1e-3,
        "ns" => 1e-6,
        _ => return None,
    };
    Some(digits.parse::<f64>().ok()? * scale)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(text: &str) -> Vec<Runtime> {
        let mut all = Vec::new();
        for (n, l) in text.lines().enumerate() {
            add(
                &mut all,
                &sessions::line("activity-probe", l, Path::new("x"), n + 1),
            );
        }
        all
    }
    #[test]
    fn collections_add_up_and_the_heap_is_the_last_one() {
        let all = parse(
            "12-20 11:23:54.813 34 34 I aether-framework-launch: heap.cc:441 Using CollectorTypeSS GC.\n\
             12-20 11:33:29.470 34 34 I aether-framework-launch: heap.cc:2962 Alloc semispace GC freed 8412KB AllocSpace bytes, 10(368KB) LOS objects, 76% free, 7603KB/31MB, paused 11.5ms total 11.654ms\n\
             12-20 11:33:30.470 34 34 I aether-framework-launch: heap.cc:2962 Explicit concurrent copying GC freed 1MB AllocSpace bytes, 0(0B) LOS objects, 50% free, 8MB/16MB, paused 500us,1ms total 9ms\n\
             12-20 11:33:31.000 40 40 I other: heap.cc:438 Heap() entering\n",
        );
        let [r] = all.as_slice() else {
            panic!("{all:?}")
        };
        assert_eq!((r.collector.as_str(), r.reported, r.line), ("SS", 2, 3));
        assert_eq!(r.freed, (8412 << 10) + (1 << 20));
        assert_eq!(r.heap, Some((8 << 20, 16 << 20)));
        assert_eq!((r.paused_ms, r.longest_ms), (13., 11.5));
    }
    #[test]
    fn a_runtime_that_reported_no_collection_has_no_heap_size() {
        let all = parse(
            "12-20 11:23:54.813 34 34 I app: heap.cc:441 Using CollectorTypeCC GC.\n\
             12-20 11:23:55.813 34 34 I app: heap.cc:2962 Alloc GC freed many bytes, paused never\n",
        );
        assert_eq!((all.len(), all[0].reported, all[0].heap), (1, 0, None));
    }
}
