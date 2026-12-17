//! Recorded measurements, each kept with the scope it was taken under.
use crate::journal::{clean, read};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Macro,
    Meso,
    Micro,
    Profiling,
    Differential,
}
impl Kind {
    pub const ALL: [Self; 5] = [
        Self::Macro,
        Self::Meso,
        Self::Micro,
        Self::Profiling,
        Self::Differential,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Macro => "Macrobenchmarks",
            Self::Meso => "Mesobenchmarks",
            Self::Micro => "Microbenchmarks",
            Self::Profiling => "Profiling",
            Self::Differential => "Differential comparisons",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stats {
    pub n: usize,
    pub median: f64,
    pub p95: f64,
    pub best: f64,
    pub last: f64,
    /// Median absolute deviation.
    pub spread: f64,
}

fn middle(sorted: &[f64]) -> f64 {
    let n = sorted.len();
    (sorted[(n - 1) / 2] + sorted[n / 2]) / 2.
}
pub fn stats(samples: &[f64]) -> Option<Stats> {
    let mut v: Vec<f64> = samples.iter().copied().filter(|x| x.is_finite()).collect();
    let last = *v.last()?;
    v.sort_by(f64::total_cmp);
    let median = middle(&v);
    let mut off: Vec<f64> = v.iter().map(|x| (x - median).abs()).collect();
    off.sort_by(f64::total_cmp);
    Some(Stats {
        n: v.len(),
        median,
        // Nearest rank, as the laboratory reports it.
        p95: v[(95 * v.len()).div_ceil(100) - 1],
        best: v[0],
        last,
        spread: middle(&off),
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    /// `startup/time-to-application`
    pub id: String,
    pub kind: Kind,
    pub unit: &'static str,
    pub samples: Vec<f64>,
    /// Same operation and unit measured under the control condition.
    pub control: Option<(String, Vec<f64>)>,
    pub scope: String,
    pub conditions: String,
    /// Aspirational goal in the series unit. Never a result.
    pub goal: Option<f64>,
    pub file: PathBuf,
}
impl Series {
    pub fn stats(&self) -> Option<Stats> {
        stats(&self.samples)
    }
    /// Relative change of the median against the control. Lower is better.
    pub fn versus(&self) -> Option<f64> {
        let base = stats(&self.control.as_ref()?.1)?.median;
        (base > 0.).then(|| self.stats().map(|s| (s.median - base) / base))?
    }
    pub fn group(&self) -> &str {
        self.id.split('/').next().unwrap_or("")
    }
}

const LAB: &str = "tasks/evidencias/130-lab";
const HOST: &str = "macOS 27 · Apple M3 · 8 GB";

fn rows(path: &str) -> Vec<Value> {
    read(Path::new(path))
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}
fn pick(rows: &[&Value], key: &str) -> Vec<f64> {
    rows.iter().filter_map(|v| v[key].as_f64()).collect()
}
/// Same admission rule as the laboratory report.
fn guarded(v: &&Value) -> bool {
    v["ok"] == 1 && v["events"] == 7 && v["rebuilt"] == 0 && v["clock_gap"] == 0
}

const STARTUP: [(&str, &str, &str); 7] = [
    (
        "startup/time-to-application",
        "request_application_ms",
        "ms",
    ),
    ("startup/process-spawn", "request_spawn_ms", "ms"),
    ("startup/session-withdrawal", "withdrawal_ms", "ms"),
    ("cpu/session-total", "cpu_ms", "ms"),
    ("memory/session-footprint", "footprint_bytes", "bytes"),
    ("cpu/threads", "threads", ""),
    ("power/interrupt-wakeups", "interrupt_wakeups", ""),
];

fn activity_probe() -> Vec<Series> {
    let file = format!("{LAB}/m05-guarded.jsonl");
    let all = rows(&file);
    let keep: Vec<_> = all.iter().filter(guarded).collect();
    STARTUP
        .iter()
        .map(|(id, key, unit)| Series {
            id: (*id).into(),
            kind: Kind::Macro,
            unit,
            samples: pick(&keep, key),
            control: None,
            scope: "Signed Activity Probe, provisioned volume, no HOME, supervised launches. Not a real application.".into(),
            conditions: format!("{HOST} · session reopened · rebuilt runs and clock gaps excluded"),
            goal: (*id == "startup/time-to-application").then_some(500.),
            file: file.clone().into(),
        })
        .collect()
}

fn local_codecs() -> Vec<Series> {
    let file = format!("{LAB}/direct-ab.jsonl");
    let all = rows(&file);
    let keep: Vec<_> = all.iter().filter(guarded).collect();
    let arm = |mode: &str| -> Vec<&Value> {
        keep.iter().copied().filter(|v| v["mode"] == mode).collect()
    };
    let (new, old) = (
        arm("aether-reopen-direct-local"),
        arm("aether-reopen-direct"),
    );
    STARTUP
        .iter()
        .take(4)
        .map(|(id, key, unit)| Series {
            id: format!("local-codec/{}", id.replace('/', "-")),
            kind: Kind::Differential,
            unit,
            samples: pick(&new, key),
            control: Some(("without local codec discovery".into(), pick(&old, key))),
            scope: "Activity Probe with and without local codec discovery, interleaved pairs."
                .into(),
            conditions: HOST.into(),
            goal: None,
            file: file.clone().into(),
        })
        .collect()
}

fn operations() -> Vec<Series> {
    let file = "tasks/evidencias/043/host-gates.jsonl";
    let all = rows(file);
    let arm = |mode: &str, key: &str| -> Vec<f64> {
        let rows: Vec<_> = all
            .iter()
            .filter(|v| v["mode"] == mode && v["ok"] == true)
            .collect();
        pick(&rows, key)
    };
    let mut list = Vec::new();
    for (name, new, old, label) in [
        (
            "inode-lookup",
            "inode-native",
            "inode-cli",
            "three subprocess lookups",
        ),
        (
            "readiness-wait",
            "ready-kqueue",
            "ready-poll",
            "25 ms polling",
        ),
    ] {
        for (suffix, key) in [("wall", "wall_ms"), ("cpu", "cpu_ms")] {
            list.push(Series {
                id: format!("host/{name}-{suffix}"),
                kind: Kind::Micro,
                unit: "ms",
                samples: arm(new, key),
                control: Some((label.into(), arm(old, key))),
                scope:
                    "Isolated host operation, interleaved pairs. It does not predict a full launch."
                        .into(),
                conditions: format!("{HOST} · host load recorded per sample"),
                goal: None,
                file: file.into(),
            });
        }
    }
    list
}

/// One sample per executor batch of the installed Counter, in batch order.
fn installed_counter() -> Vec<Series> {
    let names = [
        "before-cache",
        "directory-cache",
        "apfs",
        "renderer",
        "storage-dispatch",
        "preflight",
        "focus",
    ];
    let all: Vec<Value> = names
        .iter()
        .flat_map(|n| rows(&format!("tasks/evidencias/043/public-{n}.jsonl")))
        .collect();
    let of = |f: &dyn Fn(&Value) -> Option<f64>| all.iter().filter_map(f).collect::<Vec<_>>();
    let data = [
        (
            "counter/prepare-to-first-receipt",
            "ms",
            of(&|v| v["ms"]["metal.presented"].as_f64()),
        ),
        (
            "counter/activity-spawn",
            "ms",
            of(&|v| v["ms"]["activity.spawn"].as_f64()),
        ),
        (
            "counter/window-prepare",
            "ms",
            of(&|v| v["window_prepare_ms"].as_f64()),
        ),
        (
            "counter/window-first-frame",
            "ms",
            of(&|v| v["first_frame_ms"].as_f64()),
        ),
        ("counter/package-scan", "ms", of(&|v| v["scan_ms"].as_f64())),
        (
            "counter/sampled-cpu",
            "ms",
            of(&|v| v["resources"]["sampled_cpu_ms"].as_f64()),
        ),
    ];
    data.into_iter()
        .map(|(id, unit, samples)| Series {
            id: id.into(),
            kind: Kind::Meso,
            unit,
            samples,
            control: None,
            scope: "Installed Counter, one supervised session per batch. Each batch used a different revision and diagnostics were on.".into(),
            conditions: format!("{HOST} · variable host load"),
            goal: None,
            file: "tasks/evidencias/043/public-focus.jsonl".into(),
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub stage: String,
    pub inclusive: f64,
    pub exclusive: f64,
    pub depth: u32,
}

/// Main-thread spans of the last profiled SystemServer, in recorded order.
pub fn spans() -> (Vec<Span>, PathBuf) {
    let file = PathBuf::from(format!("{LAB}/direct-final-spans.tsv"));
    (parse_spans(&read(&file)), file)
}
fn parse_spans(text: &str) -> Vec<Span> {
    let mut by_run: BTreeMap<String, Vec<Span>> = BTreeMap::new();
    for l in text.lines().skip(1) {
        let c: Vec<_> = l.split('\t').collect();
        let [run, pid, tid, depth, stage, inclusive, exclusive] = c[..] else {
            continue;
        };
        if pid != tid {
            continue;
        }
        let (Ok(depth), Ok(inclusive), Ok(exclusive)) =
            (depth.parse(), inclusive.parse(), exclusive.parse())
        else {
            continue;
        };
        by_run.entry(run.into()).or_default().push(Span {
            stage: clean(stage),
            inclusive,
            exclusive,
            depth,
        });
    }
    let mut spans = by_run.pop_last().map(|(_, v)| v).unwrap_or_default();
    spans.sort_by(|a, b| b.exclusive.total_cmp(&a.exclusive));
    spans
}

fn profiling() -> Vec<Series> {
    let (spans, file) = spans();
    spans
        .into_iter()
        .filter(|s| s.exclusive >= 50.)
        .take(12)
        .map(|s| Series {
            id: format!("system-server/{}", s.stage),
            kind: Kind::Profiling,
            unit: "ms",
            samples: vec![s.exclusive],
            control: None,
            scope: format!(
                "Exclusive main-thread time of one profiled launch. Inclusive {}.",
                crate::format::millis(s.inclusive)
            ),
            conditions: HOST.into(),
            goal: None,
            file: file.clone(),
        })
        .collect()
}

pub fn load() -> Vec<Series> {
    let mut all = activity_probe();
    all.extend(installed_counter());
    all.extend(operations());
    all.extend(profiling());
    all.extend(local_codecs());
    all.retain(|s| !s.samples.is_empty());
    all
}

pub fn csv(list: &[&Series]) -> String {
    let quote = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out =
        String::from("id,kind,unit,n,median,p95,best,last,mad,versus_control,scope,source\n");
    for s in list {
        let Some(t) = s.stats() else { continue };
        out += &format!(
            "{},{},{},{},{},{},{},{},{},{},{},{}\n",
            quote(&s.id),
            quote(s.kind.name()),
            quote(s.unit),
            t.n,
            t.median,
            t.p95,
            t.best,
            t.last,
            t.spread,
            s.versus().map(|v| v.to_string()).unwrap_or_default(),
            quote(&s.scope),
            quote(&s.file.display().to_string())
        );
    }
    out
}
pub fn export(list: &[&Series]) -> Value {
    list.iter()
        .filter_map(|s| {
            let t = s.stats()?;
            Some(serde_json::json!({
                "id": s.id, "kind": s.kind.name(), "unit": s.unit, "samples": s.samples,
                "control": s.control.as_ref().map(|(l, v)| serde_json::json!({"label": l, "samples": v})),
                "median": t.median, "p95": t.p95, "mad": t.spread, "goal": s.goal,
                "scope": s.scope, "conditions": s.conditions, "source": s.file,
            }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn statistics_match_the_laboratory_rules() {
        let v: Vec<f64> = (1..=20).map(f64::from).collect();
        let s = stats(&v).unwrap();
        assert_eq!(
            (s.n, s.median, s.p95, s.best, s.last, s.spread),
            (20, 10.5, 19., 1., 20., 5.)
        );
        assert!(stats(&[]).is_none());
        assert_eq!(stats(&[3.]).unwrap().p95, 3.);
    }
    #[test]
    fn comparison_needs_a_control() {
        let mut s = Series {
            id: "a/b".into(),
            kind: Kind::Micro,
            unit: "ms",
            samples: vec![1., 1.],
            control: None,
            scope: "x \"y\"".into(),
            conditions: String::new(),
            goal: None,
            file: "f".into(),
        };
        assert_eq!(s.versus(), None);
        s.control = Some(("old".into(), vec![2.]));
        assert_eq!(s.versus(), Some(-0.5));
        assert!(csv(&[&s]).contains("\"x \"\"y\"\"\""));
        assert_eq!(export(&[&s])[0]["median"], 1.);
    }
    #[test]
    fn spans_use_only_the_main_thread_of_the_last_run() {
        let t = "h\na\t1\t1\t0\tOld\t9\t9\nb\t1\t2\t0\tPool\t9\t9\nb\t1\t1\t1\tMain\t7\t3\n";
        assert_eq!(
            parse_spans(t),
            [Span {
                stage: "Main".into(),
                inclusive: 7.,
                exclusive: 3.,
                depth: 1
            }]
        );
    }
}
