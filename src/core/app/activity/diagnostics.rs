//! Only publish selected diagnostics once the session has joined its workers.
use super::*;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;

pub(super) struct Scratch {
    root: PathBuf,
    // Whoever finds the directory unlocked may delete it.
    _owner: Option<private_files::Held>,
    pub(super) work: PathBuf,
}

// Android projections include read-only APEX directories. Only prepare
// directories in this session after worker teardown. Never change a file
// (which may be shared with the store), or follow a link outside the tree.
fn prepare_removal(dir: &File, owner: &fs::Metadata) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let meta = dir.metadata()?;
    if meta.dev() != owner.dev() || meta.uid() != owner.uid() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    if meta.mode() & 0o700 != 0o700 {
        dir.set_permissions(fs::Permissions::from_mode(0o700))?;
    }
    for (name, directory) in private_files::entries(dir)? {
        if directory {
            prepare_removal(&private_files::open_directory(dir, &name)?, owner)?;
        }
    }
    Ok(())
}

impl Scratch {
    fn cleanup(&self) -> io::Result<()> {
        match fs::remove_dir_all(&self.root) {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                let dir = File::options()
                    .read(true)
                    .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
                    .open(&self.root)?;
                prepare_removal(&dir, &dir.metadata()?)?;
                fs::remove_dir_all(&self.root)
            }
            result => result,
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = self.cleanup() {
            eprintln!("aether: limpeza de diagnóstico: {error}");
        }
    }
}

/// Applies the limit of kept sessions when one with full logs ends, in the
/// checkout. The laboratory owns the rule, and an installed build keeps none.
pub(super) struct Rotation(pub(super) bool);

impl Drop for Rotation {
    fn drop(&mut self) {
        if !self.0 || cfg!(any(test, feature = "bundled-runtime")) {
            return;
        }
        let tool = crate::platforms::runtime::root().join("tests/support/suite_store.py");
        if !tool.is_file() {
            return;
        }
        let result = Command::new("/usr/bin/python3")
            .args(["-I", "-B"])
            .arg(tool)
            .arg("--sessions")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status();
        if !result.as_ref().is_ok_and(|status| status.success()) {
            eprintln!("aether: rotação de sessões pendente: {result:?}");
        }
    }
}

