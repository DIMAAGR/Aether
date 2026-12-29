//! One SystemServer per hosted session. The operation and descriptor set are
//! frozen before the adapter can request startup.
use super::*;
use crate::core::contracts::diagnostic_event::ChildEvent;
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
    // The app's package writes were drained. Gate OUT may follow.
    Drained,
    // The original shutdown ran to sys.powerctl and the drain was verified.
    Shutdown,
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

    fn releasable(&self) -> bool {
        matches!(self, Self::Drained | Self::Shutdown | Self::Stop)
    }

    fn advance(&mut self, op: u8) -> io::Result<u8> {
        let (next, command) = match (&*self, op) {
            (Self::Select(n @ 9), b'V') => (Self::Window, *n),
            (Self::Select(n @ 5), b'V') => (Self::Drain, *n),
            (Self::Window | Self::Drain, b'Q') => (Self::Drained, b'P'),
            (Self::Drained, b'S') => (Self::Shutdown, SHUTDOWN),
            _ => return Err(io::ErrorKind::PermissionDenied.into()),
        };
        *self = next;
        Ok(command)
    }
}

pub(super) struct Plan {
    command: Command,
    step: Step,
    // Package and launcher frames from the pinned catalog record, written
    // with the selector. Empty for installation, which selects no app.
    identity: Vec<u8>,
    cache: Option<Arc<OnceLock<bool>>>,
    dispatch: DispatchGate,
    trace: bool,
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
        decisions: visual_request::Decisions,
        trace: bool,
    ) -> io::Result<Self> {
        let root = crate::platforms::runtime::root();
        let option = |prefix: &str| {
            PROFILE
                .lines()
                .find_map(|line| line.strip_prefix(prefix))
                .map(|p| root.join(p))
                .ok_or(io::ErrorKind::InvalidData)
        };
        let mut command = crate::platforms::process::sealed(parent.get_program());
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
        let (step, identity, cache) = match phase {
            Phase::Install => (Step::Stop, Vec::new(), None),
            Phase::Prepare | Phase::Preview(_, Some(_)) => {
                let app = AdmittedApp::from_digest(digest).ok_or(io::ErrorKind::InvalidData)?;
                command
                    .env("AETHER_TEST_REOPEN_USERS", "1")
                    .env("AETHER_TEST_DIRECT_SERVER", "1")
                    .env("AETHER_TEST_VISUAL_SERVER", "1");
                let window = matches!(phase, Phase::Preview(Some(_), _));
                (
                    Step::Select(if window { 9 } else { 5 }),
                    catalog::Entry::identity(app)?,
                    Some(decisions.cache),
                )
            }
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        };
        Ok(Self {
            command,
            step,
            identity,
            cache,
            dispatch: decisions.dispatch,
            trace,
        })
    }

    pub(super) fn bind(
        mut self,
        logs: &Path,
        store: &Path,
        binding: volume::Binding,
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
            store: store.into(),
            binding,
            logs: logs.into(),
            control,
        }
    }
}

pub(super) struct Server {
    store: PathBuf,
    binding: volume::Binding,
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
    boot_files::boot_id(logs)
}

/// The supervisor's Gate OUT command to the private SystemServer controller.
const SHUTDOWN: u8 = b'S';
/// ShutdownThread allows 10 s for ACTION_SHUTDOWN and 10 s for
/// ActivityManager, then radios. Past this, the drain expired.
const SHUTDOWN_DEADLINE: Duration = Duration::from_secs(30);

/// Wait for the SystemServer's own last write, `sys.powerctl`, while it is alive.
fn await_power(logs: &Path, child: &mut Running) -> io::Result<String> {
    use crate::subsystems::android::properties::{POWER_CONTROL, PropertyReader};
    use std::time::Instant;
    let deadline = Instant::now() + SHUTDOWN_DEADLINE;
    let areas = PropertyReader::open(logs.join("session/dev/__properties__"))?;
    loop {
        if child.0.try_wait()?.is_some() {
            return Err(io::Error::other("SystemServer exited before sys.powerctl"));
        }
        if let Some(value) = areas.get(POWER_CONTROL).filter(|v| !v.is_empty()) {
            return Ok(value);
        }
        if Instant::now() >= deadline {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "drenagem expirada"));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The framework's word is not proof. An interrupted JournaledFile or
/// AtomicFile write leaves its `.tmp` or `.new` beside the real file.
fn verify_drained(system: &Path) -> io::Result<()> {
    // Gate OUT reports only the first interrupted write and the total. Keep
    // scanning so a later directory error still takes precedence.
    #[derive(Default)]
    struct Residues {
        count: usize,
        first: Option<PathBuf>,
    }
    fn walk(dir: &Path, depth: usize, found: &mut Residues) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let name = entry.file_name();
            let name = name.as_encoded_bytes();
            if kind.is_dir() && depth > 0 {
                walk(&entry.path(), depth - 1, found)?;
            } else if kind.is_file() && (name.ends_with(b".tmp") || name.ends_with(b".new")) {
                found.count += 1;
                found.first.get_or_insert_with(|| entry.path());
            }
        }
        Ok(())
    }
    let mut found = Residues::default();
    walk(system, 3, &mut found)?;
    if let Some(first) = &found.first {
        return Err(io::Error::other(format!(
            "drenagem incompleta: {} escrita(s) interrompida(s), primeira {}",
            found.count,
            first.strip_prefix(system).unwrap_or(first).display()
        )));
    }
    Ok(())
}

