//! One production CLI process per sample. No unreported warmup.
use aether::activity::{LaunchLogs, Regime, startup};
use std::{
    io::{self, Write},
    process::{Command, Stdio},
};

fn ms(ns: i64) -> f64 {
    ns as f64 / 1e6
}

pub(super) fn single(
    start: i64,
    target: &str,
    logs: LaunchLogs,
    regime: Regime,
) -> io::Result<bool> {
    let sample = startup::measure(start, target, logs, regime)?;
    println!(
        "bench · {} · {} · PID {} · pressão inicial {} · energia ao fim {}",
        regime.name(),
        super::release::label(env!("CARGO_PKG_VERSION")),
        sample.pid,
        sample.pressure,
        startup::power_mode()
    );
    for (name, ns) in [
        "preparação",
        "serviços até spawn",
        "criação do processo",
        "processo e ART até attach",
        "attach até bind",
        "vínculo até finishAttach",
        "despacho da Activity",
        "Activity até quadro recebido",
        "quadro até Metal",
        "encerramento após Metal",
    ]
    .iter()
    .zip(sample.intervals_ns)
    {
        println!("  {name} {:.3} ms", ms(ns));
    }
    println!("CLI → Metal {:.3} ms", ms(sample.startup_ns));
    println!(
        "bench startup_ns={} shutdown_ns={}",
        sample.startup_ns, sample.intervals_ns[9]
    );
    Ok(true)
}

fn result(stdout: &[u8]) -> Option<(i64, i64)> {
    let last = std::str::from_utf8(stdout).ok()?.lines().last()?;
    let (a, b) = last
        .strip_prefix("bench startup_ns=")?
        .split_once(" shutdown_ns=")?;
    let pair = (a.parse().ok()?, b.parse().ok()?);
    (pair.0 > 0 && pair.1 >= 0).then_some(pair)
}

pub(super) fn repeat(args: &[String], n: u16) -> io::Result<bool> {
    let index = args
        .iter()
        .position(|s| s == "--repeat")
        .ok_or(io::ErrorKind::InvalidInput)?;
    let mut run = Command::new(std::env::current_exe()?);
    run.arg("run")
        .args(&args[..index])
        .args(&args[index + 2..])
        .stderr(Stdio::inherit())
        .stdin(Stdio::inherit());
    let (mut launches, mut shutdowns) = (Vec::new(), Vec::new());
    for i in 1..=n {
        println!("execução {i}/{n}");
        io::stdout().flush()?;
        let output = run.output()?;
        io::stdout().write_all(&output.stdout)?;
        if output.status.success()
            && let Some((a, b)) = result(&output.stdout)
        {
            launches.push(a);
            shutdowns.push(b);
        } else {
            eprintln!("execução {i} inválida ({})", output.status);
            if output.status.code().is_none() {
                break;
            }
        }
    }
    println!("amostras válidas {}/{n}", launches.len());
    let complete = launches.len() == usize::from(n);
    for (label, values) in [("CLI → Metal", launches), ("encerramento", shutdowns)] {
        if let Some([min, mean, median, p95, max]) = stats(values) {
            println!(
                "{label} (ms) · mínimo {min:.3} · média {mean:.3} · mediana {median:.3} · p95 {p95:.3} · máximo {max:.3}"
            );
        }
    }
    Ok(complete)
}

fn stats(mut ns: Vec<i64>) -> Option<[f64; 5]> {
    ns.sort_unstable();
    let min = *ns.first()?;
    let n = ns.len();
    let mean = ns.iter().copied().map(ms).sum::<f64>() / n as f64;
    let median = (ms(ns[(n - 1) / 2]) + ms(ns[n / 2])) / 2.;
    Some([
        ms(min),
        mean,
        median,
        ms(ns[(95 * n).div_ceil(100) - 1]),
        ms(ns[n - 1]),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_summary_uses_nearest_rank_and_both_middle_samples() {
        assert_eq!(stats(vec![]), None);
        assert_eq!(stats(vec![2_000_000]), Some([2.; 5]));
        assert_eq!(
            stats((1..=20).rev().map(|n| n * 1_000_000).collect()),
            Some([1., 10.5, 10.5, 19., 20.])
        );
        assert_eq!(
            result(b"log\nbench startup_ns=15 shutdown_ns=2\n"),
            Some((15, 2))
        );
        assert_eq!(result(b"bench startup_ns=0 shutdown_ns=1"), None);
        assert_eq!(result(b"bench startup_ns=42 shutdown_ns=1\nfailed"), None);
    }
    #[test]
    fn bench_options_preserve_regime_and_reject_ambiguous_close() {
        let parsed = |s: &str| {
            super::super::parse_launch(&s.split_whitespace().map(String::from).collect::<Vec<_>>())
                .map(|l| (l.bench, l.repeat, l.regime))
        };
        for regime in [Regime::SystemServer, Regime::QuickCore, Regime::Hybrid] {
            assert_eq!(
                parsed(&format!(
                    "--repeat 2 app.apk -l --regime {} --bench",
                    regime.name()
                )),
                Some((true, Some(2), regime))
            );
        }
        for s in [
            "app --repeat 2",
            "app --bench --repeat 0",
            "app --bench --hold 1",
            "app --bench --bench",
            "app --bench --repeat 1 --repeat 2",
            "app --bench --repeat",
        ] {
            assert!(parsed(s).is_none());
        }
    }
}
