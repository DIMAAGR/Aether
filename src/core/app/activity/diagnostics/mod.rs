//! Only publish selected diagnostics once the session has joined its workers.
use super::*;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::OpenOptionsExt;

mod guest;
mod receipt;
mod retention;

use guest::fatal_kind;
pub(super) use guest::{GuestLog, benchmark_failure, report_stack};
pub(super) use receipt::{End, check_background, check_direct, check_installation, check_managed};
pub(super) use retention::{Rotation, Scratch};
#[cfg(test)]
use guest::stack_trace;
#[cfg(test)]
use receipt::{check_ended, check_stream};
#[cfg(test)]
use std::os::unix::fs::DirBuilderExt;

/// Live monitoring and final receipt checks need independent offsets but
/// must enforce the same file policy. Opening a FIFO must never block the
/// supervisor before it can reject a non-regular stream.
fn worker_stream(logs: &Path, name: &str) -> io::Result<File> {
    checked_stream(logs, name).map(|(file, _)| file)
}

// Callers pass fixed worker names or one DirEntry::file_name component.
// Keep the metadata of the validated descriptor for retention's tail offset.
fn checked_stream(logs: &Path, name: impl AsRef<Path>) -> io::Result<(File, fs::Metadata)> {
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(logs.join(name))?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok((file, metadata))
}

fn category(line: &str) -> Option<&'static str> {
    if fatal_kind(line).is_some() {
        return Some("err");
    }
    if line.starts_with("policy ") || line.starts_with("avc:") {
        return Some("policy");
    }
    let mut fields = line.split_ascii_whitespace();
    let date = fields.next()?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if date.len() == 5
        && date
            .split_once('-')
            .is_some_and(|(m, d)| m.len() == 2 && digits(m) && digits(d))
        && fields
            .next()
            .is_some_and(|s| s.bytes().all(|b| b.is_ascii_digit() || b":.".contains(&b)))
        && fields.next().is_some_and(digits)
        && fields.next().is_some_and(digits)
    {
        return match fields.next()? {
            "E" | "F" => Some("err"),
            "W" => Some("warn"),
            _ => None,
        };
    }
    let severity = |word: &str| match word
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .next()?
        .to_ascii_lowercase()
        .as_str()
    {
        "error" | "erro" | "fatal" | "panic" => Some("err"),
        "warning" | "warn" => Some("warn"),
        _ => None,
    };
    fields.next().and_then(severity).or_else(|| severity(date))
}

// Mirror the fatal classes from tests/support/batch.py for the private
// child streams. A normal supervisor exit cannot certify an aborted worker.
#[cfg(test)]
fn fatal(line: &[u8]) -> bool {
    fatal_kind(&String::from_utf8_lossy(line)).is_some()
}

#[test]
fn guest_log_reports_only_a_complete_uncaught_exception() -> io::Result<()> {
    use crate::platforms::process;
    let mut id = [0; 16];
    process::entropy(&mut id)?;
    let dest = std::env::temp_dir().join(format!("logs-{:x}", u128::from_ne_bytes(id)));
    let (scratch, _host) = Scratch::new(&dest)?;
    std::fs::create_dir(&scratch.work)?;
    let mut output = File::create(scratch.work.join("activity-probe.stderr"))?;
    let mut log = GuestLog::open(&scratch.work)?;
    assert_eq!(log.read()?, None);
    output.write_all(b"java.lang.Exception: handled\n\tat a.B.c(B.java:1)\n")?;
    output.write_all(b"W app: Exception in thread \"x\" quoted by the app\n")?;
    output.write_all(&[b'x'; 40_000])?;
    output.write_all(b"\nException in thread \"main\" java.lang.Ille")?;
    assert_eq!(log.read()?, None);
    output.write_all(b"galStateException: private\n\tat a.B.c(B.java:2)\n")?;
    let expected = "exceção Java não capturada · java.lang.IllegalStateException em main";
    assert_eq!(log.read()?, Some(expected));
    // The first failure stays the reported one.
    output.write_all(b"Exception in thread \"late\" java.lang.Error\n")?;
    assert_eq!(log.read()?, Some(expected));
    Ok(())
}

