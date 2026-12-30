//! Transition-only observations for children owned by the hosted supervisor.
use super::*;
use crate::core::constants::logs as log_files;
use crate::core::contracts::diagnostic_event::ChildEvent;
use std::fmt::Write as _;

pub(super) fn record(logs: &Path, child: &mut Running, event: ChildEvent) -> io::Result<()> {
    let start = uptime_ns()?;
    let sample = process::child_usage(&mut child.0, true);
    // Append one complete numeric snapshot. 512 is a starting capacity
    // for the usual record, never a truncation limit for large counters.
    // The formatters below write only to String, which cannot reject text.
    let mut line = String::with_capacity(512);
    write!(
        line,
        r#"{{"event":"{event}","monotonic_ns":{start},"pid":{},"#,
        child.0.id()
    )
    .unwrap();
    // child_usage already observed the live child on both sides of the
    // Darwin queries. Only a failure needs to distinguish exit from errno.
    match sample {
        Ok(sample) => {
            let u = sample.usage;
            write!(
                line,
                concat!(
                    r#""timebase":{:?},"user_ticks":{},"system_ticks":{},"#,
                    r#""idle_wakeups":{},"interrupt_wakeups":{},"pageins":{},"#,
                    r#""wired_bytes":{},"resident_bytes":{},"footprint_bytes":{},"#,
                    r#""start_ticks":{},"disk_read":{},"disk_write":{}"#
                ),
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
            )
            .unwrap();
            if let Some(energy_nj) = sample.energy_nj {
                write!(line, r#","energy_nj":{energy_nj}"#).unwrap();
            }
            if let Some(t) = sample.task {
                write!(
                    line,
                    concat!(
                        r#","mach_calls":{},"unix_calls":{},"switches":{},"#,
                        r#""faults":{},"threads":{},"running":{}"#
                    ),
                    t.pti_syscalls_mach,
                    t.pti_syscalls_unix,
                    t.pti_csw,
                    t.pti_faults,
                    t.pti_threadnum,
                    t.pti_numrunning
                )
                .unwrap();
            }
        }
        Err(error) => {
            if let Some(status) = child.0.try_wait()? {
                let code = Running::reported_code(status);
                write!(line, r#""unavailable":"exited","returncode":{code}"#).unwrap();
            } else {
                let errno = error.raw_os_error().unwrap_or(libc::EIO);
                write!(line, r#""errno":{errno}"#).unwrap();
            }
        }
    }
    write!(line, r#","sample_end_ns":{}}}"#, uptime_ns()?).unwrap();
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
        .open(logs.join(log_files::ACTIVATION))?;
    if !trace.metadata()?.is_file() || trace.write(line.as_bytes())? != line.len() {
        return Err(io::ErrorKind::WriteZero.into());
    }
    Ok(())
}
