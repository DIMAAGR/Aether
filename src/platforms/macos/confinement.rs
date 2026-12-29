//! Host confinement of a worker process by a Seatbelt (SBPL) profile that
//! denies by default. The Core composes the grants. The worker applies the
//! profile to itself with `sandbox_init` before any guest code is loaded.
//! There is no bundle, container, broker or resident process.
//!
//! `sandbox_init` is a public but deprecated API and SBPL has no stable
//! contract. Positive and negative controls run in the regression matrix on
//! every macOS version (ADR 079).
use std::ffi::{CStr, CString, c_char};
use std::io;
use std::path::{Component, Path};
use std::time::{Duration, Instant};

unsafe extern "C" {
    fn sandbox_init(profile: *const c_char, flags: u64, errorbuf: *mut *mut c_char) -> i32;
    fn sandbox_free_error(errorbuf: *mut c_char);
    fn sandbox_extension_issue_file(
        class: *const c_char,
        path: *const c_char,
        flags: u32,
    ) -> *mut c_char;
    fn sandbox_extension_consume(token: *const c_char) -> i64;
}

/// The class of the only extension that a profile here can name.
const LATER: &CStr = c"dev.aether.storage";

/// Profiles stay small. A larger one means an unexpected grant set.
pub(crate) const LIMIT: usize = 64 * 1024;

/// A deny-by-default profile. Later rules take precedence in SBPL, so a
/// grant added after a denial reopens only what it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Profile(String);

fn literal(path: &Path) -> io::Result<String> {
    let bytes = path.as_os_str().as_encoded_bytes();
    if !path.is_absolute()
        || path
            .components()
            .any(|c| !matches!(c, Component::RootDir | Component::Normal(_)))
        // components() silently drops "." and repeated or trailing slashes.
        || path.components().collect::<std::path::PathBuf>().as_os_str() != path.as_os_str()
        || bytes.len() > 1024
        || bytes
            .iter()
            .any(|b| *b < 0x20 || *b == 0x7f || *b == b'"' || *b == b'\\')
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "confinement path must be absolute, normalized and plain",
        ));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| io::ErrorKind::InvalidInput)?;
    Ok(format!("\"{text}\""))
}

impl Profile {
    pub(crate) fn new() -> Self {
        // Signals and process information only for this process. Threads,
        // inherited descriptors, AF_UNIX socket pairs and memory mappings
        // need no grant. Network, fork, exec, Mach and IOKit stay denied.
        Self(
            "(version 1)\n(deny default)\n\
             (allow signal (target self))\n\
             (allow process-info* (target self))\n\
             (allow sysctl-read)\n\
             (allow file-read* file-write-data (literal \"/dev/null\"))\n\
             (allow file-read* (literal \"/dev/urandom\") (literal \"/dev/random\"))\n\
             (allow file-read-metadata (literal \"/\"))\n"
                .to_owned(),
        )
    }

    fn rule(&mut self, rule: &str, filter: &str, path: &Path) -> io::Result<&mut Self> {
        use std::fmt::Write;
        let quoted = literal(path)?;
        writeln!(self.0, "({rule} ({filter} {quoted}))").expect("writing to String");
        if rule.starts_with("allow") {
            let mut line = String::new();
            // Path resolution and getcwd read the metadata of each ancestor.
            // Each is a complete component prefix of the absolute, normalized
            // UTF-8 path checked by literal above, with no added characters.
            for ancestor in path.ancestors().skip(1) {
                if ancestor != Path::new("/") {
                    let ancestor = ancestor.to_str().ok_or(io::ErrorKind::InvalidInput)?;
                    line.clear();
                    writeln!(line, "(allow file-read-metadata (literal \"{ancestor}\"))")
                        .expect("writing to String");
                    if !self.0.contains(&line) {
                        self.0.push_str(&line);
                    }
                }
            }
        }
        Ok(self)
    }

    /// Read everything below `path`.
    pub(crate) fn read(&mut self, path: &Path) -> io::Result<&mut Self> {
        self.rule("allow file-read*", "subpath", path)
    }