#[test]
fn benchmark_retains_only_the_matching_nested_cause() -> io::Result<()> {
    let mut id = [0; 16];
    crate::platforms::process::entropy(&mut id)?;
    let dest = std::env::temp_dir().join(format!("logs-{:x}", u128::from_ne_bytes(id)));
    let (scratch, _host) = Scratch::new(&dest)?;
    std::fs::create_dir(&scratch.work)?;
    let path = scratch.work.join("activity-probe.stderr");
    let summary = format!(
        "{} · java.lang.reflect.InvocationTargetException em main",
        GuestLog::UNCAUGHT
    );
    let report = || benchmark_failure(&scratch.work, io::Error::other(summary.clone())).to_string();
    assert_eq!(report(), summary);
    let first = "Exception in thread \"main\" java.lang.reflect.InvocationTargetException\n";
    for tail in [
        "",
        "Caused by: java.lang.Trunc",
        "Caused by: private text\n",
    ] {
        fs::write(&path, format!("{first}{tail}"))?;
        assert_eq!(report(), summary);
    }
    let causes = "Caused by: java.lang.RuntimeException: private\n\tat a.b.C.m(C.java:1)\nCaused by: java.lang.SecurityException: private\nException in thread \"late\" java.lang.Error\nCaused by: other.Error\n";
    fs::write(&path, format!("{first}{causes}"))?;
    assert_eq!(
        report(),
        format!("{summary} · causa observada: java.lang.SecurityException")
    );
    fs::write(&path, format!("{}{causes}", first.replace("main", "other")))?;
    assert_eq!(report(), summary);
    Ok(())
}

#[test]
fn crash_report_identifies_pending_syscalls_without_registers() {
    for (body, expected) in [
        (
            "nr=56 args=[ffffff9c, 71b00ab270, 80800, 0, 1648134b0, 4]: openat: flags fora do perfil",
            "syscall pendente · openat (56) · flags fora do perfil (0x80800)",
        ),
        ("nr=220: private", "syscall pendente · clone (220)"),
        (
            "nr=999 args=[abcdef]: /private/file",
            "syscall pendente · nr=999",
        ),
        ("nr=bad: private", "syscall pendente"),
    ] {
        let log = format!("linux: syscall pendente {body}\nlinux: SIGABRT thread=7\n");
        assert!(fatal(log.as_bytes()));
        assert_eq!(stack_trace(log.as_bytes()).unwrap(), [expected]);
        let error = check_stream(log.as_bytes(), false).unwrap_err();
        assert!(error.to_string().ends_with(expected));
    }
}

#[test]
fn crash_report_preserves_frames_and_causes_but_not_private_messages() {
    let input = b"normal\nException in thread \"main\" java.lang.RuntimeException: private text\n\tat a.b.Main.onCreate(Main.java:9)\nCaused by: java.lang.IllegalArgumentException: private URI\n\tat a.b.Task.run(Unknown Source:4)\nother private log\n";
    let trace = stack_trace(&input[..]).unwrap();
    assert_eq!(
        trace,
        [
            "java.lang.RuntimeException em main",
            "  at a.b.Main.onCreate(Main.java:9)",
            "Caused by: java.lang.IllegalArgumentException",
            "  at a.b.Task.run(Unknown Source:4)"
        ]
    );
    assert!(stack_trace(&b"nonfatal\n"[..]).unwrap().is_empty());
    let killed = b"12-23 23:21:28.586 1 1 E AndroidRuntime: FATAL EXCEPTION: main\nProcess: dev.app, PID: 1\njava.lang.IllegalStateException: private words\n\tat dev.app.Main.run(Main.java:7)\n";
    let trace = stack_trace(&killed[..]).unwrap();
    assert_eq!(
        trace[1..],
        [
            "  java.lang.IllegalStateException",
            "  at dev.app.Main.run(Main.java:7)"
        ]
    );
}

#[cfg(test)]
#[test]
fn first_fatal_diagnostic_keeps_the_category_without_copying_app_messages() {
    let priority = b"startup\nException in thread \"queued-work-looper\" java.lang.SecurityException: No permission to set the priority of 11\n";
    let error = check_stream(&priority[..], false).unwrap_err().to_string();
    assert!(error.contains("linha 2"));
    assert!(error.contains("java.lang.SecurityException em queued-work-looper"));
    assert!(error.contains("prioridade recusada, TID 11"));
    let arbitrary =
        b"Exception in thread \"main\" java.lang.IllegalStateException: local private message\n";
    let error = check_stream(&arbitrary[..], false).unwrap_err().to_string();
    assert!(error.contains("java.lang.IllegalStateException"));
    assert!(!error.contains("local private message"));
}