fn category(line: &str) -> Option<&'static str> {
    if fatal(line.as_bytes()) {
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

fn tail(path: &Path) -> String {
    let mut data = Vec::new();
    let Ok(mut file) = File::open(path) else {
        return String::new();
    };
    let start = file.metadata().map_or(0, |m| m.len().saturating_sub(512));
    if file.seek(SeekFrom::Start(start)).is_err() || file.take(512).read_to_end(&mut data).is_err()
    {
        return String::new();
    }
    String::from_utf8_lossy(&data).into_owned()
}

fn printable(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() && (!c.is_whitespace() || *c==' ')
        && !matches!(*c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')).collect()
}

impl Scratch {
    pub(super) fn create(dest: &Path, command: &mut Command) -> io::Result<Self> {
        let (scratch, stderr) = Self::new(dest)?;
        command.stderr(stderr);
        Ok(scratch)
    }

    pub(super) fn new(dest: &Path) -> io::Result<(Self, File)> {
        let root = dest.with_extension("scratch");
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let mut scratch = Self {
            work: root.join("session"),
            root,
            _owner: None,
        };
        let directory = File::options()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(&scratch.root)?;
        scratch._owner = Some(private_files::Held::exclusive(directory)?);
        let stderr = File::options()
            .append(true)
            .create_new(true)
            .mode(0o600)
            .open(scratch.root.join("host.stderr"))?;
        Ok((scratch, stderr))
    }

    pub(super) fn host_log(&self) -> io::Result<File> {
        File::options()
            .append(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(self.root.join("host.stderr"))
    }

    pub(super) fn finish(&self, dest: &Path, mode: LaunchLogs, success: bool) -> io::Result<()> {
        let host = self.root.join("host.stderr");
        let mut reason = String::new();
        if !success {
            reason = printable(tail(&host).lines().last().unwrap_or("session failed"));
            let prefix = "presentation failed or revoked at ";
            let preview = tail(&self.work.join("preview.stdout"));
            if let Some((_, suffix)) = preview.rsplit_once(prefix) {
                let id: String = suffix.chars().take_while(char::is_ascii_digit).collect();
                if !id.is_empty() {
                    reason.push_str(&format!(" ({prefix}{id})"));
                }
            }
            if preview.lines().any(|line| line == "screen_locked=1") {
                reason.push_str(" (macOS screen locked)");
            }
            eprintln!("{reason}");
        }
        let (err, warn, policy) = match mode {
            LaunchLogs::Only { err, warn, policy }
            | LaunchLogs::TerminalOnly { err, warn, policy } => (err, warn, policy),
            LaunchLogs::Terminal => (true, true, true),
            _ => return Ok(()),
        };
        let source = if self.work.is_dir() {
            fs::rename(host, self.work.join("host.stderr"))?;
            &self.work
        } else {
            &self.root
        };
        let mut paths = fs::read_dir(source)?.collect::<io::Result<Vec<_>>>()?;
        paths.sort_by_key(|p| p.file_name());
        let output = dest.join("filtered.log");
        let mut file = if matches!(mode, LaunchLogs::Only { .. }) {
            fs::DirBuilder::new().mode(0o700).create(dest)?;
            Some(
                File::options()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&output)?,
            )
        } else {
            None
        };
        let mut emit = |text: String| {
            eprintln!("{text}");
            if let Some(file) = &mut file {
                writeln!(file, "{text}")?;
            }
            Ok::<_, io::Error>(())
        };
        for entry in paths {
            let path = entry.path();
            if !entry.file_type()?.is_file() || path.extension().is_none_or(|s| s != "stderr") {
                continue;
            }
            let name = printable(&path.file_stem().unwrap_or_default().to_string_lossy());
            let input = File::options()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW)
                .open(path)?;
            for record in BufReader::new(input).split(b'\n') {
                let bytes = record?;
                let line = String::from_utf8_lossy(&bytes);
                if mode == LaunchLogs::Terminal {
                    emit(format!("[{name}] {}", printable(&line)))?;
                } else if let Some(key) = category(&line) {
                    if (key == "err" && err)
                        || (key == "warn" && warn)
                        || (key == "policy" && policy)
                    {
                        emit(format!("[{key}] {name} {}", printable(&line)))?;
                    }
                }
            }
        }
        if err && !success && mode != LaunchLogs::Terminal {
            emit(format!("[err] supervisor {reason}"))?;
        }
        if file.is_some() {
            eprintln!("log {}", output.display());
        }
        Ok(())
    }
}

// Mirror the fatal classes from tests/support/batch.py for the private
// child streams. A normal supervisor exit cannot certify an aborted worker.
fn fatal(line: &[u8]) -> bool {
    fatal_kind(&String::from_utf8_lossy(line)).is_some()
}

fn fatal_kind(line: &str) -> Option<&'static str> {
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
pub(super) struct GuestLog {
    file: File,
    line: Vec<u8>,
    failure: Option<String>,
}

impl GuestLog {
    pub(super) const UNCAUGHT: &str = "exceção Java não capturada";

    pub(super) fn open(logs: &Path) -> io::Result<Self> {
        let file = File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(logs.join("activity-probe.stderr"))?;
        if !file.metadata()?.is_file() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self {
            file,
            line: Vec::new(),
            failure: None,
        })
    }

    pub(super) fn file(&self) -> &File {
        &self.file
    }

    /// Consume what the worker wrote since the last call. An incomplete
    /// line waits for its end.
    pub(super) fn read(&mut self) -> io::Result<Option<&str>> {
        let mut buffer = [0; 16 << 10];
        loop {
            let count = match self.file.read(&mut buffer) {
                Ok(0) => return Ok(self.failure.as_deref()),
                Ok(count) => count,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };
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
                }
                self.line.clear();
            }
        }
    }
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

