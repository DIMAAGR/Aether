//! One observation per real opening. All marks use Darwin uptime, including
//! Metal presentedTime. The phase names describe observable boundaries.
mod memory;
use super::*;
use crate::platforms::memory_pressure::{HostMemory, PressureLevel};
use memory::Observer;
pub use memory::{Memory, PERIOD_MS, Snapshot};
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Window<'a> {
    Interactive(u16),
    Measure(&'a Record),
    /// Another app uses it. There is no window and no time limit.
    Background,
}
impl<'a> Window<'a> {
    pub(super) fn record(self) -> Option<&'a Record> {
        match self {
            Self::Measure(r) => Some(r),
            _ => None,
        }
    }
    pub(super) fn seconds(self) -> u16 {
        match self {
            Self::Interactive(t) => t,
            Self::Measure(_) => 10,
            Self::Background => 0,
        }
    }
    pub(super) fn argument(self) -> String {
        match self {
            Self::Measure(_) => "-1".into(),
            Self::Interactive(t) => t.to_string(),
            Self::Background => "0".into(),
        }
    }
}

#[derive(Default, PartialEq)]
pub(super) struct Record {
    services: OnceLock<i64>,
    process: OnceLock<(i64, i64, u32, u64)>,
    frames: OnceLock<[i64; 6]>,
    idle: OnceLock<Result<memory::Idle, String>>,
}
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "marcos de inicialização ausentes ou inconsistentes",
    )
}

impl Record {
    pub(super) fn services(&self) -> io::Result<()> {
        self.services.set(uptime_ns()?).map_err(|_| invalid())
    }
    pub(super) fn spawned(&self, start: i64, child: &mut std::process::Child) -> io::Result<()> {
        let after = uptime_ns()?;
        let identity = process::child_usage(child, false)?
            .usage
            .ri_proc_start_abstime;
        if identity == 0 {
            return Err(invalid());
        }
        self.process
            .set((start, after, child.id(), identity))
            .map_err(|_| invalid())
    }
    pub(super) fn collect(&self, logs: &Path, broker: &str) -> io::Result<()> {
        let pid = self.process.get().ok_or_else(invalid)?.2;
        // Both writers have retired. The managed preview inherits the host
        // umask, so requiring the direct broker's exact 0600 would reject it.
        const PREVIEW: &str = "preview.stdout";
        let dir = package_cache::directory(logs)?;
        let owner = dir.metadata()?;
        let read = |name: &str| -> io::Result<(String, fs::Metadata)> {
            // openat with O_NOFOLLOW and O_NONBLOCK also makes a substituted
            // FIFO rejectable before a read can wait for a writer.
            let file = private_files::open(&dir, name.as_bytes(), true, false, false)?;
            let meta = file.metadata()?;
            if !meta.is_file()
                || meta.nlink() != 1
                || meta.uid() != owner.uid()
                || meta.dev() != owner.dev()
            {
                return Err(invalid());
            }
            let mut text = String::new();
            file.take(meta.len().saturating_add(1))
                .read_to_string(&mut text)?;
            if text.len() as u64 != meta.len() {
                return Err(invalid());
            }
            Ok((text, meta))
        };
        let (transactions, broker_version) = read(broker)?;
        let (preview, preview_version) = read(PREVIEW)?;
        let marks = parse(pid, &transactions, &preview)?;
        // Publish only if the named pair still belongs to this session.
        private_files::same_version(&broker_version, &logs.join(broker).symlink_metadata()?)?;
        private_files::same_version(&preview_version, &logs.join(PREVIEW).symlink_metadata()?)?;
        if !private_files::same_directory(&owner, &logs.symlink_metadata()?) {
            return Err(invalid());
        }
        self.frames.set(marks).map_err(|_| invalid())
    }
    fn finish(
        self,
        start: i64,
        end: i64,
        pressure: String,
        observer: Observer,
        host_memory: [Option<HostMemoryObservation>; 2],
    ) -> io::Result<Sample> {
        let (before, after, pid, identity) = *self.process.get().ok_or_else(invalid)?;
        let services = *self.services.get().ok_or_else(invalid)?;
        let [attach, bind, bound, schedule, received, presented] =
            *self.frames.get().ok_or_else(invalid)?;
        let times = [
            start, services, before, after, attach, bind, bound, schedule, received, presented, end,
        ];
        if start <= 0 || !times.is_sorted() || presented == start {
            return Err(invalid());
        }
        let idle = self
            .idle
            .into_inner()
            .ok_or_else(invalid)?
            .map_err(io::Error::other)?;
        if idle.end > end {
            return Err(invalid());
        }
        let shutdown = end - idle.end;
        let memory = observer.finish(idle, presented, pid, identity)?;
        Ok(Sample {
            memory,
            host_memory,
            pressure,
            pid,
            startup_ns: presented - start,
            intervals_ns: std::array::from_fn(|i| {
                if i == 9 {
                    shutdown
                } else {
                    times[i + 1] - times[i]
                }
            }),
        })
    }
}

