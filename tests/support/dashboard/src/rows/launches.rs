//! Launches measured by `aether run --bench`, kept in `target/dashboard/bench`.
use super::{CLOSED, heading};
use crate::{
    sources::{Row, Visual, ago},
    theme::*,
};
use aether_admin::{
    bench::{self, ENOUGH, Group, Verdict},
    format,
    sessions::{Regime, app_name},
};

fn title(g: &Group) -> String {
    let app = if g.key.app.is_empty() {
        "app não informado".into()
    } else {
        app_name(&g.key.app)
    };
    format!(
        "{app} · {}",
        g.key.regime.map_or("regime não registrado", Regime::title)
    )
}
fn ms(v: f64) -> String {
    format!("{v:.1} ms")
}

pub fn rows(all: &[Group], shut: &dyn Fn(&str) -> bool) -> Vec<Row> {
    if all.is_empty() {
        return vec![];
    }
    let key = format!("{CLOSED}p:LANÇAMENTOS");
    let closed = shut(&key);
    let mut group = heading(
        key,
        0,
        "Lançamentos · CLI até o Metal",
        closed,
        all.len().to_string(),
    );
    group.tags = vec!["LANÇAMENTOS"];
    group.detail = "Amostras do aether run --bench guardadas em target/dashboard/bench.\nCada linha junta o mesmo app, regime, build, pressão e energia.\nO Studio mede e importa. Este painel só lê.".into();
    let mut out = vec![group];
    if !closed {
        out.extend(all.iter().map(|g| row(g, all)));
    }
    out
}
/// The newest group that differs only in what `same` ignores.
fn before<'a>(g: &Group, all: &'a [Group], same: impl Fn(&Group) -> bool) -> Option<&'a Group> {
    all.iter().find(|o| {
        o.key != g.key && o.at <= g.at && o.key.conditions() == g.key.conditions() && same(o)
    })
}
fn versus(label: &str, old: &Group, g: &Group) -> String {
    let start = |g: &Group| g.values(|l| l.startup_ns as f64 / 1e6);
    let (change, verdict) = bench::compare(&start(old), &start(g));
    let (mark, word) = match verdict {
        Verdict::TooFew => ("○", format!("menos de {ENOUGH} amostras, sem conclusão")),
        Verdict::Same => ("○", "faixas sobrepostas, sem mudança provada".into()),
        Verdict::Faster => ("✓", "mais rápido".into()),
        Verdict::Slower => ("⚠", "mais lento".into()),
    };
    format!(
        "{mark} Ante {label}  {} · {word}\n",
        change.map_or("—".into(), |c| format!("{:+.1}%", c * 100.))
    )
}
fn row(g: &Group, all: &[Group]) -> Row {
    let known = |s: &str| if s.is_empty() { "não registrada" } else { s }.to_string();
    let mut detail = format!(
        "Versão  {}\nPressão inicial  {}\nEnergia ao fim  {}\nMedido  {}\n",
        known(&g.key.version),
        known(&g.key.pressure),
        known(&g.key.power),
        ago(g.at),
    );
    let start = g.startup();
    if let Some(s) = start {
        detail += &format!(
            "\nAmostras válidas  {}\nMediana  {}\nMédia  {}\nMínimo  {}\nMáximo  {}\np95  {}\np99  {}\n",
            s.n,
            ms(s.median),
            ms(s.mean),
            ms(s.min),
            ms(s.max),
            ms(s.p95),
            s.p99
                .map_or("não reportado abaixo de 100 amostras".into(), ms),
        );
        if let Some(o) = before(g, all, |o| {
            o.key.regime == g.key.regime && o.key.version != g.key.version
        }) {
            detail += &versus(&o.key.version, o, g);
        }
        for r in Regime::ALL {
            if Some(r) != g.key.regime
                && let Some(o) = before(g, all, |o| {
                    o.key.regime == Some(r) && o.key.version == g.key.version
                })
            {
                detail += &versus(r.title(), o, g);
            }
        }
    }
    if let Some(l) = g.launches.last() {
        detail += &format!(
            "\nMemória física, última amostra\nPico  {} · {} processos\nRepouso  {} · {} processos\nCompartilhada  {}\n",
            format::bytes(l.memory.peak),
            l.memory.peak_processes,
            format::bytes(l.memory.idle),
            l.memory.idle_processes,
            l.memory.shared.map_or("não estimada".into(), format::bytes),
        );
    }
    if !g.invalid.is_empty() {
        detail += "\nAmostras recusadas, fora da estatística\n";
        for (why, n) in &g.invalid {
            detail += &format!("× {n}×  {why}\n");
        }
    }
    let phases: Vec<_> = bench::PHASES
        .iter()
        .enumerate()
        .filter_map(|(n, (name, _))| Some((*name, g.phase(n)?.median)))
        .collect();
    let top = phases.iter().fold(0f64, |a, p| a.max(p.1)).max(1e-6);
    Row {
        samples: g.values(|l| l.startup_ns as f64 / 1e6),
        unit: "ms",
        tags: vec!["LANÇAMENTOS"],
        visual: if phases.is_empty() {
            Visual::None
        } else {
            Visual::Bars(
                phases
                    .into_iter()
                    .map(|(name, v)| {
                        (
                            format!("{name:<28}"),
                            v / top,
                            format!("{:>9}", ms(v)),
                            CYAN,
                        )
                    })
                    .collect(),
            )
        },
        file: bench::STORE.into(),
        ..Row::new(
            format!(
                "  {}{}",
                title(g),
                g.key
                    .build()
                    .map_or(String::new(), |b| format!(" · build {b}"))
            ),
            start.map_or("sem amostra válida".into(), |s| {
                format!("{} · n {}", ms(s.median), s.n)
            }),
            detail,
        )
    }
}
