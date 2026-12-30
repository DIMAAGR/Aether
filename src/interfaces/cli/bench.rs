//! One production CLI process per sample. No unreported warmup.
use aether::activity::{LaunchLogs, Regime, startup};
use std::{
    io::{self, Write},
    process::{Command, Stdio},
};

const PHASES: [&str; 9] = [
    "preparação",
    "serviços até spawn",
    "criação do processo",
    "processo e ART até attach",
    "attach até bind",
    "vínculo até finishAttach",
    "despacho da Activity",
    "Activity até quadro recebido",
    "quadro até Metal",
];

const MIB: f64 = aether::units::MIB as f64;
fn mib(bytes: u64) -> f64 {
    bytes as f64 / MIB
}

fn ms(ns: i64) -> f64 {
    ns as f64 / 1e6
}

pub(super) fn single_json(
    start: i64,
    target: &str,
    logs: LaunchLogs,
    regime: Regime,
    out_path: Option<&str>,
) -> io::Result<bool> {
    let sample = startup::measure(start, target, logs, regime)?;
    let m = &sample.memory;
    let phases: Vec<String> = sample.intervals_ns[..PHASES.len()]
        .iter()
        .map(i64::to_string)
        .collect();
    let json = format!(
        "{{\"schema\":\"1.0\",\"regime\":{},\"target\":{},\"pid\":{},\"pressure\":{},\"startup_ns\":{},\"shutdown_ns\":{},\"phases_ns\":[{}],\"peak_bytes\":{},\"idle_bytes\":{},\"shared_bytes\":{},\"peak_procs\":{},\"peak_threads\":{},\"idle_procs\":{},\"idle_threads\":{}}}\n",
        super::apps::quoted(regime.name()),
        super::apps::quoted(target),
        sample.pid,
        super::apps::quoted(&sample.pressure),
        sample.startup_ns,
        sample.intervals_ns[9],
        phases.join(","),
        m.peak.bytes,
        m.idle.bytes,
        m.shared_bytes.map_or_else(|| "null".into(), |v| v.to_string()),
        m.peak.processes.len(),
        m.peak.threads,
        m.idle.processes.len(),
        m.idle.threads,
    );
    if let Some(path) = out_path {
        std::fs::write(path, json.as_bytes())?;
        println!("bench · json exported to {path}");
    } else {
        print!("{json}");
    }
    Ok(true)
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
    for (name, ns) in PHASES
        .into_iter()
        .chain(["encerramento após coleta"])
        .zip(sample.intervals_ns)
    {
        println!("  {name} {:.3} ms", ms(ns));
    }
    println!("CLI → Metal {:.3} ms", ms(sample.startup_ns));
    let m = &sample.memory;
    println!(
        "repouso {:.3} ms · inspeção {:.3} ms · {} amostras (período {} ms)",
        ms(m.idle_ns),
        ms(m.inspection_ns),
        m.samples,
        startup::PERIOD_MS
    );
    for (phase, snapshot) in [
        ("pico físico observado", &m.peak),
        ("repouso 10 s", &m.idle),
    ] {
        println!(
            "{phase} · {:.2} MiB · {} processos · {} threads",
            mib(snapshot.bytes),
            snapshot.processes.len(),
            snapshot.threads
        );
    }
    println!(
        "máximos observados separadamente · {} processos · {} threads",
        m.max_processes, m.max_threads
    );
    println!("MiB por processo · picos individuais em instantes independentes");
    println!(
        "     PID      pico   no pico geral    repouso   RSS repouso  threads pico/repouso  FDs pico/repouso  processo"
    );
    for p in &m.individual {
        let peak = m.peak.processes.iter().find(|q| p.same_instance(q));
        let idle = m.idle.processes.iter().find(|q| p.same_instance(q));
        let show = |n: Option<u64>| {
            n.map(|n| format!("{:.2}", mib(n)))
                .unwrap_or_else(|| "–".into())
        };
        let role = if p.pid == sample.pid && idle.is_some() {
            " (app)"
        } else if p.pid == std::process::id() {
            " (CLI)"
        } else {
            ""
        };
        println!(
            "{:8} {:9.2} {:15} {:10} {:13} {:12}/{:7} {:9}/{:7}  {}{role}",
            p.pid,
            mib(p.footprint),
            show(peak.map(|p| p.footprint)),
            show(idle.map(|p| p.footprint)),
            show(idle.map(|p| p.resident)),
            peak.map(|p| p.threads.to_string())
                .unwrap_or_else(|| "–".into()),
            idle.map(|p| p.threads.to_string())
                .unwrap_or_else(|| "–".into()),
            peak.and_then(|p| p.fds)
                .map(|n| n.to_string())
                .unwrap_or_else(|| "–".into()),
            idle.and_then(|p| p.fds)
                .map(|n| n.to_string())
                .unwrap_or_else(|| "–".into()),
            p.name
        );
    }
    let shared = m
        .shared_bytes
        .map(|n| format!("{:.2} MiB", mib(n)))
        .unwrap_or_else(|| "n/d".into());
    println!("compartilhada estimada em repouso · {shared} · separada do total físico");
    let show_fds = |value: Option<u64>| value.map(|n| n.to_string()).unwrap_or_else(|| "na".into());
    let max_fds = show_fds(m.max_fds);
    let peak_fds = show_fds(m.peak.fds);
    let idle_fds = show_fds(m.idle.fds);
    println!(
        "FDs · máximo {max_fds} · no pico físico {peak_fds} · repouso {idle_fds} · {}/{} amostras completas",
        m.fd_samples, m.samples
    );
    for (phase, observation) in ["before", "after"].into_iter().zip(&sample.host_memory) {
        println!("{}", host_record(phase, observation.as_ref()));
    }
    println!(
        "bench fds {max_fds} {peak_fds} {idle_fds} {} {}",
        m.fd_samples, m.samples
    );
    print!("bench phases_ns");
    for duration in &sample.intervals_ns[..PHASES.len()] {
        print!(" {duration}");
    }
    println!();
    println!("bench maxima {} {}", m.max_processes, m.max_threads);
    println!(
        "bench memory {} {} {} {} {} {} {}",
        m.peak.bytes,
        m.idle.bytes,
        m.shared_bytes
            .map(|v| v.to_string())
            .unwrap_or_else(|| "na".into()),
        m.peak.processes.len(),
        m.peak.threads,
        m.idle.processes.len(),
        m.idle.threads
    );
    println!(
        "bench startup_ns={} shutdown_ns={}",
        sample.startup_ns, sample.intervals_ns[9]
    );
    Ok(true)
}

