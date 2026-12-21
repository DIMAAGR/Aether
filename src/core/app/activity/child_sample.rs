//! Transition-only observations for children owned by the hosted supervisor.
use super::*;
pub(super) fn record(logs: &Path, child: &mut Running, event: &str) -> io::Result<()> {
    let start = uptime_ns()?;
    let sample = process::child_usage(&mut child.0, true);
    let counters = if let Some(status) = child.0.try_wait()? {
        let code = status
            .code()
            .unwrap_or_else(|| -status.signal().unwrap_or(1));
        format!(r#""unavailable":"exited","returncode":{code}"#)
    } else {
        match sample {
            Ok(sample) => {
                let u = sample.usage;
                let mut values = format!(
                    r#""timebase":{:?},"user_ticks":{},"system_ticks":{},"idle_wakeups":{},"interrupt_wakeups":{},"pageins":{},"wired_bytes":{},"resident_bytes":{},"footprint_bytes":{},"start_ticks":{},"disk_read":{},"disk_write":{}"#,
                    sample.timebase,
                    u.ri_user_time,
                    u.ri_system_time,
                    u.ri_pkg_idle_wkups,
                    u.ri_interrupt_wkups,
                    u.ri_pageins,
                    u.ri_wired_size,
                    u.ri_resident_size,
                    u.ri_phys_footprint,
                    u.ri_proc_start_abstime,
                    u.ri_diskio_bytesread,
                    u.ri_diskio_byteswritten
                );
                if let Some(energy_nj) = sample.energy_nj {
                    values += &format!(r#","energy_nj":{energy_nj}"#);
                }
                if let Some(t) = sample.task {
                    values += &format!(
                        r#","mach_calls":{},"unix_calls":{},"switches":{},"faults":{},"threads":{},"running":{}"#,
                        t.pti_syscalls_mach,
                        t.pti_syscalls_unix,
                        t.pti_csw,
                        t.pti_faults,
                        t.pti_threadnum,
                        t.pti_numrunning
                    );
                }
                values
            }
            Err(e) => format!(r#""errno":{}"#, e.raw_os_error().unwrap_or(libc::EIO)),
        }
    };
    // Only fixed phase strings and numeric measurements enter this JSON.
    // One O_APPEND write shares the stream with the remaining observers.
    let line = format!(
        r#"{{"event":"{event}","monotonic_ns":{start},"pid":{},{counters},"sample_end_ns":{}}}"#,
        child.0.id(),
        uptime_ns()?
    );
    append(logs, line)
}

pub(in crate::core::app::activity) fn activity(
    logs: &Path,
    event: &'static str,
    pid: u32,
) -> io::Result<()> {
    append(
        logs,
        format!(
            r#"{{"event":"activity.{event}","monotonic_ns":{},"pid":{pid}}}"#,
            uptime_ns()?
        ),
    )
}

pub(in crate::core::app::activity) fn mark(logs: &Path, event: &'static str) -> io::Result<()> {
    append(
        logs,
        format!(r#"{{"event":"{event}","monotonic_ns":{}}}"#, uptime_ns()?),
    )
}

fn append(logs: &Path, mut line: String) -> io::Result<()> {
    line.push('\n');
    let mut trace = File::options()
        .append(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(logs.join("activation.jsonl"))?;
    if !trace.metadata()?.is_file() || trace.write(line.as_bytes())? != line.len() {
        return Err(io::ErrorKind::WriteZero.into());
    }
    Ok(())
}