    /// Open `path` and read its metadata and extended attributes, such as a
    /// directory used as a root, without listing it or reading below it.
    pub(crate) fn open_entry(&mut self, path: &Path) -> io::Result<&mut Self> {
        self.rule("allow file-read-metadata file-read-xattr", "literal", path)
    }

    /// Create, read and unlink entries directly in `dir` whose name matches
    /// `name`, a regex of one component, such as clones that are unlinked
    /// before use. No data write is granted, so a clone holds only what the
    /// process could already read.
    pub(crate) fn transient_entries(&mut self, dir: &Path, name: &str) -> io::Result<&mut Self> {
        literal(dir)?;
        // AppleMatch has no interval operator: a{n} would never match.
        if name.is_empty() || name.contains(['/', '"', '\\', '\n', '{', '}']) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let escaped: String = dir
            .to_str()
            .ok_or(io::ErrorKind::InvalidInput)?
            .chars()
            .flat_map(|c| {
                ".^$*+?()[]{}|"
                    .contains(c)
                    .then_some('\\')
                    .into_iter()
                    .chain([c])
            })
            .collect();
        self.0.push_str(&format!(
            "(allow file-read* file-write-create file-write-unlink (regex #\"^{escaped}/{name}$\"))\n"
        ));
        Ok(self)
    }

    /// Read and write everything below `path`.
    pub(crate) fn write(&mut self, path: &Path) -> io::Result<&mut Self> {
        self.rule("allow file-read* file-write*", "subpath", path)
    }

    /// Read and write everything below `path` once `accept` took a token that
    /// `offer` made for it. Until then the rule grants nothing.
    pub(crate) fn later(&mut self, path: &Path) -> io::Result<&mut Self> {
        let (path, class) = (literal(path)?, LATER.to_string_lossy());
        self.0.push_str(&format!(
            "(allow file-read* file-write* (require-all (subpath {path}) (extension \"{class}\")))\n"
        ));
        Ok(self)
    }

    /// Deny everything below `path`, including what an earlier grant allowed.
    pub(crate) fn deny(&mut self, path: &Path) -> io::Result<&mut Self> {
        self.rule("deny file-read* file-write*", "subpath", path)
    }

    /// Deny every path that starts with `prefix`.
    pub(crate) fn deny_prefix(&mut self, prefix: &Path) -> io::Result<&mut Self> {
        self.rule("deny file-read* file-write*", "prefix", prefix)
    }

    /// Read and write files whose path starts with `prefix`, such as the
    /// exclusive anonymous backings created and unlinked by the memory backend.
    pub(crate) fn prefix(&mut self, prefix: &Path) -> io::Result<&mut Self> {
        self.rule("allow file-read* file-write*", "prefix", prefix)
    }

    pub(crate) fn text(&self) -> &str {
        &self.0
    }
}

/// Apply `profile` to the calling process. It is irreversible and holds for
/// every thread and later descriptor lookup. Returns the time spent.
pub(crate) fn apply(profile: &str) -> io::Result<Duration> {
    if profile.len() > LIMIT || !profile.starts_with("(version 1)\n(deny default)\n") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "confinement profile must deny by default",
        ));
    }
    let text = CString::new(profile).map_err(|_| io::ErrorKind::InvalidInput)?;
    let mut error: *mut c_char = std::ptr::null_mut();
    let start = Instant::now();
    // SAFETY: text is a live NUL-terminated string for the whole call, flags
    // zero selects an SBPL string, and error is either left null or set to
    // an allocation released below with sandbox_free_error.
    let status = unsafe { sandbox_init(text.as_ptr(), 0, &mut error) };
    let spent = start.elapsed();
    if status != 0 {
        let reason = if error.is_null() {
            "sandbox_init failed".to_owned()
        } else {
            // SAFETY: sandbox_init returned a NUL-terminated message it owns.
            let reason = unsafe { CStr::from_ptr(error) }
                .to_string_lossy()
                .into_owned();
            // SAFETY: error came from sandbox_init and is freed exactly once.
            unsafe { sandbox_free_error(error) };
            reason
        };
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, reason));
    }
    effective()?;
    Ok(spent)
}