fn host_record(phase: &str, observation: Option<&startup::HostMemoryObservation>) -> String {
    match observation {
        Some(host) => format!(
            "bench host {phase} {} {} {} {} {} {} {} {} {}",
            host.total,
            host.free_non_speculative,
            host.compressor,
            host.uncompressed_in_compressor,
            host.swap_used,
            host.compressions,
            host.decompressions,
            host.swapins,
            host.swapouts
        ),
        None => format!("bench host {phase} na"),
    }
}

/// The parent only needs the four required footer lines, optional FDs and
/// the two host observations. Count prefixes throughout stdout so stray or
/// malformed earlier records cannot be hidden by a valid-looking footer.
struct Report<'a> {
    tail: [Option<&'a str>; 7],
    fd_rows: usize,
    host_rows: usize,
}

impl<'a> Report<'a> {
    fn read(stdout: &'a [u8]) -> Option<Self> {
        let mut report = Self {
            tail: [None; 7],
            fd_rows: 0,
            host_rows: 0,
        };
        for (index, line) in std::str::from_utf8(stdout).ok()?.lines().rev().enumerate() {
            if let Some(slot) = report.tail.get_mut(index) {
                *slot = Some(line);
            }
            report.fd_rows += usize::from(line.starts_with("bench fds"));
            report.host_rows += usize::from(line.starts_with("bench host"));
        }
        Some(report)
    }

