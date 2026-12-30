//! Own the scratch tree and publish only the selected session diagnostics.
use crate::core::constants::logs as log_files;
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
            // The launcher's pipe may be gone, including during unwinding.
            let _ = writeln!(io::stderr(), "aether: limpeza de diagnóstico: {error}");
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
            let _ = writeln!(
                io::stderr(),
                "aether: rotação de sessões pendente: {result:?}"
            );
        }
    }
}

// A failure summary is optional. Use the same nonblocking, regular-file
// check as the final receipt, and read only from the checked descriptor.
fn tail(logs: &Path, name: &str) -> String {
    let mut data = Vec::new();
    let Ok((mut file, metadata)) = checked_stream(logs, name) else {
        return String::new();
    };
    let start = metadata.len().saturating_sub(512);
    if file.seek(SeekFrom::Start(start)).is_err() || file.take(512).read_to_end(&mut data).is_err()
    {
        return String::new();
    }
    crate::shared::codecs::utf8::decode_lossy(data)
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
        let selection = match mode {
            LaunchLogs::Only { err, warn, policy } => Some((err, warn, policy)),
            // With no terminal categories, skip the move, sort and scan.
            // A failed session still needs the mandatory reason below.
            LaunchLogs::TerminalOnly { err, warn, policy } if err || warn || policy => {
                Some((err, warn, policy))
            }
            LaunchLogs::Terminal => Some((true, true, true)),
            _ if success => return Ok(()),
            _ => None,
        };
        // Workers have joined. A failed staging may leave no session tree.
        // Never use a link in its place for either preview or host log moves.
        let staged = self.work.symlink_metadata().is_ok_and(|m| m.is_dir());
        let mut reason = String::new();
        if !success {
            let host = tail(&self.root, "host.stderr");
            reason = printable(host.lines().last().unwrap_or("session failed"));
            let prefix = "presentation failed or revoked at ";
            let preview = if staged {
                tail(&self.work, log_files::PREVIEW_STDOUT)
            } else {
                String::new()
            };
            if let Some((_, suffix)) = preview.rsplit_once(prefix) {
                let id: String = suffix.chars().take_while(char::is_ascii_digit).collect();
                if !id.is_empty() {
                    reason.push_str(&format!(" ({prefix}{id})"));
                }
            }
            if preview.lines().any(|line| line == "screen_locked=1") {
                reason.push_str(" (macOS screen locked)");
            }
            let _ = writeln!(io::stderr(), "{reason}");
        }
        let Some((err, warn, policy)) = selection else {
            return Ok(());
        };
        let source = if staged {
            fs::rename(self.root.join("host.stderr"), self.work.join("host.stderr"))?;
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
            // A detached console must not cancel the requested filtered log.
            // File write failures still propagate to the session owner.
            let _ = writeln!(io::stderr(), "{text}");
            if let Some(file) = &mut file {
                writeln!(file, "{text}")?;
            }
            Ok::<_, io::Error>(())
        };
        for entry in paths {
            let component = entry.file_name();
            let path = Path::new(&component);
            if !entry.file_type()?.is_file() || path.extension().is_none_or(|s| s != "stderr") {
                continue;
            }
            let name = printable(&path.file_stem().unwrap_or_default().to_string_lossy());
            // Open by the original component, never its printable version.
            let (input, _) = checked_stream(source, path)?;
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
            let _ = writeln!(io::stderr(), "log {}", output.display());
        }
        Ok(())
    }
}
