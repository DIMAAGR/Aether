//! One SystemServer per hosted session. The operation and descriptor set are
//! frozen before the adapter can request startup.
use super::*;
use std::{
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    sync::{Arc, OnceLock},
};

#[derive(Debug, PartialEq)]
enum Step {
    Select(u8),
    Window,
    Drain,
    Stop,
}
impl Step {
    fn window_input(&mut self) -> io::Result<()> {
        if *self != Self::Window {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        *self = Self::Drain;
        Ok(())
    }

    fn advance(&mut self, op: u8) -> io::Result<u8> {
        let (next, command) = match (&*self, op) {
            (Self::Select(n @ 9..=12), b'D') => (Self::Window, *n),
            (Self::Select(n), b'D') => (Self::Drain, *n),
            (Self::Window | Self::Drain, b'Q') => (Self::Stop, b'P'),
            _ => return Err(io::ErrorKind::PermissionDenied.into()),
        };
        *self = next;
        Ok(command)
    }
}

pub(super) struct Plan {
    command: Command,
    step: Step,
    cache: Option<Arc<OnceLock<bool>>>,
}

fn recovery(store: &Path) -> bool {
    store.file_name().is_some_and(|n| n == "volume")
        && store
            .parent()
            .and_then(Path::file_name)
            .and_then(|s| s.to_str())
            .and_then(|n| n.strip_prefix("temporary-"))
            .is_some_and(|hash| {
                hash.len() == 32
                    && hash
                        .bytes()
                        .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
            })
}

impl Plan {
    pub(super) fn new(
        parent: &Command,
        phase: &Phase,
        digest: &str,
        cache: Arc<OnceLock<bool>>,
    ) -> io::Result<Self> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let option = |prefix: &str| {
            PROFILE
                .lines()
                .find_map(|line| line.strip_prefix(prefix))
                .map(|p| root.join(p))
                .ok_or(io::ErrorKind::InvalidData)
        };
        let mut command = Command::new(parent.get_program());
        for (key, value) in parent.get_envs() {
            if let Some(value) = value {
                command.env(key, value);
            } else {
                command.env_remove(key);
            }
        }
        command
            .current_dir(root)
            .args([
                "__hosted",
                "linux-launch",
                "dex-high-heap",
                "--no-trace",
                "framework",
            ])
            .arg(option("--framework-assets ")?)
            .arg("server-bootstrap")
            .env_remove("AETHER_VERIFIED_FRAMEWORK_CACHE")
            .env("AETHER_TEST_PROJECTED_APEX", option("--apex-archive ")?)
            .env(
                "AETHER_TEST_AOSP_PROFILE",
                root.join("target/m05-aosp-profile")
                    .join(package_cache::PRODUCT),
            )
            .env("AETHER_TEST_NATIVE_SYSTEM_SERVER_JNI", "audio-policy")
            .env(
                "AETHER_TEST_WINDOW_MANAGER_PROFILE",
                option("--window-manager-profile ")?,
            )
            .stdin(Stdio::piped());
        for key in [
            "TETHERING_APEX",
            "PLATFORM_SCAN",
            "PERMISSION_SERVICE",
            "DISPLAY_STORAGE",
            "PACKAGE_STORAGE",
            "NETWORK_STATS",
            "COMPANIONS",
            "CONNECTIVITY_SERVICE",
            "DEVICE_CONFIG_SERVICE",
            "ALARM_SERVICE",
            "SESSION_ALARMS",
            "COMPILER_PROPERTIES",
            "PROCESS_CPUSET",
        ] {
            command.env(format!("AETHER_TEST_{key}"), "1");
        }
        let (step, cache) = match phase {
            Phase::Install => (Step::Stop, None),
            Phase::Prepare | Phase::Preview(_, Some(_)) => {
                let app = VisualFixture::from_digest(digest).ok_or(io::ErrorKind::InvalidData)?;
                command
                    .env("AETHER_TEST_REOPEN_USERS", "1")
                    .env("AETHER_TEST_DIRECT_SERVER", "1")
                    .env("AETHER_TEST_VISUAL_SERVER", "1");
                let window = matches!(phase, Phase::Preview(Some(_), _));
                (
                    Step::Select(app.tag() as u8 + 3 + 4 * u8::from(window)),
                    matches!(phase, Phase::Preview(..)).then_some(cache),
                )
            }
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        };
        Ok(Self {
            command,
            step,
            cache,
        })
    }

    pub(super) fn bind(
        mut self,
        logs: &Path,
        store: &Path,
        client: UnixStream,
        properties: UnixStream,
        control: UnixStream,
    ) -> Server {
        let command = &mut self.command;
        let fd = process::inherit_private_fd(command, client.into());
        let prop = process::inherit_private_fd(command, properties.into());
        command
            .env("AETHER_TEST_MANAGED_BINDER_CONTEXT_FD", fd.to_string())
            .env("AETHER_TEST_SESSION_PROPERTY_CLIENT_FD", prop.to_string())
            .env("AETHER_TEST_USER_STORE", store)
            .env("AETHER_TEST_DATA_VOLUME", store.join("data"));
        for (name, relative) in [
            ("SESSION_PROPERTIES", "session"),
            ("ANDROID_SNAPSHOT", "session"),
            ("APEX_INVENTORY", "projected-apex.tsv"),
            ("ROLE_APEX", "role-apex.tsv"),
            ("DEVICE_ROOT", "devices"),
            ("BOOT_ID", "boot-id"),
        ] {
            command.env(format!("AETHER_TEST_{name}"), logs.join(relative));
        }
        if recovery(store) {
            command.env("AETHER_TEST_RECOVERY_INDEX", "1");
        }
        Server {
            plan: self,
            logs: logs.into(),
            control,
        }
    }
}

