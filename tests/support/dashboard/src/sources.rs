use crate::{journal::*, rows::CLOSED};
use aether_admin::{
    format,
    series::{self, Series},
    timeline::Stage,
};
use ratatui::style::Color;
use serde_json::Value;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

/// Drawn above the text of a selected row.
#[derive(Default, Clone)]
pub enum Visual {
    #[default]
    None,
    /// Done, total.
    Progress(usize, usize),
    /// Milliseconds of IN, Await, Couple, Execute, OUT and Free.
    Life([Option<f64>; 6]),
    Stages(Vec<Stage>),
    /// Label, share of the largest, value.
    Bars(Vec<(String, f64, String, Color)>),
}

#[derive(Default, Clone)]
pub struct Row {
    pub title: String,
    pub state: String,
    pub detail: String,
    pub key: String,
    pub file: PathBuf,
    pub group: bool,
    pub samples: Vec<f64>,
    /// Unit of the samples.
    pub unit: &'static str,
    pub image: String,
    /// Filters the row answers to besides its state.
    pub tags: Vec<&'static str>,
    pub visual: Visual,
    /// Package the CLI can open.
    pub app: String,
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

/// Publications older than five minutes say nothing about the present.
pub fn presence(v: &Value) -> &'static str {
    if v["event"] == "finish" {
        "encerrado"
    } else if now().saturating_sub(v["at"].as_u64().unwrap_or(0)) > 300 {
        "desatualizado"
    } else {
        "recente"
    }
}
pub fn agent(v: &Value) -> String {
    let mut text = format!(
        "{}  {} · {} · {}",
        ago(v["at"].as_u64().unwrap_or(0)),
        field(v, "agent"),
        presence(v),
        field(v, "event")
    );
    for key in ["stage", "message"] {
        let part = field(v, key);
        if !part.is_empty() {
            text += &format!(" · {part}")
        }
    }
    text
}
pub fn ago(at: u64) -> String {
    match now().saturating_sub(at) {
        0..60 => "agora".into(),
        s @ 60..3600 => format!("há {} min", s / 60),
        s @ 3600..86400 => format!("há {} h", s / 3600),
        s => format!("há {} d", s / 86400),
    }
}
pub fn visual_case(key: &str) -> bool {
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
/// Comparable measurements kept in the repository, grouped by kind.
pub fn measurements(list: &[Series], closed: &dyn Fn(&str) -> bool) -> Vec<Row> {
    let mut rows = vec![];
    for (kind, name, tag) in [
        (series::Kind::Macro, "Macrobenchmarks", "MACRO"),
        (series::Kind::Meso, "Mesobenchmarks", "MESO"),
        (series::Kind::Micro, "Microbenchmarks", "MICRO"),
        (series::Kind::Profiling, "Perfis", "PERFIL"),
        (
            series::Kind::Differential,
            "Comparações diferenciais",
            "DIFERENCIAL",
        ),
    ] {
        let own: Vec<_> = list.iter().filter(|s| s.kind == kind).collect();
        if own.is_empty() {
            continue;
        }
        let key = format!("{CLOSED}p:{tag}");
        let hidden = closed(&key);
        rows.push(Row {
            group: true,
            key,
            tags: vec![tag],
            ..Row::new(
                format!("{} {name}", if hidden { "▸" } else { "▾" }),
                own.len().to_string(),
                format!("{name}\n{} séries registradas", own.len()),
            )
        });
        if !hidden {
            rows.extend(own.into_iter().filter_map(|s| measurement(s, tag)));
        }
    }
    rows
}
fn measurement(s: &Series, tag: &'static str) -> Option<Row> {
    let t = s.stats()?;
    let show = |v| format::value(v, s.unit);
    let mut detail = format!(
        "Mediana  {}\np95  {}\nMelhor  {}\nÚltima  {}\nDispersão (MAD)  {}\nAmostras  {}\n",
        show(t.median),
        show(t.p95),
        show(t.best),
        show(t.last),
        show(t.spread),
        t.n
    );
    if let (Some(v), Some((label, control))) = (s.versus(), &s.control) {
        detail += &format!(
            "{} Ante {label}  {:+.1}% · n={}\n",
            if v <= 0. { "✓" } else { "⚠" },
            v * 100.,
            control.len()
        );
    }
    if let Some(goal) = s.goal {
        detail += &format!(
            "{} Meta  {} · distância {}\n",
            if t.median <= goal { "✓" } else { "○" },
            show(goal),
            show(t.median - goal)
        );
    }
    detail += &format!("\nMenor é melhor\n{}\n{}", s.scope, s.conditions);
    Some(Row {
        file: s.file.clone(),
        samples: s.samples.clone(),
        unit: s.unit,
        tags: vec![tag],
        ..Row::new(format!("  {}", s.id), show(t.median), detail)
    })
}

fn metrics(label: &str, values: Vec<f64>, unit: &'static str) -> Row {
    let t = series::stats(&values).expect("callers keep non-empty series");
    let show = |v| format::value(v, unit);
    let base = values[0];
    let previous = values[values.len().saturating_sub(2)];
    Row {
        samples: values,
        unit,
        ..Row::new(
            label,
            show(t.last),
            format!(
                "Atual  {}\nBase da série  {}\nAnterior  {}\nMelhor  {}\np50  {}\np95  {}\nΔ ante a base  {:+.2} {unit}\nAmostras  {}\nMenor é melhor · casos aprovados do histórico local",
                show(t.last),
                show(base),
                show(previous),
                show(t.best),
                show(t.median),
                show(t.p95),
                t.last - base,
                t.n
            ),
        )
    }
}
/// What the executor measured on each visual case of the local history.
pub fn performance(h: &History) -> Vec<Row> {
    let mut rows = vec![];
    let mut keys: Vec<_> = h.keys().filter(|k| visual_case(k)).collect();
    keys.sort();
    for k in keys {
        for (key, label, unit) in [
            ("first_observed_s", "primeiro quadro observado", "s"),
            ("sampled_cpu_ms", "CPU amostrada", "ms"),
            ("largest_worker_mib", "maior processo", "MB"),
            ("drops", "descartes", ""),
        ] {
            let values: Vec<_> = h[k]
                .iter()
                .rev()
                .filter(|(_, v)| v["status"] == "APPROVED" && v["summary"]["content"] == "verified")
                .filter_map(|(_, v)| {
                    let s = &v["summary"];
                    s[key].as_f64().or_else(|| s["metrics"][key].as_f64())
                })
                .collect();
            if !values.is_empty() {
                rows.push(metrics(&format!("{k} · {label}"), values, unit))
            }
        }
    }
    rows
}