#[cfg(test)]
#[test]
fn direct_receipts_require_order_and_terminal_revocation() {
    let departed = |text: &str| check_ended(text.as_bytes(), true, End::Departed);
    assert!(departed("presented=1 time=2.5\npresented=2 ti").is_ok());
    assert!(departed("presented=1 time=2.5\nrevoked\n").is_ok());
    assert!(departed("panel receipt=1\n").is_err());
    assert!(departed("presented=2 time=2.5\npresented=1 time=3\n").is_err());
    let fatal = "presented=1 time=2.5\nException in thread \"main\" java.lang.Error: x\n";
    assert!(departed(fatal).is_err());
    let changed = |text: &str| check_ended(text.as_bytes(), true, End::Changed);
    assert!(changed("renderer_prepare_ms=106.5\n").is_ok());
    assert!(changed(fatal).is_err());
    let check = |text: &str| check_stream(text.as_bytes(), true);
    assert!(check("presented=1 time=2.5\npanel receipt=1\npresented=4 time=3\nrevoked\n").is_ok());
    let unseen = check("closed unseen\nrevoked\n").unwrap_err();
    assert!(unseen.to_string().contains("antes de mostrar"));
    for bad in [
        "closed unseen\n",
        "revoked\n",
        "presented=2 time=1\n",
        "presented=2 time=1\npresented=2 time=3\nrevoked\n",
        "presented=2 time=NaN\nrevoked\n",
        "presented=1 time=1\nrevoked\nlate\n",
    ] {
        assert!(check(bad).is_err());
    }
}

