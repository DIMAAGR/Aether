//! Per-stage SHA input (calling thread) and host counters (entire supervisor).
//! No cache or authorization is retained by the diagnostic.
use super::*;
use std::{cell::Cell, ops::RangeInclusive, os::unix::fs::OpenOptionsExt};

#[derive(Default, Copy, Clone)]
struct Counts {
    bytes: u64,
    calls: u64,
    objects: u64,
}

thread_local! {
    static ACTIVE: Cell<Option<Counts>> = const { Cell::new(None) };
}

struct Counted<R>(R, Counts);
impl<R: Read> Read for Counted<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.1.calls += 1;
        let size = self.0.read(buffer)?;
        self.1.bytes += size as u64;
        Ok(size)
    }
}

pub(super) fn sha256_matches(
    source: impl Read,
    sizes: RangeInclusive<u64>,
    expected: &str,
) -> io::Result<bool> {
    use crate::shared::algorithms::digest;
    let Some(counts) = ACTIVE.get() else {
        return digest::sha256_matches(source, sizes, expected);
    };
    let mut reader = Counted(source, counts);
    let result = digest::sha256_matches(&mut reader, sizes, expected);
    reader.1.objects += 1;
    ACTIVE.set(Some(reader.1));
    result
}

struct Scope;
impl Drop for Scope {
    fn drop(&mut self) {
        ACTIVE.set(None);
    }
}

pub(super) fn measure<T>(
    enabled: bool,
    logs: &Path,
    stage: &'static str,
    work: impl FnOnce() -> io::Result<T>,
) -> io::Result<T> {
    if !enabled {
        return work();
    }
    if ACTIVE.get().is_some() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut out = File::options()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(logs.join(format!("reuse-{stage}.json")))?;
    let before = process::current_usage()?;
    let scope = Scope;
    ACTIVE.set(Some(Counts::default()));
    let start = uptime_ns()?;
    let result = work();
    let elapsed = uptime_ns()? - start;
    let counts = ACTIVE.get().unwrap();
    drop(scope);
    let after = process::current_usage()?;
    let (a, b) = (before.usage, after.usage);
    let faults = match (before.task, after.task) {
        (Some(a), Some(b)) => (i64::from(b.pti_faults) - i64::from(a.pti_faults)).to_string(),
        _ => "null".into(),
    };
    writeln!(
        out,
        r#"{{"stage":"{stage}","ok":{},"wall_ns":{elapsed},"sha_bytes":{},"read_calls":{},"objects":{},"faults":{faults},"pageins":{},"disk_read":{},"cpu_ticks":{},"timebase":{:?}}}"#,
        result.is_ok(),
        counts.bytes,
        counts.calls,
        counts.objects,
        b.ri_pageins.saturating_sub(a.ri_pageins),
        b.ri_diskio_bytesread.saturating_sub(a.ri_diskio_bytesread),
        b.ri_user_time.saturating_sub(a.ri_user_time)
            + b.ri_system_time.saturating_sub(a.ri_system_time),
        after.timebase
    )?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_eof_bounds_and_resets_after_failure() -> io::Result<()> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let root = std::env::temp_dir().join(format!("reuse-{:x}", u128::from_ne_bytes(id)));
        fs::create_dir(&root)?;
        let result: io::Result<()> = measure(true, &root, "sample", || {
            assert!(sha256_matches(&b"abc"[..], 3..=3, &sha256_hex(b"abc"))?);
            assert!(!sha256_matches(&b"abc"[..], 1..=1, "")?);
            Err(io::ErrorKind::InvalidData.into())
        });
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
        let row = fs::read_to_string(root.join("reuse-sample.json"))?;
        assert!(row.contains(r#""sha_bytes":5,"read_calls":3,"objects":2"#));
        assert!(row.contains(r#""ok":false"#));
        assert!(ACTIVE.get().is_none());
        assert!(measure(true, &root, "sample", || Ok(())).is_err());
        measure(false, &root, "silent", || Ok(()))?;
        assert!(!root.join("reuse-silent.json").exists());
        fs::remove_dir_all(root)
    }
}
