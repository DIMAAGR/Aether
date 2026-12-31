//! Hosted visual worker. The binary, code, sequence and private data roots
//! are bound by the caller before either of the process endpoints is used.
use super::{
    binder_domain::{child_sample, log, stream},
    binder_policy::Running,
    *,
};
use crate::android::binder::Arrival;
use crate::android::{
    activity::{
        authority::{
            AppLanguages, Documents, FinishRequest, Start, StartedProcess, VisualHost,
            WindowReservation, initial_launch,
        },
        bind::BindApplication,
        configuration::{CompatibilityInfo, Configuration, GrammaticalGender},
        transaction::LaunchActivity,
    },
    display::{DisplayConfiguration, PrivateDisplay},
    package::{
        authority::PackageAuthority,
        parcel_info::{ApplicationInfo, ProviderInfo},
        system_config::CompatChanges,
    },
    permissions::Permissions,
    settings::SettingsAuthority,
};
use crate::platforms::stages::{self, timed_result};
use crate::platforms::{confinement, unix_rights};
use std::os::unix::net::UnixDatagram;
#[cfg(test)]
use std::os::unix::process::ExitStatusExt;
use std::os::{
    fd::{AsFd, BorrowedFd, OwnedFd},
    unix::ffi::OsStrExt,
};

// Keep the raw child fields accessible to this facade's protocol tests,
// without granting sibling modules a way to manufacture a worker.
#[path = "processes/mod.rs"]
mod processes;
pub(super) use processes::{
    DirectLaunch, InitialActivity, ManagedWorker, OpeningChannels, SharedStorage, VisualProfile,
    hosted_base, installd_command, start_service,
};
#[cfg(test)]
use processes::{PreparedWorker, Worker, killed, test_profile as profile};

/// The worker applies this profile to itself before loading the linker.
pub(super) const CONFINEMENT: &str = "AETHER_HOST_CONFINEMENT";

/// Gives `profile` to a hosted child. An environment built from nothing has no
/// Darwin temporary directory hint, so the child also gets the canonical
/// directory that the Core resolved for this profile.
pub(super) fn confine(command: &mut Command, profile: &confinement::Profile) -> io::Result<()> {
    command
        .env(
            "TMPDIR",
            crate::platforms::memory::file::temporary_directory()?,
        )
        .env(CONFINEMENT, profile.text());
    Ok(())
}

pub(super) const WAIT_FOR_ACTIVITY: &str = "AETHER_HOST_WAIT_FOR_ACTIVITY";
const RUN_ACTIVITY: u8 = b'R';
use crate::core::constants::android::permission::INTERNET;

// One byte on the existing private stdin pipe, before the linker. Never
// buffer bytes intended for the guest or give it a second control channel.
pub(super) fn wait_for_activity(input: impl Read) -> io::Result<()> {
    expect_control_byte(input, RUN_ACTIVITY)
}

/// The words a killed app is reported with. The kernel ends it at the limit, so
/// a peak below that has another cause.
pub(super) const KILLED: &str = "encerrado pelo macOS";

/// `System.exit(0)` or `Process.killProcess` of its own process.
pub(super) const ENDED: &str = "encerrado pelo próprio aplicativo";

#[cfg(test)]
mod reconstrucao_stop {
    use super::*;