fn parse(pid: u32, broker: &str, preview: &str) -> io::Result<[i64; 6]> {
    let mut times = [0; 6];
    let pid = pid.to_string();
    for line in broker.lines().filter_map(|l| l.strip_prefix("startup ")) {
        let mut fields = line.split_ascii_whitespace();
        if fields.next() != Some(&pid) {
            return Err(invalid());
        }
        let name = fields.next().ok_or_else(invalid)?;
        let index = ["attach", "bind", "bound", "schedule"]
            .iter()
            .position(|&s| s == name)
            .ok_or_else(invalid)?;
        if times[index] != 0 {
            return Err(invalid());
        }
        times[index] = fields
            .next()
            .and_then(|v| v.parse().ok())
            .filter(|&n| n > 0)
            .ok_or_else(invalid)?;
        if fields.next().is_some() {
            return Err(invalid());
        }
    }
    let mut startup = None;
    // Keep only the first receipt, the three withdrawal events and one
    // overflow slot. An app can animate through idle and withdrawal.
    let mut first = None;
    let mut lifecycle = [None; 4];
    let mut slots = lifecycle.iter_mut();
    for line in preview.lines() {
        if let Some(mark) = line.strip_prefix("startup pid=") {
            if startup.replace(mark).is_some() {
                return Err(invalid());
            }
        } else if let Some(receipt) = line.strip_prefix("presented=") {
            first.get_or_insert(receipt);
        } else if line.starts_with("bench idle ") || matches!(line, "close sent" | "revoked") {
            if first.is_none() {
                return Err(invalid());
            }
            if let Some(slot) = slots.next() {
                *slot = Some(line);
            }
        }
    }
    let mut fields = startup.ok_or_else(invalid)?.split_ascii_whitespace();
    if fields.next() != Some(&pid) {
        return Err(invalid());
    }
    let mut value = |key: &str| {
        fields
            .next()
            .and_then(|s| s.strip_prefix(key)?.parse::<i64>().ok())
            .filter(|&n| n > 0)
            .ok_or_else(invalid)
    };
    let frame = value("frame=")?;
    times[4] = value("received=")?;
    times[5] = value("presented=")?;
    let receipt = first.and_then(|s| s.split_once(" time=")).ok_or_else(invalid)?;
    let [idle, close, revoked, extra] = lifecycle;
    match idle {
        Some("bench idle completed") => (),
        Some("bench idle interrupted") => {
            return Err(io::Error::other("bench · interação durante o repouso"));
        }
        _ => return Err(invalid()),
    }
    if close != Some("close sent") || revoked != Some("revoked") || extra.is_some() {
        return Err(invalid());
    }
    let time = receipt.1.parse::<f64>().map_err(|_| invalid())?;
    if fields.next().is_some()
        || frame >= 1 << 62
        || receipt.0 != frame.to_string()
        || !time.is_finite()
        || times[5] != (time * 1e9) as i64
        || !preview.ends_with("revoked\n")
        || times.contains(&0)
        || !times.is_sorted()
    {
        return Err(invalid());
    }
    Ok(times)
}

/// Durations in order, including withdrawal as the last interval.
pub struct Sample {
    pub pid: u32,
    pub startup_ns: i64,
    pub intervals_ns: [i64; 10],
    pub pressure: String,
    pub memory: Memory,
    /// Point observations before opening and after withdrawal; host-wide.
    pub host_memory: [Option<HostMemoryObservation>; 2],
}