    fn result(&self) -> Option<(i64, i64)> {
        let last = self.tail[0]?;
        let (a, b) = last
            .strip_prefix("bench startup_ns=")?
            .split_once(" shutdown_ns=")?;
        let pair = (a.parse().ok()?, b.parse().ok()?);
        (pair.0 > 0 && pair.1 >= 0).then_some(pair)
    }

    fn phase_result(&self, total: i64) -> Option<[i64; PHASES.len()]> {
        let line = self.tail[3]?;
        let mut fields = line.strip_prefix("bench phases_ns ")?.split(' ');
        let mut phases = [0; PHASES.len()];
        let mut sum = 0_i64;
        for phase in &mut phases {
            let field = fields.next()?;
            if !field.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            *phase = field.parse().ok()?;
            sum = sum.checked_add(*phase)?;
        }
        (fields.next().is_none() && sum == total).then_some(phases)
    }

    fn memory_result(&self) -> Option<[Option<i64>; 9]> {
        let line = self.tail[1]?;
        let (processes, threads) = self.tail[2]?
            .strip_prefix("bench maxima ")?
            .split_once(' ')?;
        let mut fields = line.strip_prefix("bench memory ")?.split_ascii_whitespace();
        let mut data = [None; 9];
        data[7] = Some(processes.parse().ok()?);
        data[8] = Some(threads.parse().ok()?);
        for (index, value) in data[..7].iter_mut().enumerate() {
            let field = fields.next()?;
            if index == 2 && field == "na" {
                continue;
            }
            let n = field.parse::<i64>().ok()?;
            if n < 0 || (index != 2 && n == 0) {
                return None;
            }
            *value = Some(n);
        }
        (fields.next().is_none()
            && data[0] >= data[1]
            && data[4] >= data[3]
            && data[6] >= data[5]
            && data[7] >= data[3].max(data[5])
            && data[8] >= data[4].max(data[6]).max(data[7]))
        .then_some(data)
    }

    fn fd_result(&self) -> Option<[Option<i64>; 5]> {
        if self.fd_rows == 0 {
            return Some([None; 5]);
        }
        if self.fd_rows != 1 {
            return None;
        }
        let record = self.tail[4]?;
        let mut fields = record.strip_prefix("bench fds ")?.split(' ');
        let mut data = [None; 5];
        for (index, value) in data.iter_mut().enumerate() {
            let field = fields.next()?;
            if field == "na" && index < 3 {
                continue;
            }
            if !field.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            *value = Some(field.parse::<i64>().ok()?);
        }
        let (complete, total) = (data[3]?, data[4]?);
        (fields.next().is_none()
            && total > 0
            && complete <= total
            && (complete > 0) == data[0].is_some()
            && data[0] >= data[1].max(data[2])
            && (complete < total || data[1].is_some() && data[2].is_some()))
        .then_some(data)
    }

    /// A missing observation is distinct from a malformed machine record.
    fn host_result(&self) -> Option<[Option<[i64; 9]>; 2]> {
        if self.host_rows == 0 {
            return Some([None, None]);
        }
        if self.host_rows != 2 {
            return None;
        }
        let offset = 4 + usize::from(self.tail[4]?.starts_with("bench fds "));
        let after = self.tail[offset]?;
        let before = self.tail[offset + 1]?;
        let parse = |line: &str, phase: &str| {
            let record = line.strip_prefix(phase)?;
            if record == "na" {
                return Some(None);
            }
            let mut fields = record.split(' ');
            let mut values = [0; 9];
            for value in &mut values {
                let field = fields.next()?;
                if !field.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                *value = field.parse::<i64>().ok()?;
            }
            (fields.next().is_none()
                && values[0] > 0
                && values[1] <= values[0]
                && values[2] <= values[0])
                .then_some(Some(values))
        };
        let before = parse(before, "bench host before ")?;
        let after = parse(after, "bench host after ")?;
        if let (Some(before), Some(after)) = (before, after)
            && (before[0] != after[0] || before[5..].iter().zip(&after[5..]).any(|(b, a)| b > a))
        {
            return None;
        }
        Some([before, after])
    }
}

