//! Consumption of one process over an interval. `usage PID WARMUP SECONDS`
//! prints one JSON line with CPU, wakeups and memory, read through libproc.
use std::{thread::sleep, time::Duration};

fn main() {
    let a: Vec<f64> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let [pid, warmup, seconds] = a[..] else {
        eprintln!("usage PID WARMUP SECONDS");
        std::process::exit(64);
    };
    let pid = pid as i32;
    let read = || {
        aether_admin::host::usage(pid).unwrap_or_else(|| {
            eprintln!("process {pid} is not readable");
            std::process::exit(1);
        })
    };
    sleep(Duration::from_secs_f64(warmup));
    let (start, at) = (read(), std::time::Instant::now());
    let mut most = start.footprint;
    while at.elapsed().as_secs_f64() < seconds {
        sleep(Duration::from_secs(1));
        most = most.max(read().footprint);
    }
    let (end, span) = (read(), at.elapsed().as_secs_f64());
    if end.start != start.start {
        eprintln!("process {pid} was replaced");
        std::process::exit(1);
    }
    let rate = |a: u64, b: u64| (b - a) as f64 / span;
    println!(
        "{}",
        serde_json::json!({
            "seconds": (span * 100.).round() / 100.,
            "startup_cpu_ms": start.cpu_ns / 1_000_000,
            "cpu_percent": (rate(start.cpu_ns, end.cpu_ns) / 1e4).round() / 1e3,
            "idle_wakeups_per_s": (rate(start.idle_wakeups, end.idle_wakeups) * 100.).round() / 100.,
            "interrupt_wakeups_per_s": (rate(start.interrupt_wakeups, end.interrupt_wakeups) * 100.).round() / 100.,
            "footprint_bytes": end.footprint,
            "footprint_peak_bytes": most,
            "resident_bytes": end.resident,
            "threads": end.threads,
            "read_bytes": end.disk_read - start.disk_read,
            "written_bytes": end.disk_write - start.disk_write,
        })
    );
}
