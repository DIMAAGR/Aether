//! Recorded failures grouped by cause. A cause is what the log states, and a
//! repetition in several sessions is not a proof of the same origin.
use super::{CLOSED, heading};
use crate::sources::{Row, ago};
use aether_admin::{
    faults::{Group, Kind},
    sessions::{COLLECTED, Regime},
};

pub fn kind(k: Kind) -> (&'static str, &'static str) {
    match k {
        Kind::Fatal => ("Fatais", "ERROR"),
        Kind::Supervision => ("Supervisão", "ERROR"),
        Kind::Graphics => ("Recusas gráficas", "WARN"),
        Kind::Policy => ("Negações de política", "WARN"),
    }
}
pub fn rows(all: &[Group], shut: &dyn Fn(&str) -> bool) -> Vec<Row> {
    let mut out = vec![];
    for k in Kind::ALL {
        let own: Vec<_> = all.iter().filter(|g| g.kind == k).collect();
        if own.is_empty() {
            continue;
        }
        let (name, level) = kind(k);
        let key = format!("{CLOSED}f:{name}");
        let closed = shut(&key);
        let mut group = heading(key, 0, name, closed, own.len().to_string());
        group.tags = vec![level];
        out.push(group);
        if !closed {
            out.extend(own.into_iter().map(|g| row(g, level)));
        }
    }
    out
}
fn row(g: &Group, level: &'static str) -> Row {
    let f = &g.last().fault;
    let mut detail = format!(
        "{}\n\nSessões  {}\nOcorrências  {}\nApps  {}\nPrimeira  {}\nÚltima  {}\nProcesso  {}\n",
        f.text,
        g.hits.len(),
        g.times(),
        g.apps().join(", "),
        ago(g.first().at),
        ago(g.last().at),
        f.worker,
    );
    if !f.thread.is_empty() {
        detail += &format!("Thread  {}\n", f.thread);
    }
    if !f.causes.is_empty() {
        detail += "\nCausada por\n";
        for c in &f.causes {
            detail += &format!("× {c}\n");
        }
    }
    if !f.frames.is_empty() {
        detail += &format!("\nPilha\n{}\n", f.frames.join("\n"));
    }
    detail += "\nOnde apareceu\n";
    for h in g.hits.iter().take(12) {
        detail += &format!(
            "{} {}  {} · {} · linha {}\n",
            h.app,
            h.session.chars().take(8).collect::<String>(),
            h.regime.map_or("regime não registrado", Regime::title),
            ago(h.at),
            h.fault.line
        );
    }
    let n = g.hits.len();
    Row {
        key: format!("{CLOSED}f:{:?}:{}", g.kind, g.signature),
        file: f.file.clone(),
        tags: vec![level],
        ..Row::new(
            format!(
                "  {}",
                if g.signature == COLLECTED {
                    "Recolhida pelo Core sem causa registrada"
                } else {
                    &g.signature
                }
            ),
            format!("{n} {}", if n == 1 { "sessão" } else { "sessões" }),
            detail,
        )
    }
}
