//! Results across executor batches. The executor remains the only scheduler.
use crate::journal::{ROOT, Run, clean, field, id, json, read};
use serde_json::Value;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::SystemTime,
};

const BATCHES: usize = 32;
const PER_CASE: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub batch: String,
    pub status: String,
    pub seconds: f64,
    pub contract: String,
    pub reason: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Batch {
    pub name: String,
    pub started: u64,
    pub counts: HashMap<String, usize>,
    pub total: usize,
}
impl Batch {
    pub fn get(&self, status: &str) -> usize {
        self.counts.get(status).copied().unwrap_or(0)
    }
    pub fn short(&self) -> &str {
        short(&self.name)
    }
}
pub fn short(name: &str) -> &str {
    name.rsplit('-').next().unwrap_or(name)
}
/// `M06`, `M05` or the executor that produced the batch.
pub fn suite(name: &str) -> String {
    name.strip_prefix("suites/")
        .and_then(|n| n.split('/').next())
        .unwrap_or("m05")
        .to_uppercase()
}

#[derive(Clone, Debug, Default)]
pub struct History {
    pub batches: Vec<Batch>,
    /// Newest entry first.
    pub cases: HashMap<String, Vec<Entry>>,
}

fn entry(batch: &str, v: &Value) -> Entry {
    Entry {
        batch: batch.into(),
        status: field(v, "status"),
        seconds: v["seconds"].as_f64().unwrap_or(0.),
        contract: field(v, "contract"),
        reason: field(v, "reason"),
    }
}

impl History {
    pub fn load(names: &[String]) -> Self {
        let mut h = Self::default();
        for name in names.iter().take(BATCHES) {
            let base = Path::new(ROOT).join(name);
            let mut batch = Batch {
                name: name.clone(),
                started: started(&base),
                ..Batch::default()
            };
            for line in read(&base.join("results.jsonl")).lines().take(2048) {
                let Ok(v) = serde_json::from_str::<Value>(line) else {
                    continue;
                };
                let key = field(&v, "name");
                if !id(&key) {
                    continue;
                }
                let e = entry(name, &v);
                batch.total += 1;
                *batch.counts.entry(e.status.clone()).or_default() += 1;
                let list = h.cases.entry(key).or_default();
                if list.len() < PER_CASE {
                    list.push(e);
                }
            }
            h.batches.push(batch);
        }
        h
    }
    /// Newest recorded status of every case.
    pub fn latest(&self) -> HashMap<String, String> {
        self.cases
            .iter()
            .filter_map(|(k, v)| Some((k.clone(), v.first()?.status.clone())))
            .collect()
    }
    /// Entries proving the same contract. Renamed contracts are not compared.
    pub fn comparable(&self, case: &str, contract: &str) -> Vec<&Entry> {
        self.cases
            .get(case)
            .into_iter()
            .flatten()
            .filter(|e| e.contract == contract)
            .collect()
    }
    /// `(failures, runs)` when the same contract both passed and failed.
    pub fn flaky(&self, case: &str, contract: &str) -> Option<(usize, usize)> {
        let list = self.comparable(case, contract);
        let of = |s| list.iter().filter(|e| e.status == s).count();
        let (bad, good) = (of("FAILED"), of("APPROVED"));
        (bad > 0 && good > 0).then_some((bad, bad + good))
    }
    /// Fastest approved run before the given batch is not a baseline. The
    /// baseline is the oldest approved run still in the local history.
    pub fn baseline(&self, case: &str, contract: &str) -> Option<f64> {
        self.comparable(case, contract)
            .iter()
            .rfind(|e| e.status == "APPROVED")
            .map(|e| e.seconds)
    }
}