    #[test]
    fn status_is_not_proof_of_a_stop_request() -> io::Result<()> {
        binder_policy::check_stop_reply(|child, control| {
            ManagedWorker {
                worker: Worker {
                    sequence: 15,
                    limit_mb: None,
                    child,
                },
                control,
                interactive: false,
            }
            .supervise()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sleeper(sequence: u64) -> PreparedWorker {
        let mut command = crate::platforms::process::sealed("/bin/sleep");
        command.arg("15");
        PreparedWorker {
            command,
            sequence,
            app: VisualFixture::Counter.app(),
        }
    }

    #[test]
    fn a_killed_app_is_explained_and_other_endings_are_not() -> io::Result<()> {
        let lost = || io::Error::from(io::ErrorKind::NotConnected);
        let plain = lost().to_string();
        for (signal, explained) in [(None, false), (Some(libc::SIGTERM), false), (Some(9), true)] {
            let worker = sleeper(12).spawn()?;
            if let Some(signal) = signal {
                // SAFETY: this test owns the child and has not reaped it.
                assert_eq!(unsafe { libc::kill(worker.child.0.id() as i32, signal) }, 0);
            }
            let error = worker.explain(lost());
            assert_eq!(error.kind(), io::ErrorKind::NotConnected);
            if explained {
                assert!(error.to_string().starts_with(KILLED), "{error}");
                assert!(error.to_string().contains("com SIGKILL"), "{error}");
            } else {
                assert_eq!(error.to_string(), plain);
            }
        }
        for (code, ended) in [("0", true), ("3", false)] {
            let mut own = sleeper(12);
            own.command = crate::platforms::process::sealed("/bin/sh");
            own.command.args(["-c", &format!("exit {code}")]);
            let error = own.spawn()?.explain(lost());
            assert_eq!(error.to_string() == ENDED, ended, "{code}: {error}");
        }
        assert!(killed(2048, Some(2048)).contains("limite de 2048 MB"));
        assert!(killed(100, Some(2048)).contains("pico de 100 MB"));
        Ok(())
    }

    #[test]
    fn the_memory_limit_ends_a_program_and_keeps_its_command() -> io::Result<()> {
        // Doubles a string until macOS ends it, unless it stops at `most`.
        let run = |most: u32| {
            let mut command = crate::platforms::process::sealed("/usr/bin/perl");
            command
                .env_clear()
                .env("WORD", "kept")
                .current_dir("/usr")
                .args(["-e", "use Cwd; print \"$ENV{WORD} \".getcwd; my @a; for my $i (1..$ARGV[0]) { push @a, chr(65+$i%26) x (1<<20) }"])
                .arg(most.to_string())
                .stdout(Stdio::piped());
            process::limit_memory(&mut command, 256)?;
            let output = command.spawn()?.wait_with_output()?;
            Ok::<_, io::Error>((output.status, output.stdout))
        };
        let (status, text) = run(20)?;
        assert!(status.success(), "{status}");
        assert_eq!(text, b"kept /usr");
        assert_eq!(run(600)?.0.signal(), Some(libc::SIGKILL));
        let mut absent = crate::platforms::process::sealed("/nonexistent/program");
        process::limit_memory(&mut absent, 256)?;
        assert_eq!(
            absent.spawn().err().map(|e| e.kind()),
            Some(io::ErrorKind::NotFound)
        );
        Ok(())
    }

    #[test]
    fn binding_uses_one_display_and_the_live_workers_identity() -> io::Result<()> {
        use crate::android::{activity::authority::captured_start, package::inspection_for_tests};
        let manifest = inspection_for_tests::counter();
        let app = VisualFixture::Counter.app();
        let project = |display, global_sequence, activity_sequence| {
            let mut permissions = Permissions::default();
            permissions.install(10009, &manifest, None, || Ok(vec![]))?;
            let plan = captured_start();
            let profile = VisualProfile {
                display,
                inherited_locales: "en-US".into(),
                global_sequence,
                gender: GrammaticalGender {
                    application: 0,
                    developer: 0,
                },
                device_density: 160,
                activity_sequence,
                ident: plan.launch.ident,
                low_ram: false,
                night_mode_power_save: false,
                shell_visible: true,
            };
            InitialActivity::prepare(
                profile,
                permissions,
                crate::android::package::authority::captured_packages(),
                plan.bind.info,
                plan.bind.changes,
                regime::SessionSettings {
                    facades: Default::default(),
                    binding: crate::android::settings::core_settings::captured_binding(),
                    provider: plan.settings.unwrap(),
                },
            )
        };
        let now = |clock| -> io::Result<i64> {
            let (s, n) = process::clock_time(clock)?;
            crate::core::foundation::time::clock_millis(s, n)
        };
        let uptime = now(process::Clock::Monotonic)?;
        let elapsed = now(process::Clock::BootTime)?;
        let original = DisplayConfiguration::new(1080, 2400, 420)?;
        let reference = captured_start();
        assert!(
            matches!(project(original, 0, 1), Err(e) if e.kind() == io::ErrorKind::InvalidInput)
        );
        assert!(
            matches!(project(original, 1, -1), Err(e) if e.kind() == io::ErrorKind::InvalidInput)
        );
        let prepare = |display| {
            project(
                display,
                reference.bind.config.seq,
                reference.launch.override_config.seq,
            )
        };
        let initial = prepare(original)?;
        assert_eq!(initial.launch.config, reference.launch.config);
        assert_eq!(
            initial.launch.override_config,
            reference.launch.override_config
        );
        assert_eq!(initial.bind.config, reference.bind.config);
        assert_eq!(initial.bind.config.grammatical_gender, 0);
        assert_eq!(initial.launch.config.grammatical_gender, 0);
        assert_eq!(initial.launch.override_config.grammatical_gender, 0);
        assert_eq!(initial.bind.compat, reference.bind.compat);
        assert_eq!(initial.launch.window, reference.launch.window);
        assert_eq!(initial.launch.info, reference.launch.info);
        assert!(
            (uptime..=now(process::Clock::Monotonic)?).contains(&initial.bind.start_uptime_millis)
        );
        assert!(
            (elapsed..=now(process::Clock::BootTime)?).contains(&initial.bind.start_elapsed_millis)
        );
        // An invalid executable path would produce a spawn error if the check
        // were delayed until Start::visual had an actual child PID.
        for change in [
            (|s: &mut InitialActivity| s.bind.info.uid += 1) as fn(&mut InitialActivity),
            |s| s.launch.info.component.exported = false,
            |s| s.launch.info.component.application.target_sdk_version += 1,
            |s| s.launch.intent.component = None,
            |s| s.settings.0.authority = None,
            |s| s.permissions = Permissions::default(),
        ] {
            let mut invalid = prepare(original)?;
            change(&mut invalid);
            let command = PreparedWorker {
                command: Command::new("/dev/null/app"),
                ..sleeper(17)
            };
            assert!(
                matches!(invalid.spawn(command), Err(e) if e.kind() == io::ErrorKind::PermissionDenied)
            );
        }
        visual_request::with_installed_code(|store, lease, code| {
            let owner = [7; 16];
            private_files::publish(&lease.root, b"identity", &owner, false)?;
            let (launch, display) =
                DirectLaunch::new(prepare(original)?, code, lease, owner, [17, 18])?.reserve()?;
            let (client, _peer) = UnixStream::pair()?;
            assert!(launch.installd(&store.join("data"), client).is_err());
            let (client, _peer) = UnixStream::pair()?;
            let command = launch.installd(store, client)?;
            let args = command
                .get_args()
                .map(|s| s.to_str().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(&args[..2], &["__hosted", "installd"]);
            assert_eq!(&args[5..7], &["--reopen", "--installed-receipt"]);
            assert_eq!(args[8], app.digest());
            let [binder, data, proof] = [2, 3, 7].map(|i| args[i].parse::<i32>().unwrap());
            assert!(binder != data && binder != proof && data != proof);
            let (client, _peer) = UnixStream::pair()?;
            assert!(launch.installd(store, client).is_err());
            drop(command);
            assert!(launch.receipt.register(&lease.root).is_err());
            drop(display);
            Ok(())
        })?;
        for revoke in [false, true] {
            visual_request::with_installed_code(|store, lease, code| {
                let owner = [7; 16];
                private_files::publish(&lease.root, b"identity", &owner, false)?;
                let launch = DirectLaunch::new(prepare(original)?, code, lease, owner, [17, 18])?;
                let (launch, display) = launch.reserve()?;
                assert_eq!(display.view().configuration(), Some(original));
                let publication = display.windows.as_ref().unwrap();
                assert_eq!(publication.app, app);
                if revoke {
                    display.revocation().revoke();
                }
                let data = store.join("data").metadata()?;
                let mut sender = launch.receipt.issue()?;
                sender.write_all(b"ICE1")?;
                sender.write_all(&data.dev().to_le_bytes())?;
                sender.write_all(&data.ino().to_le_bytes())?;
                drop(sender);
                let mut prepared = false;
                // Only the installed code exists. No CE/DE directories,
                // projection files or channels may be created by this attempt.
                let paths = include_str!(
                    "../../../../tests/differential/activity-system-server-classpath.lock"
                );
                let manifest = paths
                    .lines()
                    .filter_map(|row| row.split_whitespace().nth(1))
                    .map(|path| {
                        format!(
                            "file {path} {} 1000 1000 0644\nfs {path} 1\n",
                            "0".repeat(64)
                        )
                    })
                    .collect::<String>();
                let projection = app_snapshot::Projection::freeze(&manifest)?;
                let logs = store.join("absent");
                let expected = if revoke {
                    io::ErrorKind::NotConnected
                } else {
                    io::ErrorKind::UnexpectedEof
                };
                let (activity, mut broker) = UnixStream::pair()?;
                broker.shutdown(std::net::Shutdown::Write)?;
                broker.set_read_timeout(Some(Duration::from_secs(2)))?;
                let outcome = launch.start(
                    store,
                    &logs,
                    &projection,
                    || {
                        prepared = true;
                        Ok((activity, UnixStream::pair()?.0, sleeper(11).spawn()?.child))
                    },
                    false,
                    || panic!("premature endpoints"),
                );
                assert!(matches!(outcome,Err(e) if e.kind()==expected));
                assert_eq!(prepared, !revoke);
                if !revoke {
                    let mut identity = [0; 4];
                    broker.read_exact(&mut identity)?;
                    assert_eq!(u32::from_le_bytes(identity), std::process::id());
                }
                assert!(matches!(
                    publication.plan.try_recv(),
                    Err(std::sync::mpsc::TryRecvError::Disconnected)
                ));
                assert!(publication.registered.send(()).is_err());
                assert!(!logs.exists());
                Ok(())
            })?;
        }
        let mut wrong = sleeper(17);
        wrong.app = VisualFixture::Input.app();
        assert!(prepare(original)?.spawn(wrong).is_err());
        assert!(prepare(original)?.spawn(sleeper(0)).is_err());
        let (mut worker, mut start) = initial.spawn(sleeper(17))?;
        let pid = worker.child.0.id();
        assert_eq!((start.pid, start.start_seq), (pid, 17));
        let rotated = DisplayConfiguration::new(1600, 900, 240)?;
        let mut grant = crate::display::private_display(rotated)?;
        assert!(start.prepare_windows(app, &mut grant, false).is_err());
        let (other, mut alternate) = prepare(rotated)?.spawn(sleeper(18))?;
        assert_eq!(alternate.pid, other.child.0.id());
        assert_ne!(alternate.pid, pid);
        assert_eq!(alternate.bind.config.density_dpi, 240);
        assert_eq!(alternate.bind.config, alternate.launch.config);
        alternate.prepare_windows(app, &mut grant, false)?;
        worker.child.0.kill()?;
        worker.child.0.wait()?;
        assert_eq!(
            worker.require_live().unwrap_err().kind(),
            io::ErrorKind::NotConnected
        );
        Ok(())
    }

    #[test]
    fn managed_worker_reports_liveness_and_the_collected_stop_signal() -> io::Result<()> {
        let (control, mut client) = UnixStream::pair()?;
        client.set_read_timeout(Some(Duration::from_secs(5)))?;
        let managed = ManagedWorker {
            worker: sleeper(11).spawn()?,
            control,
            interactive: false,
        };
        assert_eq!(managed.id() as u32, managed.worker.child.0.id());
        let monitor = std::thread::spawn(move || managed.supervise());
        client.write_all(b"PT")?;
        let mut status = [0; 4];
        client.read_exact(&mut status)?;
        assert_eq!(i32::from_le_bytes(status), i32::MAX);
        client.read_exact(&mut status)?;
        assert_eq!(i32::from_le_bytes(status), -libc::SIGTERM);
        monitor.join().unwrap()
    }

    #[test]
    fn direct_worker_requires_one_release_after_supervisor_handoff() -> io::Result<()> {
        let mut input = &[RUN_ACTIVITY, 42][..];
        wait_for_activity(&mut input)?;
        assert_eq!(input, &[42]);
        assert_eq!(
            wait_for_activity(&[][..]).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
        assert_eq!(
            wait_for_activity(&b"T"[..]).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        for accept in [false, true] {
            let mut command = crate::platforms::process::sealed("/bin/cat");
            command.stdin(Stdio::piped()).stdout(Stdio::piped());
            let mut worker = PreparedWorker {
                command,
                ..sleeper(11)
            }
            .spawn()?;
            let result = worker.release_activity(|_| {
                if accept {
                    Ok(())
                } else {
                    Err(io::ErrorKind::PermissionDenied.into())
                }
            });
            assert_eq!(result.is_ok(), accept);
            let mut output = Vec::new();
            worker
                .child
                .0
                .stdout
                .take()
                .unwrap()
                .read_to_end(&mut output)?;
            assert!(worker.child.0.wait()?.success());
            assert_eq!(output, if accept { vec![RUN_ACTIVITY] } else { vec![] });
            assert!(
                worker
                    .release_activity(|_| panic!("duplicate handoff"))
                    .is_err()
            );
        }
        Ok(())
    }

    #[test]
    fn failed_handoff_preserves_the_committed_component_use_boundary() -> io::Result<()> {
        use crate::{android::package::settings, linux::verity::IntegrityEnvironment};
        visual_request::with_installed_code(|_, lease, code| {
            let app = code.app();
            let volume = &lease.root;
            for name in [b"anchor".as_slice(), b"objects"] {
                private_files::make_directory(volume, name)?;
            }
            let mut store = IntegrityEnvironment::create(
                private_files::open_directory(volume, b"anchor")?,
                private_files::open_directory(volume, b"objects")?,
            )?;
            let owner = store.identity();
            let (packages, users) = settings::stopped_installation(app, false);
            for (path, bytes) in [
                (b"/data/system/packages.xml".as_slice(), &packages),
                (
                    b"/data/system/users/0/package-restrictions.xml".as_slice(),
                    &users,
                ),
            ] {
                store.replace(path, bytes, 0o660)?;
                store.replace(&[path, b".reservecopy"].concat(), bytes, 0o660)?;
            }
            drop(store);
            let state = || volume::released(|| package_cache::installed_state(volume, owner, app));
            let initial = state()?;
            assert!(initial.package.stopped);
            for commit in [false, true] {
                // The child closes the only reading end before acknowledging
                // readiness, but stays alive during the supervisor handoff.
                let mut command = crate::platforms::process::sealed("/bin/sh");
                command.args(["-c", "exec 0<&-; printf R; exec /bin/sleep 15"]);
                command.stdin(Stdio::piped()).stdout(Stdio::piped());
                let mut worker = PreparedWorker {
                    command,
                    ..sleeper(11)
                }
                .spawn()?;
                let mut ready = [0; 1];
                worker
                    .child
                    .0
                    .stdout
                    .as_mut()
                    .unwrap()
                    .read_exact(&mut ready)?;
                assert_eq!(ready, [b'R']);
                assert!(worker.child.0.try_wait()?.is_none());
                let error = worker
                    .release_activity(|_| {
                        if !commit {
                            return Err(io::ErrorKind::PermissionDenied.into());
                        }
                        package_cache::component_used(lease, owner, app, &initial)
                    })
                    .unwrap_err();
                assert_eq!(
                    error.kind(),
                    if commit {
                        io::ErrorKind::BrokenPipe
                    } else {
                        io::ErrorKind::PermissionDenied
                    }
                );
                let mut expected = initial.clone();
                expected.package.stopped = !commit;
                assert_eq!(state()?, expected);
                assert!(
                    worker
                        .release_activity(|_| panic!("duplicate handoff"))
                        .is_err()
                );
                worker.child.stop("failed handoff fixture")?;
            }
            // A lost marker does not roll back or authorize reuse of first use.
            assert_eq!(
                volume::released(|| package_cache::component_used(lease, owner, app, &initial))
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::PermissionDenied
            );
            let mut expected = initial;
            expected.package.stopped = false;
            assert_eq!(state()?, expected);
            Ok(())
        })
    }

    #[test]
    fn storage_children_must_be_live_until_their_own_stop() -> io::Result<()> {
        let mut installer = sleeper(11).spawn()?.child;
        let mut storage = sleeper(12).spawn()?.child;
        installer.stop("installd")?;
        assert_eq!(
            installer.stop("installd").unwrap_err().kind(),
            io::ErrorKind::NotConnected
        );
        assert!(storage.0.try_wait()?.is_none());
        storage.0.kill()?;
        storage.0.wait()?;
        assert_eq!(
            storage.stop("vold").unwrap_err().kind(),
            io::ErrorKind::NotConnected
        );
        Ok(())
    }

    #[test]
    fn failed_activity_opening_reaps_the_worker_without_announcing_it() -> io::Result<()> {
        use io::ErrorKind::{NotConnected, PermissionDenied, UnexpectedEof};
        let timeout = Duration::from_secs(2);
        let app = VisualFixture::Counter.app();
        for (wrong_pid, seq, dead, expected) in [
            (true, 11, false, PermissionDenied),
            (false, 12, false, PermissionDenied),
            (false, 11, true, NotConnected),
            (false, 11, false, UnexpectedEof),
        ] {
            let mut worker = sleeper(11).spawn()?;
            let pid = worker.child.0.id();
            let queue = crate::platforms::fd_events::ReadQueue::new()?;
            assert!(
                process::watch_child(
                    &queue,
                    &mut worker.child.0,
                    std::time::Instant::now(),
                    timeout
                )?
                .is_none()
            );
            if dead {
                worker.child.0.kill()?;
                worker.child.0.wait()?;
            }
            let mut start = crate::android::activity::authority::captured_start();
            start.pid = pid + u32::from(wrong_pid);
            start.start_seq = seq;
            start.bind.services.clear();
            let mut display =
                crate::display::private_display(DisplayConfiguration::new(1080, 2400, 420)?)?;
            start.prepare_windows(app, &mut display, false)?;
            let (channel, mut peer) = UnixStream::pair()?;
            peer.shutdown(std::net::Shutdown::Write)?;
            peer.set_read_timeout(Some(timeout))?;
            let error = worker
                .serve(
                    start,
                    app,
                    || VisualHost::prepare(app, channel, UnixStream::pair()?.0),
                    timeout,
                    timeout,
                    |_, _, _| panic!("not ready"),
                )
                .unwrap_err();
            assert_eq!(error.kind(), expected, "{error:?}");
            if expected == UnexpectedEof {
                let mut identity = [0; 4];
                std::io::Read::read_exact(&mut peer, &mut identity)?;
                assert_eq!(u32::from_le_bytes(identity), std::process::id());
            } else {
                assert_eq!(std::io::Read::read(&mut peer, &mut [0])?, 0);
            }
            assert!(display.windows.take().unwrap().registered.send(()).is_err());
            assert_eq!(queue.wait(1, Some(timeout))?[0].exit_pid, Some(pid));
        }
        Ok(())
    }

    #[test]
    fn only_the_matching_destroyed_activity_can_stop_its_live_worker() -> io::Result<()> {
        use crate::android::activity::authority::captured_drain;
        let mut worker = sleeper(12).spawn()?;
        let pid = worker.child.0.id();
        assert_eq!(
            worker
                .stop_after_drain(captured_drain(pid))
                .unwrap_err()
                .kind(),
            io::ErrorKind::PermissionDenied
        );
        worker.sequence = 11;
        assert_eq!(
            worker
                .stop_after_drain(captured_drain(pid + 1))
                .unwrap_err()
                .kind(),
            io::ErrorKind::PermissionDenied
        );
        assert!(worker.child.0.try_wait()?.is_none());
        worker.stop_after_drain(captured_drain(pid))?;
        assert_eq!(
            worker.child.0.try_wait()?.unwrap().signal(),
            Some(libc::SIGTERM)
        );
        assert!(worker.stop_after_drain(captured_drain(pid)).is_err());
        Ok(())
    }

    #[test]
    fn grants_deny_other_environments_and_write_only_app_data() -> io::Result<()> {
        let mut id = [0; 8];
        process::entropy(&mut id)?;
        let root = std::env::temp_dir()
            .canonicalize()?
            .join(format!("aether-grants-{:016x}", u64::from_le_bytes(id)));
        let logs = root.join("target/differential/activity-0123.scratch/session");
        let store = root.join("essentials/apps/installed-dev.aether.probes.counter/volume");
        fs::create_dir_all(&logs)?;
        fs::create_dir_all(&store)?;
        let text = profile(&root, &logs, &store, "dev.aether.probes.counter", None)?
            .text()
            .to_owned();
        fs::remove_dir_all(&root)?;
        let target = root.join("target");
        let differential = target.join("differential");
        let line = |rule: &str, filter: &str, path: &Path| {
            format!("({rule} ({filter} \"{}\"))", path.display())
        };
        let order = |a: &str, b: &str| text.find(a).unwrap() < text.find(b).unwrap();
        let read_target = line("allow file-read*", "subpath", &target);
        let essentials = root.join("essentials");
        let read_essentials = line("allow file-read*", "subpath", &essentials);
        let deny = line(
            "deny file-read* file-write*",
            "subpath",
            &essentials.join("apps"),
        );
        let own_data = line(
            "allow file-read* file-write*",
            "subpath",
            &store.join("data/data/dev.aether.probes.counter"),
        );
        // Later SBPL rules win: the denial follows the broad read and the
        // app's own grants follow the denial.
        assert!(order(&read_essentials, &deny) && order(&deny, &own_data));
        for (kind, denied) in [("prefix", "activity-"), ("subpath", "suites")] {
            let deny = line(
                "deny file-read* file-write*",
                kind,
                &differential.join(denied),
            );
            assert!(order(&read_target, &deny));
        }
        assert!(text.contains(&line("allow file-read*", "subpath", &logs)));
        let writes: Vec<_> = text
            .lines()
            .filter(|l| l.contains("file-write*") && l.starts_with("(allow"))
            .collect();
        // The app's two private directories and its anonymous backings.
        assert_eq!(writes.len(), 3, "{writes:#?}");
        assert!(
            writes
                .iter()
                .any(|l| l.contains("/data/user_de/0/dev.aether.probes.counter\""))
        );
        assert!(
            writes
                .iter()
                .any(|l| l.contains("(prefix") && l.contains("/aether-vm.\""))
        );
        assert!(text.contains("(allow file-read* file-write-data (literal \"/dev/null\"))"));
        assert!(!text.contains(&store.join("data/system").display().to_string()));
        Ok(())
    }

    /// The sandbox of the Mac draws the same line as the guest volume, for a
    /// process that forgets the volume and names the paths itself.
    #[test]
    #[ignore = "spawns confined copies of the test binary"]
    fn a_confined_worker_reaches_only_its_part_of_the_shared_storage() {
        use crate::platforms::private_files;
        const CHILD: &str = "AETHER_STORAGE_CONFINEMENT_CHILD";
        const APP: &str = "org.example";
        if let Some(root) = std::env::var_os(CHILD) {
            let root = std::path::PathBuf::from(root);
            let all_files = std::env::var_os("AETHER_APP_ALL_FILES").is_some();
            let token = std::env::var("AETHER_STORAGE_TOKEN").ok();
            let storage = SharedStorage {
                root: root.join("Storage"),
                all_files,
                later: token.is_some().then(|| UnixDatagram::pair().unwrap().0),
            };
            let logs = root.join("target/differential/logs");
            let store = root.join("essentials/apps/own/volume");
            let text = profile(&root, &logs, &store, APP, Some(&storage)).unwrap();
            confinement::apply(text.text()).unwrap();
            let user = storage.root.join("0");
            let refused = |result: io::Result<()>| {
                result.is_err_and(|error| error.raw_os_error() == Some(libc::EPERM))
            };
            let write = |path: &str| fs::write(user.join(path), b"x");
            let read = |path: &str| fs::read(user.join(path)).map(drop);
            if let Some(token) = token {
                // The rule alone opens nothing, and the process cannot make
                // the token or change it for another folder.
                assert!(refused(read("Download/file")));
                assert!(confinement::offer(&user).is_err());
                let other = if token.starts_with('0') { "1" } else { "0" };
                let forged = format!("{other}{}", &token[1..]);
                let elsewhere = token.replace("confined-", "confinee-");
                assert_ne!(elsewhere, token);
                let elsewhere = std::ffi::CString::new(elsewhere).unwrap();
                assert!(confinement::accept(&elsewhere).is_err());
                assert!(confinement::accept(&std::ffi::CString::new(forged).unwrap()).is_err());
                assert!(refused(read("Download/file")));
                confinement::accept(&std::ffi::CString::new(token).unwrap()).unwrap();
            }
            let all_files = all_files || storage.later.is_some();
            // As the guest volume goes down, one directory at a time.
            assert!(refused(File::open(&storage.root).map(drop)));
            let mut place = private_files::open_search_root(&storage.root).unwrap();
            for part in ["0", "Android", "data", APP] {
                private_files::entry(&place, part.as_bytes()).unwrap();
                place = private_files::open_directory(&place, part.as_bytes()).unwrap();
            }
            for base in ["data", "obb"] {
                write(&format!("Android/{base}/{APP}/own")).unwrap();
                assert!(refused(read(&format!("Android/{base}/org.other/secret"))));
                assert!(refused(write(&format!("Android/{base}/org.other/new"))));
                assert!(refused(
                    fs::read_dir(user.join("Android").join(base)).map(drop)
                ));
            }
            fs::create_dir(user.join("Android/media").join(APP)).unwrap();
            write(&format!("Android/media/{APP}/own")).unwrap();
            for shared in [read("Download/file"), write("Download/new")] {
                assert_eq!(shared.is_ok(), all_files);
            }
            assert_eq!(fs::read_dir(&user).is_ok(), all_files);
            assert_eq!(read("Android/media/org.other/file").is_ok(), all_files);
            assert!(refused(fs::write(storage.root.join("beside"), b"x")));
            assert!(refused(fs::read_dir(&root).map(drop)));
            println!("confined storage ok");
            return;
        }
        let mut id = [0; 16];
        process::entropy(&mut id).unwrap();
        let name = format!("confined-storage-{:032x}", u128::from_ne_bytes(id));
        let root = std::env::temp_dir().canonicalize().unwrap().join(name);
        for (all_files, later) in [(false, false), (true, false), (false, true)] {
            for directory in [
                "target/differential/logs",
                "essentials/apps/own/volume",
                "Storage/0/Download",
                "Storage/0/Android/data/org.example",
                "Storage/0/Android/data/org.other",
                "Storage/0/Android/obb/org.example",
                "Storage/0/Android/obb/org.other",
                "Storage/0/Android/media/org.other",
            ] {
                fs::create_dir_all(root.join(directory)).unwrap();
            }
            for file in [
                "Download/file",
                "Android/media/org.other/file",
                "Android/data/org.other/secret",
                "Android/obb/org.other/secret",
            ] {
                fs::write(root.join("Storage/0").join(file), b"x").unwrap();
            }
            let mut child = crate::platforms::process::sealed(std::env::current_exe().unwrap());
            child
                .args(["--include-ignored", "--nocapture"])
                .arg("a_confined_worker_reaches_only_its_part_of_the_shared_storage")
                .env(CHILD, &root);
            if all_files {
                child.env("AETHER_APP_ALL_FILES", "1");
            }
            if later {
                let token = confinement::offer(&root.join("Storage/0")).unwrap();
                child.env("AETHER_STORAGE_TOKEN", token.to_str().unwrap());
            }
            let output = child.output().unwrap();
            fs::remove_dir_all(&root).unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && stdout.contains("confined storage ok"),
                "all={all_files} later={later}\n{stdout}\n{}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }
}
