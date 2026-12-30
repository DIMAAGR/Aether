//! Final checks after worker collection. Check fatal diagnostics even
//! when a change of session allows a partial presentation receipt.
use super::guest::{fatal_kind, java_failure_context, pending_syscall};
use super::*;
use crate::core::constants::logs as log_files;

/// How a direct session without an error ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) enum End {
    Drained,
    /// The app ended its own process with its window on screen. The session
    /// stops the window with it, before the window can record its withdrawal.
    Departed,
    /// The session ended the app because it changed its own components. That
    /// comes at any moment, also before the first picture.
    Changed,
}

#[cfg(test)]
pub(super) fn check_stream(input: impl BufRead, preview: bool) -> io::Result<()> {
    check_ended(input, preview, End::Drained)
}

pub(super) fn check_ended(mut input: impl BufRead, preview: bool, end: End) -> io::Result<()> {
    let mut line = Vec::new();
    let mut last = 0u64;
    let mut revoked = false;
    let mut unseen = false;
    let mut number = 0u64;
    loop {
        line.clear();
        if input
            .by_ref()
            .take(log_files::LINE_LIMIT as u64)
            .read_until(b'\n', &mut line)?
            == 0
        {
            break;
        }
        if line.len() == log_files::LINE_LIMIT || revoked {
            return Err(io::ErrorKind::InvalidData.into());
        }
        number += 1;
        let text = String::from_utf8_lossy(&line);
        if let Some(kind) = fatal_kind(&text) {
            let context = pending_syscall(&text)
                .or_else(|| java_failure_context(&text))
                .map_or_else(String::new, |detail| format!(" · {detail}"));
            return Err(io::Error::other(format!(
                "falha fatal no processo hospedado · linha {number} · {kind}{context}"
            )));
        }
        if !preview {
            continue;
        }
        if end != End::Drained && line.last() != Some(&b'\n') {
            break; // Stopped while it wrote.
        }
        if line.starts_with(b"presented=") {
            let (number, time) = std::str::from_utf8(&line[10..])
                .ok()
                .and_then(|s| s.trim_end().split_once(" time="))
                .ok_or(io::ErrorKind::InvalidData)?;
            last = number
                .parse::<u64>()
                .ok()
                .filter(|&n| n > last && n < 1 << 62)
                .ok_or(io::ErrorKind::InvalidData)?;
            if !time.parse::<f64>().is_ok_and(|t| t.is_finite() && t > 0.) {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
        unseen |= line == b"closed unseen\n";
        revoked = line == b"revoked\n";
    }
    if preview && revoked && unseen && last == 0 {
        // A clean end, and still no proof that the app shows anything.
        return Err(io::Error::other(
            "o app fechou antes de mostrar a primeira imagem",
        ));
    }
    if preview && ((!revoked && end == End::Drained) || (last == 0 && end != End::Changed)) {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(())
}

pub(in super::super) fn check_direct(logs: &Path, end: End) -> io::Result<()> {
    check_workers(
        logs,
        &[log_files::ACTIVITY_STDERR, log_files::PREVIEW_STDERR],
        end,
    )
}

/// The same for a session that has no window.
pub(in super::super) fn check_background(logs: &Path, end: End) -> io::Result<()> {
    check_workers(logs, &[log_files::ACTIVITY_STDERR], end)
}

pub(in super::super) fn check_managed(logs: &Path) -> io::Result<()> {
    check_workers(
        logs,
        &[
            log_files::ACTIVITY_STDERR,
            log_files::PREVIEW_STDERR,
            log_files::MANAGED_STDERR,
        ],
        End::Drained,
    )
}

pub(in super::super) fn check_installation(logs: &Path) -> io::Result<()> {
    check_workers(logs, &[], End::Drained)
}

fn check_workers(logs: &Path, required: &[&str], end: End) -> io::Result<()> {
    let check = |name: &str, preview| {
        let file = worker_stream(logs, name)?;
        check_ended(BufReader::new(file), preview, end)
            .map_err(|e| io::Error::new(e.kind(), format!("{name} · {e}")))
    };
    for name in required {
        check(name, false)?;
    }
    for entry in fs::read_dir(logs)? {
        let name = entry?.file_name();
        let Some(name) = name.to_str() else { continue };
        if name != log_files::PREVIEW_STDOUT
            && !required.contains(&name)
            && (name.ends_with(".stderr") || name.ends_with(".stdout"))
        {
            check(name, false)?;
        }
    }
    if required.contains(&log_files::PREVIEW_STDERR) {
        check(log_files::PREVIEW_STDOUT, true)?;
    }
    Ok(())
}