/// A token that opens `path` for a process whose profile foresaw it with
/// `later`. The kernel signs it, and a confined process cannot make one.
pub(crate) fn offer(path: &Path) -> io::Result<CString> {
    literal(path)?;
    let path = CString::new(path.as_os_str().as_encoded_bytes())
        .map_err(|_| io::ErrorKind::InvalidInput)?;
    // SAFETY: both strings are live and NUL-terminated for the whole call.
    let token = unsafe { sandbox_extension_issue_file(LATER.as_ptr(), path.as_ptr(), 0) };
    if token.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a non-null result is a NUL-terminated allocation of the caller,
    // copied here and freed once.
    unsafe {
        let copy = CStr::from_ptr(token).to_owned();
        libc::free(token.cast());
        Ok(copy)
    }
}

/// Take what `offer` made. It holds until this process ends.
pub(crate) fn accept(token: &CStr) -> io::Result<()> {
    // SAFETY: the token is live and NUL-terminated for the whole call.
    if unsafe { sandbox_extension_consume(token.as_ptr()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Every profile denies the network. If a loopback connection is not
/// refused by the profile itself, it did not take effect and the worker must
/// not go on.
fn effective() -> io::Result<()> {
    match std::net::TcpStream::connect(("127.0.0.1", 9)) {
        Err(error) if error.raw_os_error() == Some(libc::EPERM) => Ok(()),
        _ => Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "confinement profile not in effect",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grants_require_plain_absolute_paths() {
        let mut profile = Profile::new();
        for bad in [
            "relative/path",
            "/a/../b",
            "/a/./b",
            "/a//b",
            "/a/b/",
            "/a\"b",
            "/a\\b",
            "/a\nb",
        ] {
            assert!(profile.read(Path::new(bad)).is_err(), "{bad}");
        }
        profile.read(Path::new("/opt/aether/artifacts")).unwrap();
        profile
            .deny_prefix(Path::new("/opt/aether/artifacts/activity-"))
            .unwrap();
        let text = profile.text();
        assert!(text.starts_with("(version 1)\n(deny default)\n"));
        assert!(text.contains("(allow file-read* (subpath \"/opt/aether/artifacts\"))"));
        assert!(text.contains("(allow file-read-metadata (literal \"/opt/aether\"))"));
        assert!(text.contains("(allow file-read-metadata (literal \"/opt\"))"));
        assert!(text.contains(
            "(deny file-read* file-write* (prefix \"/opt/aether/artifacts/activity-\"))"
        ));
        assert!(!text.contains("network"));
        assert!(!text.contains("process-fork"));
        assert!(!text.contains("process-exec"));
        assert!(!text.contains("mach-lookup"));
        profile.read(Path::new("/opt/aether/other")).unwrap();
        // Shared ancestors are granted once.
        assert_eq!(profile.text().matches("(literal \"/opt\")").count(), 1);
    }

    #[test]
    fn transient_entries_escape_the_directory_and_refuse_intervals() {
        let mut profile = Profile::new();
        let dir = Path::new("/opt/a.b+c");
        profile
            .transient_entries(dir, "[0-9a-f][0-9a-f]==x==")
            .unwrap();
        assert!(profile.text().ends_with(
            "(allow file-read* file-write-create file-write-unlink (regex #\"^/opt/a\\.b\\+c/[0-9a-f][0-9a-f]==x==$\"))\n"
        ));
        for bad in ["", "a/b", "[0-9]{32}", "a\"b", "a\\b"] {
            assert!(profile.transient_entries(dir, bad).is_err(), "{bad:?}");
        }
        assert!(
            profile
                .transient_entries(Path::new("relative"), "a")
                .is_err()
        );
    }

    #[test]
    fn apply_refuses_profiles_that_allow_by_default() {
        for bad in [
            "(version 1)\n(allow default)\n",
            "",
            "(version 1)(deny default)",
        ] {
            assert_eq!(
                apply(bad).unwrap_err().kind(),
                io::ErrorKind::InvalidInput,
                "{bad:?}"
            );
        }
        let huge = format!("{}{}", Profile::new().text(), ";".repeat(LIMIT));
        assert!(apply(&huge).is_err());
        // The unconfined test process can open a socket.
        assert_eq!(
            effective().unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    /// Applies a real profile in a child process. The test binary itself must
    /// stay unconfined.
    #[test]
    #[ignore = "spawns a confined copy of the test binary"]
    fn confined_child_denies_outside_access() {
        if let Some(dir) = std::env::var_os("AETHER_CONFINEMENT_CHILD") {
            let dir = Path::new(&dir);
            let mut profile = Profile::new();
            profile.read(&dir.join("inside")).unwrap();
            // Resolved before confinement, as every worker does.
            use crate::platforms::memory::file;
            let backing = file::temporary_directory().unwrap().join("aether-vm.");
            profile.prefix(&backing).unwrap();
            let documents = [(true, false), (true, true), (false, true)].map(|(read, write)| {
                (std::fs::File::options().read(read).write(write))
                    .open(dir.join("outside"))
                    .unwrap()
            });
            let spent = apply(profile.text()).unwrap();
            assert!(spent < Duration::from_secs(2));
            // A document the user chose arrives already open.
            for document in documents {
                use crate::platforms::{fd_events, unix_rights};
                use std::os::fd::AsFd;
                let access = fd_events::status_flags(document.as_fd()).unwrap().access;
                let (sender, receiver) = std::os::unix::net::UnixStream::pair().unwrap();
                unix_rights::send_marked_file(sender.as_fd(), &document).unwrap();
                let received = unix_rights::receive_marked_descriptor(receiver.as_fd())
                    .unwrap_or_else(|e| panic!("access {access}: {e}"));
                // Why a document never travels open for writing alone.
                let stat = received.metadata().map(|stat| stat.is_file());
                assert_eq!(stat.is_ok_and(|file| file), access != 1, "access {access}");
            }
            // No named object of the host, only an anonymous file.
            let named = file::shared_memory(16384, false).unwrap_err();
            assert_eq!(named.raw_os_error(), Some(libc::EPERM));
            assert_eq!(
                file::anonymous(16384).unwrap().metadata().unwrap().len(),
                16384
            );
            assert_eq!(std::fs::read(dir.join("inside/a")).unwrap(), b"A");
            for denied in [dir.join("outside"), dir.join("inside/link")] {
                let error = std::fs::read(&denied).unwrap_err();
                assert_eq!(error.raw_os_error(), Some(libc::EPERM), "{denied:?}");
            }
            let net = std::net::TcpStream::connect(("127.0.0.1", 9)).unwrap_err();
            assert_eq!(net.raw_os_error(), Some(libc::EPERM));
            // Nor the socket where the sessions of two apps meet, which has a
            // name, even in a directory that the profile lets it read.
            let meeting = std::os::unix::net::UnixStream::connect(dir.join("inside/s"));
            assert_eq!(meeting.unwrap_err().raw_os_error(), Some(libc::EPERM));
            // SAFETY: fork in a test child that only checks the result.
            let pid = unsafe { libc::fork() };
            if pid == 0 {
                // SAFETY: leave the forked copy immediately.
                unsafe { libc::_exit(0) };
            }
            assert_eq!(pid, -1);
            assert!(
                crate::platforms::process::sealed("/bin/echo")
                    .status()
                    .is_err()
            );
            println!("confined child ok");
            return;
        }
        let dir = std::env::temp_dir().join(format!("aether-confine-{}", std::process::id()));
        let dir = {
            std::fs::create_dir_all(dir.join("inside")).unwrap();
            dir.canonicalize().unwrap()
        };
        std::fs::write(dir.join("inside/a"), b"A").unwrap();
        std::fs::write(dir.join("outside"), b"B").unwrap();
        std::os::unix::fs::symlink(dir.join("outside"), dir.join("inside/link")).unwrap();
        let _meeting = std::os::unix::net::UnixListener::bind(dir.join("inside/s")).unwrap();
        drop(std::os::unix::net::UnixStream::connect(dir.join("inside/s")).unwrap());
        let output = crate::platforms::process::sealed(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "platforms::macos::confinement::tests::confined_child_denies_outside_access",
                "--include-ignored",
                "--nocapture",
            ])
            .env("AETHER_CONFINEMENT_CHILD", &dir)
            .output()
            .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && stdout.contains("confined child ok"),
            "{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