/// Sizes in bytes and cumulative page counters since host boot.
pub struct HostMemoryObservation {
    pub total: u64,
    pub free_non_speculative: u64,
    pub compressor: u64,
    pub uncompressed_in_compressor: u64,
    pub swap_used: u64,
    pub compressions: u64,
    pub decompressions: u64,
    pub swapins: u64,
    pub swapouts: u64,
}

impl HostMemoryObservation {
    fn current() -> Option<Self> {
        let memory = HostMemory::current().ok()?;
        Some(Self {
            total: memory.total,
            free_non_speculative: memory.free.checked_sub(memory.speculative)?,
            compressor: memory.compressor,
            uncompressed_in_compressor: memory.uncompressed_in_compressor,
            swap_used: memory.swap_used,
            compressions: memory.compressions,
            decompressions: memory.decompressions,
            swapins: memory.swapins,
            swapouts: memory.swapouts,
        })
    }
}

/// Called before argument decoding. Keep unrelated commands independent of
/// clock failures.
pub fn entry() -> io::Result<i64> {
    uptime_ns()
}

pub fn measure(start: i64, target: &str, logs: LaunchLogs, regime: Regime) -> io::Result<Sample> {
    let record = Record::default();
    let pressure = PressureLevel::current()
        .map(|p| format!("{p:?}"))
        .unwrap_or_else(|_| "n/d".into());
    let before = HostMemoryObservation::current();
    let (observer, end) = Observer::launch(|| {
        visual::launch(
            target,
            visual::Environment::implied(target)?,
            crate::core::app::policy::Mode::Consumer,
            Window::Measure(&record),
            logs,
            regime,
        )
    })?;
    let after = HostMemoryObservation::current();
    record.finish(start, end, pressure, observer, [before, after])
}

/// Sample after retirement so launching pmset cannot enter the timed path.
pub fn power_mode() -> String {
    crate::platforms::power_source::live_mode().unwrap_or_else(|| "n/d".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_presentation_requires_the_same_worker_and_clean_withdrawal() {
        let broker =
            "startup 7 attach 50\nstartup 7 bind 60\nstartup 7 bound 70\nstartup 7 schedule 80\n";
        let preview = "drawable dropped frame=3\nstartup pid=7 frame=3 received=90 presented=100\npresented=3 time=0.0000001\nbench idle completed\nclose sent\nrevoked\n";
        assert!(parse(8, broker, preview).is_err());
        let animated = preview.replace(
            "bench idle",
            "resize requested=400x600\npresented=4 time=0.1\nbench idle",
        );
        assert!(parse(7, broker, &animated).is_ok());
        for bad in [
            "",
            "revoked\n",
            &preview.replace("time=0.0000001", "time=0"),
            &preview.replace("frame=3", "frame=4"),
            &preview.replace("received=90", "received=101"),
            &preview.replace("revoked", "failed"),
            &preview.replace("bench idle completed\n", ""),
            &preview.replace("completed", "interrupted"),
            &preview.replace("close sent", "close sent\nclose sent"),
            &preview.replace(
                "bench idle completed\nclose sent",
                "close sent\nbench idle completed",
            ),
            &format!("close sent\n{preview}"),
        ] {
            assert!(parse(7, broker, bad).is_err());
        }
        assert!(parse(7, &broker.replace("bind 60", "bind 71"), preview).is_err());
        let record = Record::default();
        record.services.set(20).unwrap();
        record.process.set((30, 40, 7, 1)).unwrap();
        record
            .frames
            .set(parse(7, broker, preview).unwrap())
            .unwrap();
        let (observer, idle) = memory::fixture(7);
        assert!(record.idle.set(Ok(idle)).is_ok());
        let s = record
            .finish(10, 10_000_000_250, String::new(), observer, [None, None])
            .unwrap();
        assert_eq!(s.memory.idle_ns, 10_000_000_000);
        assert_eq!(s.memory.inspection_ns, 50);
        assert_eq!(s.startup_ns, 90);
        assert_eq!(s.intervals_ns[9], 100);
        assert_eq!(s.intervals_ns[..9].iter().sum::<i64>(), 90);
    }
}