// Individual byte-level parser checks use the same report as repeat.
#[cfg(test)]
fn result(stdout: &[u8]) -> Option<(i64, i64)> {
    Report::read(stdout)?.result()
}
#[cfg(test)]
fn phase_result(stdout: &[u8], total: i64) -> Option<[i64; PHASES.len()]> {
    Report::read(stdout)?.phase_result(total)
}
#[cfg(test)]
fn memory_result(stdout: &[u8]) -> Option<[Option<i64>; 9]> {
    Report::read(stdout)?.memory_result()
}
#[cfg(test)]
fn fd_result(stdout: &[u8]) -> Option<[Option<i64>; 5]> {
    Report::read(stdout)?.fd_result()
}
#[cfg(test)]
fn host_result(stdout: &[u8]) -> Option<[Option<[i64; 9]>; 2]> {
    Report::read(stdout)?.host_result()
}

#[derive(Default)]
struct HostSeries {
    bytes: [[Vec<i64>; 5]; 2],
    page_deltas: [Vec<i64>; 4],
}

impl HostSeries {
    fn add(&mut self, observations: [Option<[i64; 9]>; 2]) {
        for (columns, observation) in self.bytes.iter_mut().zip(observations) {
            if let Some(values) = observation {
                for (column, value) in columns.iter_mut().zip(values[..5].iter().copied()) {
                    column.push(value);
                }
            }
        }
        if let [Some(before), Some(after)] = observations {
            for (i, column) in self.page_deltas.iter_mut().enumerate() {
                column.push(after[i + 5] - before[i + 5]);
            }
        }
    }

