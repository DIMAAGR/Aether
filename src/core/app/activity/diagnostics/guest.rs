//! Live detection and redacted summaries of failures in the guest.
use crate::core::constants::logs as log_files;
use crate::core::constants::environment as env_keys;
use super::*;

pub(super) fn fatal_kind(line: &str) -> Option<&'static str> {
    let mut fields = line.split_ascii_whitespace();
    let android_fatal = fields
        .next()
        .is_some_and(|date| date.as_bytes().get(2) == Some(&b'-'))
        && fields.next().is_some_and(|time| time.contains(':'))
        && (0..2).all(|_| fields.next().is_some_and(|id| id.parse::<u32>().is_ok()))
        && fields.next() == Some("F");
    if android_fatal {
        return Some("log fatal Android");
    }
    for (prefix, category) in [
        ("linux: SIGABRT thread=", "SIGABRT"),
        ("linux: syscall pendente ", "syscall pendente"),
        ("Exception in thread \"", "exceção Java não capturada"),
    ] {
        if line.starts_with(prefix) {
            return Some(category);
        }
    }
    for (marker, category) in [
        ("fora do perfil", "operação fora do perfil"),
        ("JNI DETECTED ERROR", "JNI fatal"),
        ("JNI FATAL", "JNI fatal"),
        ("Runtime aborting", "aborto do runtime"),
        ("FATAL EXCEPTION", "exceção fatal Java"),
        ("Fatal signal ", "sinal fatal"),
    ] {
        if line.contains(marker) {
            return Some(category);
        }
    }
    None
}

/// `RuntimeInit.KillApplicationHandler` ends the process on the first
/// uncaught exception of any thread. The hosted entry point has no such
/// handler, so the process can outlive its main thread. The supervisor
/// follows the worker log and applies the same rule.
pub(in super::super) struct GuestLog {
    file: File,
    line: Vec<u8>,
    failure: Option<String>,
}

impl GuestLog {
    pub(in super::super) const UNCAUGHT: &str = "exceção Java não capturada";

    pub(in super::super) fn open(logs: &Path) -> io::Result<Self> {
        let file = worker_stream(logs, log_files::ACTIVITY_STDERR)?;
        Ok(Self {
            file,
            line: Vec::new(),
            failure: None,
        })
    }

    pub(in super::super) fn file(&self) -> &File {
        &self.file
    }

    /// Give the presenter its queue back even if the worker keeps writing.
    /// On disconnect this can be the last call, so include every byte already
    /// published at entry. An incomplete line waits for the next notification.
    pub(in super::super) fn read(&mut self) -> io::Result<Option<&str>> {
        use std::io::Seek;

        // Quiet turns reach EOF without querying the file. Count successful
        // reads rather than full buffers: a busy writer can append one byte
        // at a time. Four reads cover up to 64 KiB before taking a snapshot.
        const SNAPSHOT_AFTER: u64 = 4;
        let mut buffer = [0; 16 * crate::core::constants::units::KIB as usize];
        let mut input = (&mut self.file).take(u64::MAX);
        let mut reads = 0;
        loop {
            let count = match input.read(&mut buffer) {
                Ok(0) => return Ok(self.failure.as_deref()),
                Ok(count) => count,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };
            reads += 1;
            if reads == SNAPSHOT_AFTER {
                // The queue follows this descriptor's offset. Bound the
                // remaining reads once, leaving later appends readable.
                let file = input.get_mut();
                let position = file.stream_position()?;
                let end = file.metadata()?.len();
                input.set_limit(end.saturating_sub(position));
            }
            if self.failure.is_some() {
                continue;
            }
            for part in buffer[..count].split_inclusive(|&byte| byte == b'\n') {
                // Only the start of a line matters. Never grow with a long one.
                let room = 4096usize.saturating_sub(self.line.len());
                self.line.extend_from_slice(&part[..part.len().min(room)]);
                if part.last() != Some(&b'\n') {
                    continue;
                }
                if self.line.starts_with(b"Exception in thread \"") {
                    let line = String::from_utf8_lossy(&self.line);
                    let detail = java_failure_context(line.trim_end())
                        .map_or_else(String::new, |detail| format!(" · {detail}"));
                    self.failure = Some(format!("{}{detail}", Self::UNCAUGHT));
                    // A single read may contain several exceptions. Keep
                    // the same first one as the final receipt and drain
                    // subsequent bytes without parsing a second failure.
                    self.line.clear();
                    break;
                }
                self.line.clear();
            }
        }
    }
}

// Only expose the class of an uncaught exception and a known framework
// priority refusal. Arbitrary application messages need the original log.
pub(super) fn java_failure_context(line: &str) -> Option<String> {
    let tail = line.strip_prefix("Exception in thread \"")?;
    let (thread, error) = tail.split_once("\" ")?;
    let name = |value: &str| {
        !value.is_empty()
            && value.len() <= 128
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._$-".contains(&b))
    };
    let (class, message) = error.split_once(": ").unwrap_or((error.trim(), ""));
    if !name(class) {
        return None;
    }
    let mut description = if name(thread) {
        format!("{class} em {thread}")
    } else {
        class.to_owned()
    };
    if class == "java.lang.SecurityException"
        && let Some(tid) = message
            .strip_prefix("No permission to set the priority of ")
            .and_then(|value| value.trim().parse::<u32>().ok())
    {
        description.push_str(&format!(" (prioridade recusada, TID {tid})"));
    }
    Some(description)
}

