use crate::journal::*;
use serde_json::Value;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Default, Clone)]
pub struct Row {
    pub title: String,
    pub state: String,
    pub detail: String,
    pub key: String,
    pub file: PathBuf,
    pub group: bool,
    pub samples: Vec<f64>,
    pub image: String,
}
impl Row {
    pub fn new(
        title: impl Into<String>,
        state: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            title: title.into(),
            state: state.into(),
            detail: detail.into(),
            ..Self::default()
        }
    }
}
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn output(cmd: &str, argv: &[&str]) -> String {
    Command::new(cmd)
        .args(argv)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| clean(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_else(|| "—".into())
}
fn release_label(cli: Option<&str>) -> String {
    let own = env!("CARGO_PKG_VERSION");
    match cli.filter(|v| crate::release::valid(v) && *v != own) {
        Some(v) => format!(
            "v{} · dashboard v{}",
            crate::release::label(v),
            crate::release::label(own)
        ),
        None => format!("v{}", crate::release::label(own)),
    }
}

#[test]
fn dashboard_tracks_runtime() {
    let own = env!("CARGO_PKG_VERSION");
    let root = include_str!("../../../../Cargo.toml");
    assert!(
        root.lines()
            .any(|line| line == format!(r#"version = "{own}""#))
    );
    assert_eq!(release_label(Some(own)), release_label(None));
    assert_eq!(release_label(Some("bad\nvalue")), release_label(None));
    assert_eq!(
        release_label(Some("0.0.1+12")),
        format!(
            "v0.0.1 (build 12) · dashboard v{}",
            crate::release::label(own)
        )
    );
}

pub fn metadata() -> String {
    let git = output("git", &["status", "--porcelain"]);
    format!(
        "{}  {}@{}{}  {} {}",
        release_label(std::env::var("AETHER_CLI_VERSION").ok().as_deref()),
        output("git", &["branch", "--show-current"]),
        output("git", &["rev-parse", "--short", "HEAD"]),
        if git.is_empty() { "" } else { " *" },
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}
pub fn checklist(text: &str) -> String {
    let mut lines = Vec::new();
    let mut done = 0;
    for line in text.lines() {
        let line = line.trim_start();
        let (mark, item) = if let Some(item) = line
            .strip_prefix("- [x] ")
            .or_else(|| line.strip_prefix("- [X] "))
        {
            done += 1;
            ("✓", item)
        } else if let Some(item) = line.strip_prefix("- [ ] ") {
            ("○", item)
        } else {
            continue;
        };
        lines.push(format!("{mark} {}", clean(item)));
    }
    if lines.is_empty() {
        return String::new();
    }
    format!(
        "Critérios  {done}/{}\n{}\n\n",
        lines.len(),
        lines.join("\n")
    )
}

pub fn tasks() -> Vec<Row> {
    let mut marks = HashMap::new();
    let mut mark = "";
    let roadmap = fs::read_to_string("MARCOS.md").unwrap_or_default();
    for l in roadmap.lines() {
        if let Some(h) = l.strip_prefix("## ") {
            mark = h.split(" ·").next().unwrap_or("")
        }
        if let Some(t) = l.strip_prefix("| [AET-") {
            marks
                .entry(t.split(']').next().unwrap_or(""))
                .or_insert(mark);
        }
    }
    let mut items = vec![];
    for l in read(Path::new("tasks/README.md"))
        .lines()
        .filter(|s| s.starts_with("| AET-"))
    {
        let cols: Vec<_> = l.split('|').map(str::trim).collect();
        if cols.len() < 6 {
            continue;
        }
        let Some((title, path)) = cols[2].split_once("](") else {
            continue;
        };
        let file = Path::new("tasks").join(path.split([')', '#']).next().unwrap_or(""));
        let m = marks.get(&cols[1][4..]).unwrap_or(&"—");
        items.push(Row {
            key: cols[1].into(),
            file,
            ..Row::new(
                format!("{}  {}", cols[1], title.trim_start_matches('[')),
                cols[3],
                format!("{m}  {}\nDependências / bloqueios\n{}", cols[3], cols[4]),
            )
        });
    }
    items
}
pub fn agent(v: &Value) -> String {
    let at = v["at"].as_u64().unwrap_or(0);
    let state = if v["event"] == "finish" {
        "encerrado"
    } else if now().saturating_sub(at) > 300 {
        "desatualizado"
    } else {
        "recente"
    };
    format!(
        "{} {} · {} · {} · {} · {} UTC(s) {}",
        field(v, "task"),
        field(v, "agent"),
        state,
        field(v, "event"),
        field(v, "stage"),
        at,
        field(v, "message")
    )
}
pub fn apps() -> Vec<Row> {
    let data = json(Path::new("tasks/evidencias/118/inventory.json"));
    let mut items = vec![];
    for v in data["packages"].as_array().into_iter().flatten() {
        let name = field(v, "name");
        let pkg = field(v, "package");
        let source = if field(v, "source").starts_with('/') {
            "AOSP"
        } else if pkg.is_empty() {
            "—"
        } else {
            "F-Droid"
        };
        let state = if v["inspected"] == true {
            "BLOCKED"
        } else {
            "ausente"
        };
        let mut detail = format!(
            "{pkg}\n{source}  v{}  ABI {}\nAdmissão {}  {}\n{}\nInstalação / início / quadro / interação / persistência / retirada —\nLote {}\n",
            field(v, "version"),
            v["abi"],
            field(v, "admission"),
            field(v, "doctor"),
            field(v, "reason"),
            field(&data, "batch")
        );
        for dep in v["deps"].as_array().into_iter().flatten() {
            detail.push_str(&clean(dep.as_str().unwrap_or("")));
            detail.push('\n')
        }
        items.push(Row {
            file: "tasks/evidencias/118/matrix.md".into(),
            ..Row::new(format!("{name}  {pkg}"), state, detail)
        })
    }
    items
}

pub fn runs(names: &[String]) -> Vec<Row> {
    names
        .iter()
        .map(|name| Row {
            key: name.clone(),
            ..Row::new(name, "↵", "Enter  anexar à campanha")
        })
        .collect()
}
fn visual_case(key: &str) -> bool {
    key.starts_with("m06-") || matches!(key, "v6-hello" | "v6-counter" | "v6-input" | "v6-layout")
}

pub fn history(names: &[String]) -> HashMap<String, Vec<(String, Value)>> {
    let mut all: HashMap<String, Vec<_>> = HashMap::new();
    for n in names.iter().take(32) {
        let base = Path::new(ROOT).join(n);
        for line in read(&base.join("results.jsonl")).lines().take(512) {
            if let Ok(mut v) = serde_json::from_str::<Value>(line) {
                let k = field(&v, "name");
                if !id(&k) {
                    continue;
                }
                if visual_case(&k) {
                    v["summary"] = json(&base.join(&k).join("summary.json"));
                }
                let entries = all.entry(k).or_default();
                if entries.len() < 16 {
                    entries.push((n.clone(), v))
                }
            }
        }
    }
    all
}
pub type History = HashMap<String, Vec<(String, Value)>>;
pub fn probes(h: &History) -> Vec<Row> {
    let mut items = vec![];
    for (volume, runs) in h {
        let Some(name) = volume.split('-').nth(1) else {
            continue;
        };
        if !visual_case(volume) || !matches!(name, "hello" | "counter" | "layout" | "input") {
            continue;
        }
        let (batch, v) = &runs[0];
        let s = &v["summary"];
        let ok = v["status"] == "APPROVED" && s["content"] == "verified";
        let mut detail = format!(
            "dev.aether.probes.{name}\nFixture própria 1.0 · DEX\n{volume}\nAdmissão / instalação / início / quadro / retirada  {}\nInteração  {}  Persistência —\n",
            if ok { "✓" } else { "—" },
            if ok && name != "hello" { "✓" } else { "—" }
        );
        for (b, v) in runs {
            detail += &format!("{}  {}  {}s\n", b, field(v, "status"), v["seconds"])
        }
        items.push(Row {
            key: volume.clone(),
            image: field(s, "session"),
            file: Path::new(ROOT).join(batch).join(format!("{volume}.log")),
            ..Row::new(name, if ok { "parcial" } else { "sem prova" }, detail)
        })
    }
    items.sort_by(|a, b| a.key.cmp(&b.key));
    items
}

fn historical(label: &str, origin: &str, observations: Vec<(String, f64)>) -> Row {
    let n = observations.len();
    let mut detail = format!(
        "{origin}\n{n} observações históricas · pressão/build/população sem estrato comum\n"
    );
    for (batch, value) in observations {
        detail.push_str(&format!("{batch} · {value:.2}\n"));
    }
    Row::new(label, format!("n={n}"), detail)
}
pub fn performance(h: &History) -> Vec<Row> {
    let mut rows = vec![];
    let lab = read(Path::new("tasks/evidencias/130-lab/m05-guarded.jsonl"));
    let data: Vec<Value> = lab
        .lines()
        .filter_map(|s| serde_json::from_str::<Value>(s).ok())
        .filter(|v| {
            v["ok"] == 1
                && v["events"] == 7
                && v["rebuilt"] == 0
                && v["clock_gap"] == 0
                && v["mode"] == "aether-reopen-direct-local"
        })
        .collect();
    for key in [
        "request_application_ms",
        "withdrawal_ms",
        "cpu_ms",
        "footprint_bytes",
        "threads",
        "idle_wakeups",
    ] {
        let observations: Vec<_> = data
            .iter()
            .enumerate()
            .filter_map(|(index, v)| {
                v[key]
                    .as_f64()
                    .filter(|n| n.is_finite() && *n >= 0.)
                    .map(|n| (format!("registro {}", index + 1), n))
            })
            .collect();
        if !observations.is_empty() {
            rows.push(historical(
                &format!("M05 guarded · {key}"),
                "m05-guarded.jsonl · modo direct-local",
                observations,
            ));
        }
    }
    let mut keys: Vec<_> = h.keys().filter(|k| visual_case(k)).collect();
    keys.sort();
    for k in keys {
        let verified: Vec<_> = h[k]
            .iter()
            .rev()
            .filter_map(|(batch, _)| {
                aether_dashboard::evidence::observation(&Path::new(ROOT).join(batch), k).ok()
            })
            .collect();
        for key in [
            "primeira observação",
            "CPU observada",
            "footprint individual máximo",
            "descartes de drawable",
        ] {
            let observations: Vec<_> = verified
                .iter()
                .filter_map(|run| {
                    let m = run.metrics.iter().find(|m| m.name == key)?;
                    let value = m.value.as_ref()?.as_f64()?;
                    Some((
                        format!(
                            "{} · {} · regime {} · {}",
                            run.batch,
                            run.generation,
                            run.regime.as_deref().unwrap_or("—"),
                            m.unit
                        ),
                        value,
                    ))
                })
                .collect();
            if !observations.is_empty() {
                rows.push(historical(
                    &format!("{k} · {key}"),
                    "Evidência visual vinculada à geração",
                    observations,
                ));
            }
        }
    }
    for label in [
        "Warm startup · meta 100 ms",
        "FPS / frame time",
        "Input latency",
        "GPU / pressão de memória",
        "IPC / Binder / ART / syscalls / I/O",
    ] {
        rows.push(Row::new(label, "—", "Sem série comparável"))
    }
    rows
}