    fn print(self, n: u16) {
        for (phase, columns) in ["antes", "depois"].into_iter().zip(self.bytes) {
            for (label, values) in [
                "total",
                "livre não especulativa",
                "compressor físico",
                "equivalente lógico no compressor",
                "swap usado",
            ]
            .into_iter()
            .zip(columns)
            {
                let count = values.len();
                if let Some([min, mean, median, p95, max]) = summary(values, MIB) {
                    println!(
                        "host global {phase} · {label} (MiB, {count}/{n}) · mínimo {min:.2} · média {mean:.2} · mediana {median:.2} · p95 {p95:.2} · máximo {max:.2}"
                    );
                } else {
                    println!("host global {phase} · {label} · n/d");
                }
            }
        }
        for (label, values) in ["compressions", "decompressions", "swapins", "swapouts"]
            .into_iter()
            .zip(self.page_deltas)
        {
            let count = values.len();
            if let Some([min, mean, median, p95, max]) = summary(values, 1.) {
                println!(
                    "host global Δ {label} (páginas, {count}/{n}) · mínimo {min:.2} · média {mean:.2} · mediana {median:.2} · p95 {p95:.2} · máximo {max:.2}"
                );
            } else {
                println!("host global Δ {label} · n/d");
            }
        }
    }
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
    let mut phases: [Vec<i64>; PHASES.len()] = Default::default();
    let mut memory: [Vec<i64>; 9] = Default::default();
    let mut fds: [Vec<i64>; 5] = Default::default();
    let mut host = HostSeries::default();
    for i in 1..=n {
        println!("execução {i}/{n}");
        io::stdout().flush()?;
        let output = run.output()?;
        io::stdout().write_all(&output.stdout)?;
        if output.status.success()
            && let Some(report) = Report::read(&output.stdout)
            && let Some((a, b)) = report.result()
            && let Some(intervals) = report.phase_result(a)
            && let Some(values) = report.memory_result()
            && let Some(fd_values) = report.fd_result()
            && let Some(observations) = report.host_result()
        {
            host.add(observations);
            for (column, value) in fds.iter_mut().zip(fd_values) {
                if let Some(n) = value {
                    column.push(n);
                }
            }
            for (column, value) in memory.iter_mut().zip(values) {
                if let Some(n) = value {
                    column.push(n);
                }
            }
            for (column, value) in phases.iter_mut().zip(intervals) {
                column.push(value);
            }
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
    for (label, values) in [("CLI → Metal", launches), ("encerramento", shutdowns)]
        .into_iter()
        .chain(PHASES.into_iter().zip(phases))
    {
        if let Some([min, mean, median, p95, max]) = stats(values) {
            println!(
                "{label} (ms) · mínimo {min:.3} · média {mean:.3} · mediana {median:.3} · p95 {p95:.3} · máximo {max:.3}"
            );
        }
    }
    for (i, (label, values)) in [
        "pico físico (MiB)",
        "repouso 10 s (MiB)",
        "compartilhada estimada (MiB)",
        "processos no pico",
        "threads no pico",
        "processos em repouso",
        "threads em repouso",
        "máximo de processos simultâneos",
        "máximo de threads simultâneas",
    ]
    .into_iter()
    .zip(memory)
    .enumerate()
    {
        let count = values.len();
        if let Some([min, mean, median, p95, max]) = summary(values, if i < 3 { MIB } else { 1. }) {
            println!(
                "{label} ({count}/{n}) · mínimo {min:.2} · média {mean:.2} · mediana {median:.2} · p95 {p95:.2} · máximo {max:.2}"
            );
        } else if i == 2 {
            println!("{label} · n/d");
        }
    }
    for (label, values) in [
        "máximo de FDs (amostras completas)",
        "FDs no pico físico",
        "FDs em repouso",
        "amostras completas de FDs",
        "amostras totais de FDs",
    ]
    .into_iter()
    .zip(fds)
    {
        let count = values.len();
        if let Some([min, mean, median, p95, max]) = summary(values, 1.) {
            println!(
                "{label} ({count}/{n}) · mínimo {min:.2} · média {mean:.2} · mediana {median:.2} · p95 {p95:.2} · máximo {max:.2}"
            );
        } else {
            println!("{label} · n/d");
        }
    }
    host.print(n);
    Ok(complete)
}

fn stats(ns: Vec<i64>) -> Option<[f64; 5]> {
    summary(ns, 1e6)
}

fn summary(mut ns: Vec<i64>, unit: f64) -> Option<[f64; 5]> {
    let convert = |n: i64| n as f64 / unit;
    ns.sort_unstable();
    let min = *ns.first()?;
    let n = ns.len();
    let mean = ns.iter().copied().map(convert).sum::<f64>() / n as f64;
    let median = (convert(ns[(n - 1) / 2]) + convert(ns[n / 2])) / 2.;
    Some([
        convert(min),
        mean,
        median,
        convert(ns[(95 * n).div_ceil(100) - 1]),
        convert(ns[n - 1]),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn phases_cover_startup_exactly() {
        let parse = |s| {
            phase_result(
                format!("bench phases_ns {s}\ncounts\nmemory\ntiming\n").as_bytes(),
                36,
            )
        };
        assert_eq!(
            parse("0 1 2 3 4 5 6 7 8"),
            Some([0, 1, 2, 3, 4, 5, 6, 7, 8])
        );
        for invalid in [
            "1 2 3 4 5 6 7 8",
            "0 1 2 3 4 5 6 7 8 0",
            "-1 2 2 3 4 5 6 7 8",
            "0 1 2 3 4 5 6 7 9",
            "9223372036854775807 1 2 3 4 5 6 7 8",
        ] {
            assert_eq!(parse(invalid), None);
        }
    }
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
    fn resource_series_does_not_coerce_missing_shared_pages_to_zero() {
        let sample = |line: &str| {
            memory_result(
                format!(
                    "bench maxima 3 5\nbench memory {line}\nbench startup_ns=2 shutdown_ns=1\n"
                )
                .as_bytes(),
            )
        };
        assert_eq!(sample("300 100 na 2 3 1 1").unwrap()[2], None);
        assert_eq!(sample("300 100 0 2 3 1 1").unwrap()[2], Some(0));
        for bad in [
            "300 100 0 4 4 1 1",
            "300 100 0 2 3 1 6",
            "300 100 -1 2 3 1 1",
            "300 100 8 2 3 1",
            "300 100 8 2 3 1 1 9",
            "100 300 8 2 3 1 1",
            "100 100 8 2 1 1 1",
        ] {
            assert!(sample(bad).is_none());
        }
        assert_eq!(
            summary(vec![1048576, 2097152], MIB),
            Some([1., 1.5, 1.5, 2., 2.])
        );
    }

    #[test]
    fn descriptor_series_preserves_zero_missing_and_coverage() {
        let parse =
            |line: &str| fd_result(format!("{line}\nphases\ncounts\nmemory\ntiming\n").as_bytes());
        assert_eq!(parse("old output"), Some([None; 5]));
        assert_eq!(
            parse("bench fds 12 6 na 7 8"),
            Some([Some(12), Some(6), None, Some(7), Some(8)])
        );
        assert_eq!(
            parse("bench fds 0 0 0 8 8"),
            Some([Some(0), Some(0), Some(0), Some(8), Some(8)])
        );
        assert_eq!(
            parse("bench fds na na na 0 8"),
            Some([None, None, None, Some(0), Some(8)])
        );
        for invalid in [
            "na na na 1 8",
            "0 0 0 0 8",
            "12 13 na 7 8",
            "12 6 na 8 8",
            "12 6 7 9 8",
            "na na na 0 0",
            "-1 0 0 1 8",
            "12 6 7 1 8\nbench fds 12 6 7 1 8",
        ] {
            assert!(parse(&format!("bench fds {invalid}")).is_none());
        }
    }

    #[test]
    fn host_record_uses_bytes_and_cumulative_page_counters() {
        let sample = startup::HostMemoryObservation {
            total: 8192,
            free_non_speculative: 200,
            compressor: 120,
            uncompressed_in_compressor: 260,
            swap_used: 98,
            compressions: 12,
            decompressions: 8,
            swapins: 0,
            swapouts: 2,
        };
        assert_eq!(
            host_record("before", Some(&sample)),
            "bench host before 8192 200 120 260 98 12 8 0 2"
        );
        assert_eq!(host_record("after", None), "bench host after na");
    }

    #[test]
    fn host_series_requires_ordered_endpoints_and_tracks_pair_coverage() {
        let first = "bench host before 8192 200 120 260 98 12 8 0 2";
        let second = "bench host after 8192 180 100 180 112 15 11 0 3";
        let parse = |records: &str| {
            host_result(
                format!("{records}\nbench fds 12 6 7 8 8\nphases\ncounts\nmemory\ntiming\n")
                    .as_bytes(),
            )
        };
        assert_eq!(parse("old output"), Some([None, None]));
        let full = parse(&format!("{first}\n{second}")).unwrap();
        assert_eq!(full[0].unwrap(), [8192, 200, 120, 260, 98, 12, 8, 0, 2]);
        assert_eq!(full[1].unwrap(), [8192, 180, 100, 180, 112, 15, 11, 0, 3]);
        let partial = parse(&format!("bench host before na\n{second}")).unwrap();
        assert_eq!(partial[0], None);
        assert_eq!(
            parse("bench host before na\nbench host after na"),
            Some([None, None])
        );
        for invalid in [
            first.to_owned(),
            format!("{second}\n{first}"),
            format!("{first}\n{first}\n{second}"),
            format!("{first}\n{}", second.replace("8192", "8193")),
            format!("{first}\n{}", second.replace("180 100", "9000 100")),
            format!("{first}\n{}", second.replace("15 11", "10 11")),
            format!("{first}\n{}", second.replace("0 3", "0")),
            format!("{first}\n{}", second.replace("112", "9223372036854775808")),
        ] {
            assert!(parse(&invalid).is_none());
        }
        let mut series = HostSeries::default();
        series.add(full);
        series.add(partial);
        series.add([None, None]);
        assert_eq!(series.bytes[0][1], [200]);
        assert_eq!(series.bytes[1][1], [180, 180]);
        assert_eq!(series.page_deltas, [vec![3], vec![3], vec![0], vec![1]]);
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