// Only expose the class of an uncaught exception and a known framework
// priority refusal. Arbitrary application messages need the original log.
fn java_failure_context(line: &str) -> Option<String> {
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
    let mut description = class.to_owned();
    if name(thread) {
        description = format!("{class} em {thread}");
    }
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
fn pending_syscall(line: &str) -> Option<String> {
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

// Report only the first failure in the current worker. Messages may contain
// user data. Preserve exception types and Java frames, not arbitrary log text.
fn stack_trace(input: impl BufRead) -> io::Result<Vec<String>> {
    let mut lines = input.take(32 << 20);
    let mut trace = Vec::new();
    let mut raw = Vec::new();
    let mut frames = 0;
    let mut headless = false;
    while trace.len() < 64 {
        raw.clear();
        let n = lines.by_ref().take(1 << 20).read_until(b'\n', &mut raw)?;
        if n == 0 || n >= 1 << 20 {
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
            let class = line.split(':').next().unwrap_or("");
            if class.is_empty()
                || class.len() > 192
                || !(class.bytes()).all(|b| b.is_ascii_alphanumeric() || b"._$".contains(&b))
            {
                break;
            }
            trace.push(format!("  {class}"));
        } else if let Some(cause) = line.strip_prefix("Caused by: ") {
            if !raw.ends_with(b"\n") && !cause.contains(':') {
                break;
            }
            let class = cause.split(':').next().unwrap_or("");
            if class.is_empty()
                || class.len() > 192
                || !class
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._$".contains(&b))
            {
                break;
            }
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
pub(super) fn benchmark_failure(logs: &Path, failure: io::Error) -> io::Error {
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

pub(super) fn report_stack(logs: &Path, package: &str) -> io::Result<()> {
    if std::env::var("AETHER_LAUNCHER_CONTROL").as_deref() != Ok("1")
        || std::env::var("AETHER_LAUNCHER_PACKAGE").as_deref() != Ok(package)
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

/// How a direct session without an error ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum End {
    Drained,
    /// The app ended its own process with its window on screen. The session
    /// stops the window with it, before the window can record its withdrawal.
    Departed,
    /// The session ended the app because it changed its own components. That
    /// comes at any moment, also before the first picture.
    Changed,
}

#[cfg(test)]
fn check_stream(input: impl BufRead, preview: bool) -> io::Result<()> {
    check_ended(input, preview, End::Drained)
}

fn check_ended(mut input: impl BufRead, preview: bool, end: End) -> io::Result<()> {
    let mut line = Vec::new();
    let mut last = 0u64;
    let mut revoked = false;
    let mut unseen = false;
    let mut number = 0u64;
    loop {
        line.clear();
        if input.by_ref().take(1 << 20).read_until(b'\n', &mut line)? == 0 {
            break;
        }
        if line.len() == 1 << 20 || revoked {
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

pub(super) fn check_direct(logs: &Path, end: End) -> io::Result<()> {
    check_workers(logs, &["activity-probe.stderr", "preview.stderr"], end)
}

/// The same for a session that has no window.
pub(super) fn check_background(logs: &Path, end: End) -> io::Result<()> {
    check_workers(logs, &["activity-probe.stderr"], end)
}

pub(super) fn check_managed(logs: &Path) -> io::Result<()> {
    check_workers(
        logs,
        &["activity-probe.stderr", "preview.stderr", "managed.stderr"],
        End::Drained,
    )
}

pub(super) fn check_installation(logs: &Path) -> io::Result<()> {
    check_workers(logs, &[], End::Drained)
}

fn check_workers(logs: &Path, required: &[&str], end: End) -> io::Result<()> {
    let check = |name: &str, preview| {
        let file = File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(logs.join(name))?;
        if !file.metadata()?.is_file() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        check_ended(BufReader::new(file), preview, end)
            .map_err(|e| io::Error::new(e.kind(), format!("{name} · {e}")))
    };
    for name in required {
        check(name, false)?;
    }
    for entry in fs::read_dir(logs)? {
        let name = entry?.file_name();
        let Some(name) = name.to_str() else { continue };
        if name != "preview.stdout"
            && !required.contains(&name)
            && (name.ends_with(".stderr") || name.ends_with(".stdout"))
        {
            check(name, false)?;
        }
    }
    if required.contains(&"preview.stderr") {
        check("preview.stdout", true)?;
    }
    Ok(())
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
