//! Session-specific service resources. No path, PID, package name or launch
//! option is selected by a request on a service control socket.
use crate::core::constants::units::KIB;
use crate::core::constants::android::storage as storage_paths;
use crate::core::constants::logs as log_files;
use crate::core::constants::session as session_files;
use crate::core::constants::environment as env_keys;
use super::*;
use std::path::PathBuf;

#[cfg_attr(test, derive(Default))]
pub(super) struct Session {
    pub(super) trace: bool,
    pub(super) receipt: install_receipt::Grant,
    pub(super) setup: Option<visual_request::Decisions>,
    pub(super) store: PathBuf,
    pub(super) binding: volume::Binding,
    pub(super) reopen: bool,
    pub(super) app: Option<AdmittedApp>,
}

fn private(dir: File) -> io::Result<File> {
    let meta = dir.metadata()?;
    // SAFETY: geteuid has no arguments and transfers no ownership.
    if !meta.is_dir() || meta.mode() & 0o7777 != 0o700 || meta.uid() != unsafe { libc::geteuid() } {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(dir)
}

fn extra(control: &mut UnixStream, command: &mut Command) -> io::Result<()> {
    control.set_read_timeout(Some(Duration::from_secs(3)))?;
    control.write_all(b"+")?;
    process::inherit_adapter_endpoint(command, stream(control)?);
    Ok(())
}

fn grant(command: &mut Command, file: File) {
    let fd = process::inherit_private_fd(command, file.into());
    command.arg(fd.to_string());
}

impl Session {
    fn volume(&self) -> io::Result<File> {
        self.binding.checked(&self.store)
    }

    pub(super) fn configure(
        &self,
        role: &str,
        command: &mut Command,
        control: &mut UnixStream,
        logs: &Path,
    ) -> io::Result<()> {
        match role {
            "gatekeeper" => {
                let data = private(private_files::open_directory(&self.volume()?, b"data")?)?;
                let misc = private_files::open_directory(&data, b"misc")?;
                let gatekeeper = private_files::ensure_directory(&misc, b"gatekeeper")?;
                grant(command, private(gatekeeper)?);
            }
            "keystore" => {
                let root = self.volume()?;
                if !self.reopen {
                    private_files::make_directory(&root, b"keystore")?;
                }
                grant(
                    command,
                    private(private_files::open_directory(&root, b"keystore")?)?,
                );
                let identity = private_files::open(&root, b"identity", true, false, false)?;
                let meta = identity.metadata()?;
                if !meta.is_file()
                    || meta.nlink() != 1
                    || meta.len() != 16
                    || meta.mode() & 0o7777 != 0o600
                    || meta.uid() != root.metadata()?.uid()
                {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                grant(command, identity);
                command.arg(if self.reopen { "reopen" } else { "create" });
            }
            "installd" => {
                let contexts = crate::android::installd::session_contexts();
                crate::android::installd::verify_contexts(&fs::read(&contexts)?)?;
                private(private_files::open_directory(&self.volume()?, b"data")?)?;
                command.arg(self.store.join("data")).arg(contexts);
                if self.reopen {
                    command.arg("--reopen");
                }
                if let Some(decisions) = &self.setup {
                    if !self.reopen || self.app.is_some() {
                        return Err(io::ErrorKind::PermissionDenied.into());
                    }
                    let setup = decisions
                        .setup
                        .as_ref()
                        .ok_or(io::ErrorKind::PermissionDenied)?;
                    control.write_all(&setup.decide(&self.store, logs, decisions)?)?;
                }
                if let Some(app) = self.app {
                    command.arg("--receipt");
                    process::inherit_adapter_endpoint(command, self.receipt.issue()?);
                    command.arg(app.package());
                }
            }
            "lmkd" => {
                command.arg(logs.join(session_files::PROPERTIES_DIR));
                extra(control, command)?;
                command.arg("-");
            }
            "vold" => {
                directory_boot(&self.store, self.binding, &logs.join("session"))?;
                command.args(["absent", "absent", "0", ""]);
                if self.reopen {
                    command.arg("verified-ce");
                    extra(control, command)?;
                }
            }
            "health" => {
                // A session decision is necessary but a command whose flag
                // was removed must not receive the append descriptor either.
                // Short-circuit before even inspecting an unobserved worker.
                if self.trace
                    && command.get_envs().any(|(key, value)| {
                        key == env_keys::TEST_ACTIVATION_TRACE && value == Some("1".as_ref())
                    })
                {
                    match gate_trace::destination(logs) {
                        Ok(file) => grant(command, file),
                        Err(error) => {
                            let _ =
                                writeln!(io::stderr(), "health: qgk trace unavailable: {error}");
                        }
                    }
                }
            }
            "manager" | "provider" | "graphics-allocator" | "netd" | "audio" => {}
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        }
        Ok(())
    }
}

// Called only after installd has confirmed this generation's CE layout.
// The internal profile receives no media directory or adapter control.
pub(in super::super) fn internal_vold(
    store: &Path,
    binding: volume::Binding,
    logs: &Path,
    client: UnixStream,
) -> io::Result<(Command, UnixStream)> {
    directory_boot(store, binding, &logs.join("session"))?;
    let (signal, owner) = UnixStream::pair()?;
    let mut command = crate::platforms::process::sealed(std::env::current_exe()?);
    command
        .env_clear()
        .current_dir(crate::platforms::runtime::root())
        .args(["__hosted", "vold"])
        .stdin(Stdio::null());
    process::inherit_adapter_endpoint(&mut command, client);
    command.args(["absent", "absent", "0", "", "internal-ce"]);
    process::inherit_adapter_endpoint(&mut command, owner);
    Ok((command, signal))
}

fn directory_boot(store: &Path, binding: volume::Binding, snapshot: &Path) -> io::Result<()> {
    let root = binding.checked(store)?;
    let data = private(private_files::open_directory(&root, b"data")?)?;
    if data.metadata()?.dev() != root.metadata()?.dev() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    for path in [
        snapshot.join("metadata"),
        store.join("metadata"),
        store.join("data/misc/vold"),
    ] {
        match path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            _ => return Err(io::ErrorKind::PermissionDenied.into()),
        }
    }
    let manifest = fs::read_to_string(snapshot.join(session_files::MANIFEST_NAME))?;
    let mounts = fs::read_to_string(snapshot.join("proc/mounts"))?;
    validate_mounts(&manifest, &mounts)?;
    let mut buf = [0u8; 16 * KIB as usize];
    for entry in fs::read_dir(snapshot.join("dev/__properties__"))? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut file = File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(entry.path())?;
        if file_contains(&mut file, b"ro.crypto.type\0", &mut buf)? {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    Ok(())
}

/// Streaming substring scan using a caller-owned buffer so `directory_boot`
/// avoids per-file growing `Vec` reallocations across `dev/__properties__`.
fn file_contains(file: &mut impl Read, needle: &[u8], buf: &mut [u8]) -> io::Result<bool> {
    if needle.is_empty() || needle.len() >= buf.len() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let keep = needle.len() - 1;
    let mut carry = 0usize;
    loop {
        let n = file.read(&mut buf[carry..])?;
        if n == 0 {
            return Ok(false);
        }
        let filled = carry + n;
        if buf[..filled].windows(needle.len()).any(|w| w == needle) {
            return Ok(true);
        }
        if filled >= keep {
            buf.copy_within(filled - keep..filled, 0);
            carry = keep;
        } else {
            carry = filled;
        }
    }
}

fn validate_mounts(manifest: &str, mounts: &str) -> io::Result<()> {
    let target = format!("file /proc/mounts {} 0 0", sha256_hex(mounts.as_bytes()));
    let mut verified = false;
    for row in manifest.lines() {
        let path = row
            .split_whitespace()
            .nth(1)
            .ok_or(io::ErrorKind::InvalidData)?;
        if path == "/metadata"
            || [
                "/metadata/",
                "/dev/block",
                "/sys/firmware",
                "/vendor/bin/hw/android.hardware.boot",
                "/data/misc/vold/",
            ]
            .iter()
            .any(|prefix| path.starts_with(prefix))
            || path
                .rsplit('/')
                .next()
                .is_some_and(|base| base.starts_with("fstab"))
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        verified |= row == target;
    }
    let mut data = false;
    let mut readonly = false;
    for row in mounts.lines() {
        // The vold grant requires exactly six fields. Reject a seventh
        // without collecting the rest of an untrusted row.
        let mut columns = row.split_whitespace();
        let mut fields = [""; 6];
        for field in &mut fields {
            *field = columns.next().ok_or(io::ErrorKind::InvalidData)?;
        }
        if columns.next().is_some() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if fields[1] == storage_paths::DATA_DIR {
            if data || fields != ["data", storage_paths::DATA_DIR, "ext4", "rw", "0", "0"] {
                return Err(io::ErrorKind::InvalidData.into());
            }
            data = true;
        } else if fields[3].split(',').any(|flag| flag == "ro") {
            readonly = true;
        } else {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    if !verified || !data || !readonly {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

pub(super) struct Settings {
    directory: File,
    logs: PathBuf,
    previous: crate::android::user_settings::Previous,
}

impl Session {
    fn user_directory(&self) -> io::Result<File> {
        user_directory(&self.volume()?)
    }
    pub(super) fn settings(&self, logs: &Path) -> io::Result<Settings> {
        let directory = self.user_directory()?;
        crate::android::user_settings::audio(
            &private_files::read_object(
                &directory,
                storage_paths::SYSTEM_SETTINGS.as_bytes(),
                storage_paths::MAX_SETTINGS_XML,
            )?
            .0,
        )?;
        let previous = crate::android::user_settings::Previous::capture(
            private_files::read_object(
                &directory,
                storage_paths::SECURE_SETTINGS.as_bytes(),
                storage_paths::MAX_SETTINGS_XML,
            )?
            .0,
        )?;
        Ok(Settings {
            directory,
            logs: logs.to_owned(),
            previous,
        })
    }
}

impl Settings {
    pub(super) fn verify(self, session: &Session, control: &mut UnixStream) -> io::Result<()> {
        let old = self.directory.metadata()?;
        let current = session.user_directory()?.metadata()?;
        if (old.dev(), old.ino()) != (current.dev(), current.ino()) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let bytes = private_files::read_object(
            &self.directory,
            storage_paths::SECURE_SETTINGS.as_bytes(),
            storage_paths::MAX_SETTINGS_XML,
        )?
        .0;
        let trace = fs::read(self.logs.join(log_files::MANAGED_STDERR))?;
        let trace = String::from_utf8_lossy(&trace);
        if !trace.contains("InstallSystemProviders took to complete") {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let changes = self
            .previous
            .verify(&bytes, session.app.is_none(), &trace)?
            .join("\n");
        let size = u16::try_from(changes.len()).map_err(|_| io::ErrorKind::InvalidData)?;
        control.write_all(&size.to_le_bytes())?;
        control.write_all(changes.as_bytes())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_inventory_requires_exact_mounts_and_absent_metadata() {
        let base = "system /system ext4 ro 0 0\ndata /data ext4 rw 0 0\n";
        let row = |text: &str| format!("file /proc/mounts {} 0 0", sha256_hex(text.as_bytes()));
        validate_mounts(&row(base), base).unwrap();
        for name in [
            "/metadata",
            "/metadata/checkpoint",
            "/data/misc/vold/key",
            "/dev/block/x",
            "/etc/fstab.test",
        ] {
            assert!(validate_mounts(&format!("{}\nfile {name}", row(base)), base).is_err());
        }
        for invalid in [
            base.replace(" ro ", " rw "),
            format!("{base}{base}"),
            base.replace("/data", "/other"),
        ] {
            assert!(validate_mounts(&row(&invalid), &invalid).is_err());
        }
        assert!(validate_mounts(&row(""), base).is_err());
    }

    #[test]
    fn internal_vold_requires_verified_inventory_and_receives_no_media() -> io::Result<()> {
        visual_request::with_installed_code(|store, lease, _| {
            let snapshot = store.join("session");
            fs::create_dir_all(snapshot.join("dev/__properties__"))?;
            fs::create_dir(snapshot.join("proc"))?;
            let mounts = "system /system ext4 ro 0 0\ndata /data ext4 rw 0 0\n";
            fs::write(snapshot.join("proc/mounts"), mounts)?;
            fs::write(
                snapshot.join("manifest.txt"),
                format!("file /proc/mounts {} 0 0", sha256_hex(mounts.as_bytes())),
            )?;
            let prepare = || internal_vold(store, lease.binding, store, UnixStream::pair()?.0);
            let (command, mut signal) = prepare()?;
            let args = command
                .get_args()
                .map(|s| s.to_str().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(&args[..2], &["__hosted", "vold"]);
            assert_eq!(&args[3..8], &["absent", "absent", "0", "", "internal-ce"]);
            assert_eq!(args.len(), 9);
            assert_ne!(args[2], args[8]);
            signal.set_read_timeout(Some(Duration::from_secs(2)))?;
            drop(command);
            assert_eq!(signal.read(&mut [0])?, 0);
            fs::create_dir(store.join("metadata"))?;
            assert!(prepare().is_err());
            fs::remove_dir(store.join("metadata"))?;
            fs::write(
                snapshot.join("dev/__properties__/test"),
                b"ro.crypto.type\0",
            )?;
            assert!(prepare().is_err());
            Ok(())
        })
    }

    #[test]
    fn gatekeeper_rejects_links_and_nonprivate_modes() -> io::Result<()> {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt, symlink};
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let store = std::env::temp_dir().join(format!("aether-{:032x}", u128::from_le_bytes(id)));
        fs::DirBuilder::new().mode(0o700).create(&store)?;
        let lease = volume::Lease::acquire(&File::open(&store)?, true)?;
        let gate = store.join("volume/data/misc/gatekeeper");
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(gate.parent().unwrap())?;
        let session = Session {
            store: store.join("volume"),
            binding: lease.binding,
            ..Session::default()
        };
        let (mut control, _client) = UnixStream::pair()?;
        let mut configure = || {
            session.configure(
                "gatekeeper",
                &mut Command::new("unused"),
                &mut control,
                &store,
            )
        };
        symlink(&store, &gate)?;
        assert!(configure().is_err());
        fs::remove_file(&gate)?;
        configure()?;
        fs::set_permissions(&gate, fs::Permissions::from_mode(0o755))?;
        assert!(configure().is_err());
        fs::remove_dir_all(&store)
    }

    #[test]
    fn file_contains_detects_key_across_chunk_boundary() -> io::Result<()> {
        let needle = b"ro.crypto.type\0";
        let mut data = vec![b'a'; 20];
        data.extend_from_slice(needle);
        data.extend_from_slice(b"tail");
        let mut buf = [0u8; 24];
        assert!(file_contains(&mut std::io::Cursor::new(&data), needle, &mut buf)?);
        let clean = vec![b'x'; 80];
        assert!(!file_contains(&mut std::io::Cursor::new(&clean), needle, &mut buf)?);
        Ok(())
    }
}