const STAGES: [(&[u8], &str, u64); 3] = [
    (
        b"headless: storage handler ready with vold",
        "storage.handler.ready",
        12,
    ),
    (
        b"headless: main idle, phase 600, no resumed activity",
        "activity.idle.confirmed",
        12,
    ),
    (
        b"headless: observed USER_UNLOCKED for user 0",
        "user.unlock.observed",
        45,
    ),
];

// The pinned SystemServer posts idle after storage readiness and registers
// the receiver on its main queue before requesting the boot transition.
fn wait_for_user(
    file: &mut File,
    pid: u32,
    control: &UnixStream,
    mut mark: impl FnMut(&'static str) -> io::Result<()>,
) -> io::Result<()> {
    use std::time::Instant;
    let mut next = 0;
    let until = |index: usize| Instant::now() + Duration::from_secs(STAGES[index].2);
    readiness::observe(file, pid, Some(control), until(0), |line, deadline| {
        if line.starts_with(b"Exception in thread \"main\" ") {
            return Err(io::Error::other("main terminated before unlock"));
        }
        if let Some(index) = STAGES.iter().position(|stage| stage.0 == line) {
            if index != next {
                return Err(io::ErrorKind::InvalidData.into());
            }
            mark(STAGES[index].1)?;
            next += 1;
            if next == STAGES.len() {
                return Ok(true);
            }
            *deadline = until(next);
        }
        Ok(false)
    })?;
    let state = fd_events::poll_one(
        fd_events::Interest {
            fd: control.as_fd(),
            read: true,
            write: false,
        },
        Some(Duration::ZERO),
    )?;
    if state.read || state.hangup || state.invalid || state.error {
        return Err(io::ErrorKind::ConnectionAborted.into());
    }
    Ok(())
}

impl Server {
    pub(super) fn serve(self) -> io::Result<()> {
        let Self {
            plan:
                Plan {
                    mut command,
                    mut step,
                    identity,
                    cache,
                    dispatch,
                    trace,
                },
            logs,
            store,
            binding,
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
        let output = log(&logs, "managed.stdout")?;
        let mut reader = matches!(step, Step::Select(_))
            .then(|| log_reader(&logs, "managed.stdout", &output))
            .transpose()?;
        command.stdout(output).stderr(log(&logs, "managed.stderr")?);
        binding.checked(&store)?;
        let mut child = Running(command.spawn()?);
        drop(command);
        if trace {
            child_sample::record(&logs, &mut child, ChildEvent::ManagedStarted)?;
        }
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
                b'P' | b'T' if op[0] == b'P' || step.releasable() => {
                    if services::request(&mut control, &mut child, true, op[0])? {
                        return if op[0] == b'T' {
                            Ok(())
                        } else {
                            Err(io::Error::other("unexpected SystemServer withdrawal"))
                        };
                    }
                }
                action => {
                    use std::io::{Seek, SeekFrom};
                    let byte = step.advance(action)?;
                    if action == b'V' {
                        if trace {
                            child_sample::record(&logs, &mut child, ChildEvent::ServerPreflight)?;
                        }
                        dispatch.preflight()?;
                        reader
                            .as_mut()
                            .ok_or(io::ErrorKind::InvalidData)?
                            .seek(SeekFrom::End(0))?;
                        if trace {
                            child_sample::mark(&logs, "direct.request")?;
                        }
                    }
                    let stdin = child.0.stdin.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
                    if action == b'V' {
                        // One write: selector and the record's identity frames.
                        stdin.write_all(&[&[byte][..], &identity].concat())?;
                    } else {
                        stdin.write_all(&[byte])?;
                    }
                    if action == b'S' {
                        // Gate OUT: the framework's own sequence must end in
                        // sys.powerctl, and the drain is checked apart from it.
                        let value = await_power(&logs, &mut child)?;
                        verify_drained(&logs.join("session/data/system"))?;
                        if trace {
                            child_sample::mark(&logs, "session.drain.completed")?;
                        }
                        // A closed diagnostic pipe must not suppress the
                        // controller's acknowledgement of a verified drain.
                        let _ = writeln!(
                            io::stderr(),
                            "managed: framework shutdown {value}, drain verified"
                        );
                    }
                    if action == b'V' {
                        let mut file = reader.take().ok_or(io::ErrorKind::InvalidData)?;
                        wait_for_user(&mut file, child.0.id(), &control, |event| {
                            if trace {
                                child_sample::mark(&logs, event)?;
                            }
                            Ok(())
                        })?;
                        if child.0.try_wait()?.is_some() {
                            return Err(io::ErrorKind::BrokenPipe.into());
                        }
                        dispatch.unlock()?;
                    }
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
    fn milestones_in_one_read_are_ordered_and_complete() -> io::Result<()> {
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let path = std::env::temp_dir().join(format!("server-{:032x}", u128::from_ne_bytes(nonce)));
        let (control, _owner) = UnixStream::pair()?;
        let mut file = File::create_new(&path)?;
        for (order, complete) in [
            ("012", true),
            ("021", true),
            ("0012", true),
            ("12", true),
            ("012", false),
            ("01", true),
        ] {
            use std::io::Seek;
            file.set_len(0)?;
            file.rewind()?;
            for (i, n) in order.bytes().enumerate() {
                file.write_all(STAGES[(n - b'0') as usize].0)?;
                if complete || i + 1 != order.len() {
                    file.write_all(b"\n")?;
                }
            }
            let mut child = crate::platforms::process::sealed("/usr/bin/true").spawn()?;
            let mut seen = vec![];
            let result = wait_for_user(&mut File::open(&path)?, child.id(), &control, |event| {
                seen.push(event);
                Ok(())
            });
            child.wait()?;
            if complete && order == "012" {
                result?;
                assert_eq!(seen, STAGES.map(|s| s.1));
            } else {
                assert!(result.is_err(), "{order}");
                assert!(!seen.contains(&"user.unlock.observed"));
            }
        }
        fs::remove_file(path)
    }

    #[test]
    fn controller_loss_cancels_server_wait() -> io::Result<()> {
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let path = std::env::temp_dir().join(format!("cancel-{:032x}", u128::from_ne_bytes(nonce)));
        let mut file = File::create_new(&path)?;
        let (control, owner) = UnixStream::pair()?;
        let mut child = Running(
            crate::platforms::process::sealed("/bin/sleep")
                .arg("3")
                .spawn()?,
        );
        let close = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            drop(owner)
        });
        let result = wait_for_user(&mut file, child.0.id(), &control, |_| {
            panic!("unexpected stage")
        });
        close.join().unwrap();
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::ConnectionAborted);
        assert!(child.0.try_wait()?.is_none());
        fs::remove_file(path)
    }

    #[test]
    fn input_is_one_shot_and_interactive_only() -> io::Result<()> {
        for n in [5, 9] {
            let mut step = Step::Select(n);
            assert!(step.advance(b'D').is_err());
            assert!(step.window_input().is_err());
            assert_eq!(step.advance(b'V')?, n);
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
                step: Step::Select(9),
                identity: catalog::Entry::identity(VisualFixture::Counter.app())?,
                cache: Some(Default::default()),
                dispatch: Default::default(),
                trace: false,
            },
            logs: PathBuf::new(),
            store: PathBuf::new(),
            binding: Default::default(),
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
        for n in [4, 6, 10, 12] {
            assert!(Step::Select(n).advance(b'V').is_err());
        }
        let mut step = Step::Select(5);
        assert!(step.advance(b'Q').is_err());
        assert_eq!(step.advance(b'V').unwrap(), 5);
        assert!(step.advance(b'V').is_err());
        assert_eq!(step.advance(b'Q').unwrap(), b'P');
        assert_eq!(step, Step::Drained);
        assert!(step.releasable());
        assert!(step.advance(b'Q').is_err());
        assert!(step.advance(b'V').is_err());
        assert_eq!(step.advance(b'S').unwrap(), SHUTDOWN);
        assert_eq!(step, Step::Shutdown);
        assert!(step.releasable());
        assert!(step.advance(b'S').is_err());
        // Installation has no private controller and is released directly.
        assert!(Step::Stop.releasable() && Step::Stop.advance(b'S').is_err());
        assert!(!Step::Select(5).releasable() && !Step::Window.releasable());
    }

    #[test]
    fn interrupted_journals_fail_the_drain() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("aether-drain-{}", std::process::id()));
        let users = root.join("users/0");
        fs::create_dir_all(&users)?;
        fs::write(root.join("packages.list"), b"")?;
        fs::write(root.join("packages.xml.reservecopy"), b"")?;
        verify_drained(&root)?;
        fs::write(users.join("settings.xml.new"), b"")?;
        let error = verify_drained(&root).unwrap_err().to_string();
        assert!(error.contains("users/0/settings.xml.new"), "{error}");
        fs::remove_file(users.join("settings.xml.new"))?;
        fs::write(root.join("packages.list.tmp"), b"")?;
        assert!(verify_drained(&root).is_err());
        fs::remove_dir_all(&root)
    }
}
