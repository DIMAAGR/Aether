"""AET-244. Use the real observer and encoder with controlled Darwin observations."""
import json
import subprocess
import tempfile
import unittest
from pathlib import Path

from .allocations import FRESH_COUNTER
from .cancel import poll_impl

ROOT = Path(__file__).resolve().parents[2]


def sample_prelude():
    platform = (ROOT / "src/platforms/macos/process/mod.rs").read_text()
    start = platform.index("pub(crate) fn child_usage(")
    observe = platform[start:platform.index("\n}", start) + 2]
    app = (ROOT / "src/core/app/activity/binder_domain/child_sample.rs").read_text()
    encode = app[app.index("use super::*;"):app.index("pub(in crate::core::app::activity) fn activity")]
    encode = encode.replace("use crate::core::contracts::diagnostic_event::ChildEvent;", "")
    program = FRESH_COUNTER + r"""
use std::{io, path::Path, process::ExitStatus, os::unix::process::ExitStatusExt};
static CLOCK: AtomicUsize = AtomicUsize::new(0);
static MODE: AtomicUsize = AtomicUsize::new(0);
// This probe has one thread. No lazy native mutex allocation in the
// simulated sink may be charged to the first record.
thread_local! {
    static DATA: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}
static QUERIES: AtomicUsize = AtomicUsize::new(0);
fn uptime_ns() -> io::Result<usize> { Ok(CLOCK.fetch_add(1, Relaxed)) }
fn append(_: &Path, line: String) -> io::Result<()> {
    assert!(DATA.replace(Some(line)).is_none());
    Ok(())
}
mod libc {
    pub const ESRCH:i32 = 3;
    pub const EIO:i32 = 5;
    #[allow(non_camel_case_types)]
    pub type pid_t=i32;
}
struct Running(Child);
""" + poll_impl() + r"""
impl Running {
    fn reported_code(status: ExitStatus) -> i32 {
        status.code().unwrap_or_else(|| -status.signal().unwrap_or(1))
    }
}
struct Child { probes:usize }
impl Child {
    fn id(&self) -> u32 { 33 }
    fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.probes += 1;
        Ok(match MODE.load(Relaxed) {
            1 => Some(ExitStatus::from_raw(17 << 8)),
            2 | 4 if self.probes >= 2 => Some(ExitStatus::from_raw(15)),
            _ => None
        })
    }
}
mod process {
    use super::*;
    pub struct Usage {
        pub ri_user_time:u64, pub ri_system_time:u64, pub ri_interrupt_wkups:u64,
        pub ri_pkg_idle_wkups:u64, pub ri_pageins:u64, pub ri_wired_size:u64,
        pub ri_resident_size:u64, pub ri_phys_footprint:u64, pub ri_proc_start_abstime:u64,
        pub ri_diskio_bytesread:u64, pub ri_diskio_byteswritten:u64
    }
    pub struct Task {
        pub pti_syscalls_mach:i32, pub pti_syscalls_unix:i32, pub pti_csw:i32, pub pti_faults:i32,
        pub pti_threadnum:i32, pub pti_numrunning:i32
    }
    pub struct ChildUsage {
        pub timebase:[u32;2], pub usage:Usage, pub energy_nj:Option<u64>, pub task:Option<Task>
    }
    fn usage_for(pid:i32, energy:bool) -> io::Result<ChildUsage> {
        assert_eq!(pid,33);
        assert!(energy);
        QUERIES.fetch_add(1,Relaxed);
        if matches!(MODE.load(Relaxed),3|4) {return Err(io::Error::from_raw_os_error(13))}
        let full=MODE.load(Relaxed)==0;
        Ok(ChildUsage {
            timebase:[125,3], energy_nj:full.then_some(12),
            usage:Usage { ri_user_time:1, ri_system_time:2, ri_interrupt_wkups:3, ri_pkg_idle_wkups:4,
                ri_pageins:5, ri_wired_size:6, ri_resident_size:7, ri_phys_footprint:8,
                ri_proc_start_abstime:9, ri_diskio_bytesread:10, ri_diskio_byteswritten:11 },
            task:full.then_some(Task {pti_syscalls_mach:13, pti_syscalls_unix:14, pti_csw:15,
                pti_faults:16, pti_threadnum:17, pti_numrunning:18})
        })
    }
""" + observe + "\n}\nmod sample {\n" + encode + r"""
}
"""
    logs = ROOT / "src/core/constants/logs.rs"
    units = ROOT / "src/core/constants/units/mod.rs"
    return program + f"""
mod core {{
    pub mod constants {{
        #[path="{units}"] pub mod units;
        #[path="{logs}"] pub mod logs;
    }}
}}
"""


def samples():
    # The counter fixture uses its original synthetic label. DCE1 and DCE2
    # independently supply the production vocabulary at this same boundary.
    program = sample_prelude() + r"""
type ChildEvent = &'static str;
fn main() {
    for mode in 0..6 {
        MODE.store(mode, Relaxed);
        let mut child = Running(Child {probes:0});
        CLOCK.store(20, Relaxed);
        QUERIES.store(0, Relaxed);
        FRESH.store(0, Relaxed);
        sample::record(Path::new("."), &mut child, "probe").unwrap();
        let calls = FRESH.load(Relaxed);
        let line = DATA.take().unwrap();
        println!("{} {} {} {}", child.0.probes, QUERIES.load(Relaxed), calls, line);
    }
}
"""
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp) / "sample.rs"
        source.write_text(program)
        binary = source.with_suffix("")
        subprocess.run(["rustc", "--edition=2024", source, "-o", binary], check=True)
        lines = subprocess.check_output([binary], text=True, timeout=5).splitlines()
    base = dict(event="probe", monotonic_ns=20, pid=33, sample_end_ns=21)
    fields = "user_ticks system_ticks interrupt_wakeups idle_wakeups pageins wired_bytes resident_bytes footprint_bytes start_ticks disk_read disk_write energy_nj mach_calls unix_calls switches faults threads running".split()
    full = dict(timebase=[125, 3], **dict(zip(fields, range(1, 19))))
    exited = dict(unavailable="exited", returncode=-15)
    expected = [full, dict(unavailable="exited", returncode=17), exited, dict(errno=13), exited,
                dict(timebase=[125, 3], **dict(zip(fields, range(1, 12))))]
    costs = []
    for line, values in zip(lines, expected, strict=True):
        probes, queries, fresh, encoded = line.split(" ", 3)
        print(line)
        if json.loads(encoded) != base | values:
            raise AssertionError((values, encoded))
        costs.append((int(probes), int(queries), int(fresh)))
    return costs


class Sample(unittest.TestCase):
    def test_live_probes(self):
        costs = samples()
        self.assertEqual([queries for _, queries, _ in costs], [1, 0, 1, 1, 1, 1])
        self.assertEqual([costs[i][0] for i in (0, 5)], [2, 2])

    def test_one_line_allocation(self):
        self.assertEqual([fresh for _, _, fresh in samples()], [1] * 6)
