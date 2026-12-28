//! Own the scratch tree and publish only the selected session diagnostics.
use super::*;
use std::io::{Seek, SeekFrom};
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;

pub(in super::super) struct Scratch {
    pub(super) root: PathBuf,
    // Whoever finds the directory unlocked may delete it.
    _owner: Option<private_files::Held>,
    pub(in super::super) work: PathBuf,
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
pub(in super::super) struct Rotation(pub(in super::super) bool);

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
    pub(in super::super) fn create(dest: &Path, command: &mut Command) -> io::Result<Self> {
        let (scratch, stderr) = Self::new(dest)?;
        command.stderr(stderr);
        Ok(scratch)
    }

    pub(in super::super) fn new(dest: &Path) -> io::Result<(Self, File)> {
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

    pub(in super::super) fn host_log(&self) -> io::Result<File> {
        File::options()
            .append(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(self.root.join("host.stderr"))
    }

    pub(in super::super) fn finish(&self, dest: &Path, mode: LaunchLogs, success: bool) -> io::Result<()> {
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