#[cfg(test)]
#[test]
fn fatal_child_output_survives_a_clean_exit() {
    for fatal in [
        "linux: SIGABRT thread=x",
        "12-20 12:12:12.123  1  2 F tag",
        "JNI DETECTED ERROR",
        "Exception in thread \"a\"",
        "FATAL EXCEPTION",
        "Runtime aborting",
        "Fatal signal 6",
    ] {
        assert!(check_stream(fatal.as_bytes(), false).is_err());
        assert_eq!(category(fatal), Some("err"));
    }
    assert!(check_stream(&b"12-20 12:12:12.123  1  2 I tag\n"[..], false).is_ok());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cleans_readonly_projection_without_following_links() -> io::Result<()> {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let dest = std::env::temp_dir().join(format!("outside-{:x}", u128::from_ne_bytes(id)));
        fs::DirBuilder::new().mode(0o500).create(&dest)?;
        let scratch = Scratch::create(&dest, &mut Command::new("unused"))?;
        fs::create_dir(&scratch.work)?;
        symlink(&dest, scratch.work.join("outside"))?;
        fs::write(scratch.work.join("projection"), b"data")?;
        fs::set_permissions(&scratch.work, fs::Permissions::from_mode(0o500))?;
        drop(scratch);
        assert!(!dest.with_extension("scratch").exists());
        assert_eq!(dest.metadata()?.mode() & 0o777, 0o500);
        fs::remove_dir(dest)
    }

    #[test]
    fn categories() {
        for (level, expected) in [
            ("E", Some("err")),
            ("F", Some("err")),
            ("W", Some("warn")),
            ("I", None),
        ] {
            assert_eq!(
                category(&format!(
                    "12-16 09:00:00.012  1392   14 {level} Runtime: error warning"
                )),
                expected
            );
        }
        assert_eq!(category("policy av: caller target"), Some("policy"));
        assert_eq!(category("no failures"), None);
        assert_eq!(category("host FATAL: failed"), Some("err"));
    }

    #[test]
    fn benchmark_requires_worker_logs_even_without_retention() -> io::Result<()> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let dest = std::env::temp_dir().join(format!("logs-{:x}", u128::from_ne_bytes(id)));
        let (scratch, _host) = Scratch::new(&dest)?;
        let logs = &scratch.work;
        fs::create_dir(logs)?;
        fs::write(logs.join("preview.stdout"), "presented=1 time=1\nrevoked\n")?;
        assert!(check_direct(logs, End::Drained).is_err());
        fs::write(logs.join("activity-probe.stderr"), "")?;
        assert!(check_direct(logs, End::Drained).is_err());
        fs::write(logs.join("preview.stderr"), "")?;
        check_direct(logs, End::Drained)?;
        assert!(check_managed(logs).is_err());
        fs::write(logs.join("managed.stderr"), "ready\n")?;
        check_managed(logs)?;
        fs::write(
            logs.join("managed.stderr"),
            "Exception in thread \"worker\" failure\n",
        )?;
        assert!(check_managed(logs).is_err());
        scratch.finish(
            &dest,
            LaunchLogs::TerminalOnly {
                err: true,
                warn: false,
                policy: false,
            },
            false,
        )?;
        drop(scratch);
        assert!(!dest.exists() && !dest.with_extension("scratch").exists());
        Ok(())
    }

    #[test]
    fn failure_and_off() -> io::Result<()> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let dest = std::env::temp_dir().join(format!("logs-{:x}", u128::from_ne_bytes(id)));
        let scratch = Scratch::create(&dest, &mut Command::new("unused"))?;
        fs::create_dir(&scratch.work)?;
        fs::write(
            scratch.work.join("preview.stdout"),
            "presentation failed or revoked at 92\n",
        )?;
        fs::write(scratch.root.join("host.stderr"), "aether run: failed\n")?;
        scratch.finish(&dest, LaunchLogs::Off, false)?;
        assert!(!dest.exists());
        scratch.finish(
            &dest,
            LaunchLogs::Only {
                err: true,
                warn: false,
                policy: false,
            },
            false,
        )?;
        assert_eq!(
            fs::read_to_string(dest.join("filtered.log"))?,
            "[err] supervisor aether run: failed (presentation failed or revoked at 92)\n"
        );
        fs::remove_dir_all(dest)
    }

    #[test]
    fn a_revocation_under_a_locked_screen_says_so() -> io::Result<()> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let dest = std::env::temp_dir().join(format!("logs-{:x}", u128::from_ne_bytes(id)));
        let scratch = Scratch::create(&dest, &mut Command::new("unused"))?;
        fs::create_dir(&scratch.work)?;
        fs::write(
            scratch.work.join("preview.stdout"),
            "screen_locked=1\npresentation failed or revoked at 608\n",
        )?;
        fs::write(scratch.root.join("host.stderr"), "aether run: failed\n")?;
        let only = LaunchLogs::Only {
            err: true,
            warn: false,
            policy: false,
        };
        scratch.finish(&dest, only, false)?;
        assert_eq!(
            fs::read_to_string(dest.join("filtered.log"))?,
            "[err] supervisor aether run: failed (presentation failed or revoked at 608) \
             (macOS screen locked)\n"
        );
        fs::remove_dir_all(dest)
    }

    #[test]
    fn terminal_diagnostics_leave_no_session_or_filtered_log() -> io::Result<()> {
        for mode in [
            LaunchLogs::Terminal,
            LaunchLogs::TerminalOnly {
                err: true,
                warn: false,
                policy: false,
            },
        ] {
            for success in [true, false] {
                let mut id = [0; 16];
                process::entropy(&mut id)?;
                let dest = std::env::temp_dir().join(format!("logs-{:x}", u128::from_ne_bytes(id)));
                let (scratch, host) = Scratch::new(&dest)?;
                drop(host);
                fs::create_dir(&scratch.work)?;
                fs::write(
                    scratch.work.join("worker.stderr"),
                    "error: bad\nwarning: test\n",
                )?;
                scratch.finish(&dest, mode, success)?;
                drop(scratch);
                assert!(!dest.try_exists()?);
                assert!(!dest.with_extension("scratch").try_exists()?);
            }
        }
        Ok(())
    }

    #[test]
    fn retention() -> io::Result<()> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let dest = std::env::temp_dir().join(format!("logs-{:x}", u128::from_ne_bytes(id)));
        let mut command = Command::new("unused");
        let scratch = Scratch::create(&dest, &mut command)?;
        drop(command);
        fs::create_dir(&scratch.work)?;
        fs::write(
            scratch.work.join("worker.stderr"),
            "error: bad\nwarning: notice\npolicy av: check\n",
        )?;
        scratch.finish(
            &dest,
            LaunchLogs::Only {
                err: true,
                warn: false,
                policy: false,
            },
            true,
        )?;
        assert_eq!(
            fs::read_to_string(dest.join("filtered.log"))?,
            "[err] worker error: bad\n"
        );
        assert_eq!(dest.metadata()?.mode() & 0o777, 0o700);
        drop(scratch);
        assert!(!dest.with_extension("scratch").exists());
        fs::remove_dir_all(dest)
    }
}