// The worker prints six raw registers, including pointers. Only decode the
// syscall number and known non-pointer fields. Never echo the guest's text.
pub(super) fn pending_syscall(line: &str) -> Option<String> {
    let body = line.strip_prefix("linux: syscall pendente nr=")?;
    let (call, reason) = body.split_once(": ")?;
    let (nr, args) = call.split_once(" args=").unwrap_or((call, ""));
    let nr = nr.parse::<u32>().ok()?;
    let mut detail = match nr {
        56 => "openat (56)".to_owned(),
        220 => "clone (220)".to_owned(),
        _ => format!("nr={nr}"),
    };
    if nr == 56 && reason.trim_end() == "openat: flags fora do perfil" {
        detail.push_str(" · flags fora do perfil");
        if let Some(args) = args.strip_prefix('[').and_then(|s| s.strip_suffix(']'))
            && let Some(raw) = args.split(", ").nth(2)
            && let Ok(flags) = u32::from_str_radix(raw, 16)
        {
            detail.push_str(&format!(" ({flags:#x})"));
        }
    }
    Some(detail)
}

// Apply the same allowlist to the headless exception and every nested
// cause. Never include the arbitrary message after the class name.
fn trace_class(line: &str) -> Option<&str> {
    let class = line.split(':').next()?;
    (!class.is_empty()
        && class.len() <= 192
        && class
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._$".contains(&b)))
    .then_some(class)
}

// Report only the first failure in the current worker. Messages may contain
// user data. Preserve exception types and Java frames, not arbitrary log text.
pub(super) fn stack_trace(input: impl BufRead) -> io::Result<Vec<String>> {
    let mut lines = input.take(log_files::GUEST_READ_LIMIT);
    let mut trace = Vec::new();
    let mut raw = Vec::new();
    let mut frames = 0;
    let mut headless = false;
    while trace.len() < 64 {
        raw.clear();
        let n = lines
            .by_ref()
            .take(log_files::LINE_LIMIT as u64)
            .read_until(b'\n', &mut raw)?;
        if n == 0 || n >= log_files::LINE_LIMIT {
            break;
        }
        let text = String::from_utf8_lossy(&raw);
        let line = text.trim();
        if trace.is_empty() {
            if let Some(kind) = fatal_kind(line) {
                if let Some(detail) = pending_syscall(line) {
                    trace.push(format!("{kind} · {detail}"));
                    break;
                }
                trace.push(java_failure_context(line).unwrap_or_else(|| kind.to_string()));
            }
        } else if frames == 0 && trace.len() == 1 && line.starts_with("Process: ") {
            // `KillApplicationHandler` names the process and only then the
            // exception.
            headless = true;
        } else if std::mem::take(&mut headless) && !line.starts_with("at ") {
            let Some(class) = trace_class(line) else {
                break;
            };
            trace.push(format!("  {class}"));
        } else if let Some(cause) = line.strip_prefix("Caused by: ") {
            if !raw.ends_with(b"\n") && !cause.contains(':') {
                break;
            }
            let Some(class) = trace_class(cause) else {
                break;
            };
            trace.push(format!("Caused by: {class}"));
            frames = 0;
        } else if line.starts_with("at ") && line.ends_with(')') && line.contains('(') {
            if frames < 16
                && line.len() <= 384
                && line
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b" ._$():<>-".contains(&b))
            {
                trace.push(format!("  {line}"));
            }
            frames += 1;
        } else if !(line.starts_with("... ") && line.ends_with(" more")) {
            break;
        }
    }
    Ok(trace)
}

fn worker_trace(logs: &Path) -> io::Result<Vec<String>> {
    stack_trace(BufReader::new(GuestLog::open(logs)?.file))
}

// Only correlate a nested cause with the same uncaught exception. A worker
// log may also contain unrelated failures during teardown.
pub(in super::super) fn benchmark_failure(logs: &Path, failure: io::Error) -> io::Error {
    let summary = failure.to_string();
    if let Some((_, detail)) = summary.split_once(GuestLog::UNCAUGHT)
        && let Ok(trace) = worker_trace(logs)
        && let Some(first) = trace.first()
        && detail.strip_prefix(" · ") == Some(first.as_str())
        && let Some(cause) = trace
            .iter()
            .rev()
            .find_map(|s| s.strip_prefix("Caused by: "))
    {
        return io::Error::new(
            failure.kind(),
            format!("{summary} · causa observada: {cause}"),
        );
    }
    failure
}

pub(in super::super) fn report_stack(logs: &Path, package: &str) -> io::Result<()> {
    if std::env::var(env_keys::LAUNCHER_CONTROL).as_deref() != Ok("1")
        || std::env::var(env_keys::LAUNCHER_PACKAGE).as_deref() != Ok(package)
    {
        return Ok(());
    }
    let trace = worker_trace(logs)?;
    let mut output = io::stdout().lock();
    for line in trace {
        writeln!(output, "AETHER_STACK {line}")?;
    }
    output.flush()
}
