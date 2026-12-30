//! Diagnostic totals for SystemServer and visual workers.
//! No filenames or file contents leave the worker.
pub(super) mod visual;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

static ACTIVE: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Counts {
    reads: AtomicU64,
    bytes: AtomicU64,
    maps: AtomicU64,
    mapped: AtomicU64,
}

static COUNTERS: std::sync::LazyLock<[Counts; 5]> = std::sync::LazyLock::new(Default::default);

pub(super) fn enable() {
    if std::env::var_os(crate::core::contracts::activation_trace_key()).as_deref()
        == Some("1".as_ref())
    {
        ACTIVE.store(true, Relaxed);
    }
}

fn group(name: &[u8]) -> Option<usize> {
    if name.starts_with(b"/data/system/package_cache/") {
        Some(0)
    } else if name == b"/system/framework/framework-res.apk" {
        Some(1)
    } else if name.ends_with(b".apk") {
        Some(2)
    } else if name.ends_with(b".jar") {
        Some(3)
    } else if name.ends_with(b".so") {
        Some(4)
    } else {
        None
    }
}

pub(super) fn record(name: &[u8], length: usize, mapped: bool) {
    visual::record(name, length, mapped);
    if ACTIVE.load(Relaxed)
        && let Some(i) = group(name)
    {
        COUNTERS[i].record(length, mapped);
    }
}

impl Counts {
    fn record(&self, length: usize, mapped: bool) {
        let (calls, bytes) = if mapped {
            (&self.maps, &self.mapped)
        } else {
            (&self.reads, &self.bytes)
        };
        calls.fetch_add(1, Relaxed);
        bytes.fetch_add(length as u64, Relaxed);
    }
}

// This is a sample, never a readiness signal. The normal supervisor
// independently checks the writer barrier and the completed line.
pub(super) fn sample(fd: i32, bytes: &[u8]) {
    visual::sample(fd, bytes);
    if !ACTIVE.load(Relaxed) {
        return;
    }
    let stage = match fd {
        2 if std::str::from_utf8(bytes).is_ok_and(|line| {
            line.contains("SystemServerTiming: StartPackageManagerService took to complete:")
        }) =>
        {
            "pm"
        }
        1 if bytes.trim_ascii_end() == b"headless: package queue drained" => {
            ACTIVE.store(false, Relaxed);
            "drain"
        }
        _ => return,
    };
    for (name, c) in ["parser", "framework", "apk", "jar", "dso"]
        .into_iter()
        .zip(COUNTERS.iter())
    {
        // Guest logcat writes to the same open description via another
        // descriptor. Format first so a concurrent write cannot split a row.
        let row = format!(
            "scan-io {stage} {name} {} {} {} {}\n",
            c.reads.load(Relaxed),
            c.bytes.load(Relaxed),
            c.maps.load(Relaxed),
            c.mapped.load(Relaxed)
        );
        let _ = std::io::stderr().lock().write_all(row.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scan_io_distinguishes_cache_and_mapping() {
        assert_eq!(
            group(b"/data/system/package_cache/version/name.apk"),
            Some(0)
        );
        assert_eq!(group(b"/system/framework/framework-res.apk"), Some(1));
        assert_eq!(group(b"/data/app/example/base.apk"), Some(2));
        assert_eq!(group(b"/system/a.jar"), Some(3));
        assert_eq!(group(b"/system/lib64/a.so"), Some(4));
        assert_eq!(group(b"/data/system/packages.xml"), None);
        assert_eq!(group(b"/data/system/package_cache_other/x"), None);
    }
}