fn started(base: &Path) -> u64 {
    base.join("events.jsonl")
        .metadata()
        .and_then(|m| m.created())
        .unwrap_or(SystemTime::UNIX_EPOCH)
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
pub fn batch_started(name: &str) -> u64 {
    started(&Path::new(ROOT).join(name))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub case: String,
    pub before: Entry,
    pub after: Entry,
}
/// Cases present in both batches whose result or duration moved.
pub fn compare(h: &History, before: &str, after: &str) -> Vec<Change> {
    let mut list: Vec<_> = h
        .cases
        .iter()
        .filter_map(|(case, entries)| {
            let find = |b: &str| entries.iter().find(|e| e.batch == b).cloned();
            Some(Change {
                case: case.clone(),
                before: find(before)?,
                after: find(after)?,
            })
        })
        .collect();
    list.sort_by(|a, b| {
        let moved = |c: &Change| c.before.status != c.after.status;
        let delta = |c: &Change| (c.after.seconds - c.before.seconds).abs();
        moved(b)
            .cmp(&moved(a))
            .then(delta(b).total_cmp(&delta(a)))
            .then(a.case.cmp(&b.case))
    });
    list
}

pub fn count(run: &Run, status: &str) -> usize {
    run.cases.iter().filter(|v| v["status"] == status).count()
}

/// Files a case left behind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Evidence {
    pub expected: String,
    pub observed: String,
    pub files: Vec<PathBuf>,
    pub images: Vec<PathBuf>,
}
pub fn evidence(run: &str, case: &str) -> Evidence {
    let base = Path::new(ROOT).join(run);
    if !id(case) {
        return Evidence::default();
    }
    let dir = base.join(case);
    let head = |name: &str| {
        read(&dir.join(name))
            .lines()
            .map(clean)
            .filter(|l| !l.trim().is_empty())
            .take(6)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut e = Evidence {
        expected: head("expected.txt"),
        ..Default::default()
    };
    e.observed = head("stdout.log");
    if e.observed.is_empty() {
        e.observed = head("exit.txt");
    }
    let log = base.join(format!("{case}.log"));
    if log.is_file() {
        e.files.push(log);
    }
    let mut add = |dir: &Path| {
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|f| f.path())
            .filter(|p| {
                p.symlink_metadata()
                    .is_ok_and(|m| m.is_file() && m.len() > 0)
            })
            .collect();
        files.sort();
        for f in files {
            match f.extension().and_then(|x| x.to_str()) {
                Some("png") => e.images.push(f),
                Some("log" | "jsonl" | "json" | "txt") => e.files.push(f),
                _ => (),
            }
        }
    };
    add(&dir);
    if let Some(session) = json(&dir.join("summary.json"))["session"].as_str()
        && id(session)
    {
        add(&dir.join(session));
        add(&Path::new(ROOT).join(session));
    }
    e.files.truncate(24);
    e.images.truncate(8);
    e
}

/// A case the M06 executor can run, as printed by `aether test m06 --list`.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    pub name: String,
    pub component: String,
    pub contract: String,
    pub needs: Vec<String>,
}
pub fn parse_plan(text: &str) -> Vec<Planned> {
    text.lines()
        .filter_map(|l| {
            let mut p = l.split('\t').map(clean);
            let name = p.next().filter(|n| id(n))?;
            Some(Planned {
                name,
                component: p.next()?,
                contract: p.next()?,
                needs: p.collect(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e(batch: &str, status: &str, seconds: f64, contract: &str) -> Entry {
        Entry {
            batch: batch.into(),
            status: status.into(),
            seconds,
            contract: contract.into(),
            reason: String::new(),
        }
    }
    #[test]
    fn instability_needs_both_results_for_the_same_contract() {
        let mut h = History::default();
        h.cases.insert(
            "a".into(),
            vec![
                e("3", "FAILED", 2., "x"),
                e("2", "APPROVED", 1., "x"),
                e("1", "APPROVED", 1.5, "old"),
            ],
        );
        assert_eq!(h.flaky("a", "x"), Some((1, 2)));
        assert_eq!(h.flaky("a", "old"), None);
        assert_eq!(h.baseline("a", "x"), Some(1.));
        assert_eq!(h.baseline("missing", "x"), None);
        let c = compare(&h, "2", "3");
        assert_eq!((c.len(), c[0].after.status.as_str()), (1, "FAILED"));
    }
    #[test]
    fn plan_keeps_dependencies() {
        let p = parse_plan("v6-metal\tM06 › Buffers\tGPU\tv6-metal-build\n../bad\tx\ty\n");
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].needs, ["v6-metal-build"]);
        assert_eq!(suite("suites/m06/2026-aa"), "M06");
        assert_eq!(suite("m05-suite-aa"), "M05");
    }
}