pub(super) struct Server {
    plan: Plan,
    logs: PathBuf,
    control: UnixStream,
}

fn prepare(logs: &Path) -> io::Result<()> {
    let session = File::open(logs.join("session"))?;
    let system = private_files::open_directory(&session, b"system")?;
    let _framework = private_files::open_directory(&system, b"framework")?;
    let data = private_files::open_directory(&session, b"data")?;
    let system = private_files::open_directory(&data, b"system")?;
    private_files::make_directory(&system, b"users")?;
    private_files::make_directory(&private_files::open_directory(&system, b"users")?, b"0")?;
    fs::DirBuilder::new()
        .mode(0o700)
        .create(logs.join("devices"))?;
    let mut bytes = [0; 16];
    process::entropy(&mut bytes)?;
    bytes[6] = (bytes[6] & 15) | 64;
    bytes[8] = (bytes[8] & 63) | 128;
    let id = format!("{:032x}", u128::from_be_bytes(bytes));
    writeln!(
        log(logs, "boot-id")?,
        "{}-{}-{}-{}-{}",
        &id[..8],
        &id[8..12],
        &id[12..16],
        &id[16..20],
        &id[20..]
    )
}

impl Server {
    pub(super) fn serve(self) -> io::Result<()> {
        let Self {
            plan:
                Plan {
                    mut command,
                    mut step,
                    cache,
                },
            logs,
            mut control,
        } = self;
        let mut op = [0];
        control.read_exact(&mut op)?;
        if op[0] != b'B' {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        control.set_write_timeout(Some(Duration::from_secs(5)))?;
        if let Some(cache) = cache
            && *cache.get().ok_or(io::ErrorKind::PermissionDenied)?
        {
            command.env("AETHER_VERIFIED_FRAMEWORK_CACHE", "1");
        }
        prepare(&logs)?;
        command
            .stdout(log(&logs, "managed.stdout")?)
            .stderr(log(&logs, "managed.stderr")?);
        let mut child = Running(command.spawn()?);
        drop(command);
        control.write_all(&child.0.id().to_le_bytes())?;
        loop {
            control.read_exact(&mut op)?;
            match op[0] {
                b'R' => {
                    // The interactive relay writes atomic 13-byte packets only
                    // between attach and close. The Core retains the original
                    // pipe for the final PackageManager drain.
                    step.window_input()?;
                    let input = child.0.stdin.as_ref().ok_or(io::ErrorKind::BrokenPipe)?;
                    let relay = File::from(input.as_fd().try_clone_to_owned()?);
                    unix_rights::send_marked_file(control.as_fd(), &relay)?;
                }
                b'P' | b'T' if op[0] == b'P' || step == Step::Stop => {
                    if services::request(&mut control, &mut child, true, op[0])? {
                        return if op[0] == b'T' {
                            Ok(())
                        } else {
                            Err(io::Error::other("unexpected SystemServer withdrawal"))
                        };
                    }
                }
                action => {
                    let byte = step.advance(action)?;
                    child
                        .0
                        .stdin
                        .as_mut()
                        .ok_or(io::ErrorKind::BrokenPipe)?
                        .write_all(&[byte])?;
                    control.write_all(b"+")?;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn input_is_one_shot_and_interactive_only() -> io::Result<()> {
        for n in 5..=12 {
            let mut step = Step::Select(n);
            assert!(step.window_input().is_err());
            assert_eq!(step.advance(b'D')?, n);
            assert_eq!(step.window_input().is_ok(), n >= 9);
            assert!(step.window_input().is_err());
            assert_eq!(step.advance(b'Q')?, b'P');
            assert!(step.window_input().is_err());
        }
        Ok(())
    }

    #[test]
    fn preview_requires_core_cache_decision_before_publication() -> io::Result<()> {
        let (control, mut peer) = UnixStream::pair()?;
        let server = Server {
            plan: Plan {
                command: Command::new("unused"),
                step: Step::Select(10),
                cache: Some(Default::default()),
            },
            logs: PathBuf::new(),
            control,
        };
        peer.write_all(b"B")?;
        assert_eq!(
            server.serve().unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        Ok(())
    }

    #[test]
    fn fixed_server_order_and_temporary_volume() {
        assert!(recovery(Path::new(
            "temporary-0123456789abcdef0123456789abcdef/volume"
        )));
        assert!(!recovery(Path::new(
            "temporary-0123456789abcdef0123456789abcdef/other"
        )));
        assert!(!recovery(Path::new("temporary-probe/volume")));
        let mut step = Step::Select(6);
        assert!(step.advance(b'Q').is_err());
        assert_eq!(step.advance(b'D').unwrap(), 6);
        assert!(step.advance(b'D').is_err());
        assert_eq!(step.advance(b'Q').unwrap(), b'P');
        assert_eq!(step, Step::Stop);
        assert!(step.advance(b'Q').is_err());
        assert!(step.advance(b'D').is_err());
    }
}
