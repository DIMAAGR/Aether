//! Binder channels of an installed visual opening. Preparing a socket
//! transfers no permission to start a process or publish a service.
use super::*;
use crate::android::activity::authority::FinishRequest;
use crate::android::{
    binder::{self, FixturePrincipal as Principal, ManagerChannel},
    display::PrivateDisplay,
};
use crate::platforms::stages::{self, timed};
use std::sync::{Arc, mpsc::Receiver};

#[path = "angle.rs"]
mod angle;
#[path = "presenter.rs"]
pub(in super::super) mod presenter;

pub(in super::super) struct Session<'a> {
    pub(in super::super) component_use: Option<super::super::regime::ComponentUse<'a>>,
    pub(in super::super) store: &'a Path,
    pub(in super::super) logs: &'a Path,
    pub(in super::super) trace: bool,
    pub(in super::super) measure: bool,
    pub(in super::super) compositor_timeout: Duration,
    pub(in super::super) drain_timeout: Duration,
}

type Participant = (UnixStream, Principal, Option<[OwnedFd; 2]>);

struct Direct {
    participants: Vec<Participant>,
    display: (usize, PrivateDisplay),
    manager: ManagerChannel,
    properties: UnixStream,
}

struct Clients {
    opening: app_worker::OpeningChannels,
    ready: Receiver<()>,
    manager: Command,
    silent: [UnixStream; 2],
}

/// Own the private snapshots until all readers and the broker have joined.
fn run(
    mut launch: app_worker::DirectLaunch<'_>,
    session: Session<'_>,
    preview: Option<(UnixStream, Option<UnixStream>)>,
    iosurface: Option<Arc<crate::platforms::iosurface_hub::IosurfaceHub>>,
    ready_worker: impl FnOnce(u32, FinishRequest, File) -> io::Result<()>,
) -> io::Result<()> {
    let profile = launch.facades();
    let arrivals = launch.arrivals();
    let (launch, mut display) = launch.reserve()?;
    let vsync = display.collect_vsync_on_drop()?;
    let display = match preview {
        Some((endpoint, input)) => display.with_preview(endpoint, input)?,
        None => display,
    };
    let display = match &iosurface {
        Some(hub) => display.with_iosurface_hub(Arc::clone(hub)),
        None => display,
    };
    let ios_port = iosurface.as_ref().map(|hub| hub.send_port());
    let logs = session.logs;
    let projection = stage(logs, session.trace)?;
    if session.trace {
        log(logs, "activation.jsonl")?;
        stages::attach(log(logs, "stages.jsonl")?)?;
    }
    log(logs, "regime.json")?.write_all(
        Regime::QuickCore
            .manifest_with_offers(&profile.offers().map(|(name, _)| name).collect::<Vec<_>>())
            .as_bytes(),
    )?;
    let (
        domain,
        Clients {
            manager,
            ready,
            opening,
            silent: [audio, media],
        },
    ) = Direct::prepare(display, logs, arrivals)?;
    let open = move || {
        std::thread::scope(|scope| {
            // The scope joins both services even if launch unwinds or the
            // ANGLE join fails. Wake their reads while peers may still live.
            struct StopAudio([UnixStream; 2]);
            impl Drop for StopAudio {
                fn drop(&mut self) {
                    for channel in &self.0 {
                        let _ = channel.shutdown(std::net::Shutdown::Both);
                    }
                }
            }
            let mut provider = None;
            let stop = StopAudio([audio.try_clone()?, media.try_clone()?]);
            let silent = scope.spawn(move || crate::android::audio::serve_silent(audio, media));
            let activity = launch.open(
                session.store,
                logs,
                &projection,
                opening,
                session.trace,
                || {
                    let (client, server) = UnixStream::pair()?;
                    provider = Some(scope.spawn(move || {
                        angle::acquire(server, logs, session.store, session.trace, ios_port)
                    }));
                    Ok(client)
                },
            );
            let operation = activity.and_then(|activity| {
                activity.serve(
                    session.trace.then_some(logs),
                    session.compositor_timeout,
                    session.drain_timeout,
                    |pid, finish, input| {
                        if let Some(pending) = session.component_use {
                            pending.commit(session.store)?;
                        }
                        ready_worker(pid, finish, input)
                    },
                )
            });
            // The command or worker has released its socket on every path.
            // Unused channels wake on EOF without touching the SDK.
            let release = match provider {
                None => Ok(()),
                Some(thread) => thread
                    .join()
                    .map_err(|_| io::Error::other("ANGLE supervisor"))?
                    .and_then(|child| match child {
                        Some(child) => child.wait_success("ANGLE", session.drain_timeout),
                        None => Ok(()),
                    }),
            };
            drop(stop);
            let silent = silent
                .join()
                .map_err(|_| io::Error::other("silent audio services"))?;
            if let Err(error) = silent {
                // A closed diagnostic sink must not replace the launch result.
                let _ = writeln!(io::stderr(), "audio: silent services ended: {error}");
            }
            operation.and(release)
        })
    };
    // SAFETY: the owning session retains its clones until the broker joins.
    let result = unsafe {
        domain.supervise(logs, session.trace, session.measure, move || {
            let child = app_worker::start_service(manager, logs, "servicemanager")?;
            with_manager(child, ready, Duration::from_secs(12), open)
        })
    };
    result.and(vsync.finish())
}

fn stage(logs: &Path, trace: bool) -> io::Result<app_snapshot::Projection> {
    timed("session.snapshot", || snapshot::create(logs, snapshot::Role::System))?;
    let projection = timed("session.apex", || {
        reuse::measure(trace, logs, "apex", || role_apex::stage(logs))
    })?;
    timed("session.boot_files", || boot_files::direct(logs))?;
    Ok(projection)
}

pub(in super::super) fn start_allocator(logs: &Path, client: UnixStream) -> io::Result<Running> {
    let profile =
        Service::profile("hal_graphics_allocator_default").ok_or(io::ErrorKind::InvalidInput)?;
    let mut command = Service::command(&profile, None, logs, client)?;
    let (signal, owner) = registration_pair()?;
    command.arg("--registered").stdin(Stdio::null());
    process::inherit_adapter_endpoint(&mut command, owner);
    let mut child = app_worker::start_service(command, logs, "graphics-allocator")?;
    timed("open.allocator_ready", || registration(signal))?;
    if child.0.try_wait()?.is_some() {
        return Err(io::ErrorKind::NotConnected.into());
    }
    Ok(child)
}

fn registration_pair() -> io::Result<(UnixStream, UnixStream)> {
    let (signal, owner) = UnixStream::pair()?;
    // Configure while still connected. A fast publisher can already have
    // closed its end by the time spawn returns.
    signal.set_read_timeout(Some(Duration::from_secs(12)))?;
    Ok((signal, owner))
}

fn registration(mut signal: UnixStream) -> io::Result<()> {
    let mut marker = [0; 1];
    signal.read_exact(&mut marker)?;
    if marker != *b"G" || signal.read(&mut marker)? != 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

fn with_manager(
    mut child: Running,
    ready: Receiver<()>,
    timeout: Duration,
    consume: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    use std::sync::mpsc::RecvTimeoutError;
    timed("session.servicemanager_ready", || ready.recv_timeout(timeout)).map_err(|err| {
        match err {
            RecvTimeoutError::Timeout => io::Error::new(io::ErrorKind::TimedOut, "servicemanager.ready: tempo esgotado"),
            RecvTimeoutError::Disconnected => io::Error::new(io::ErrorKind::NotConnected, "servicemanager.ready: canal encerrado antes da prontidão (consulte servicemanager.stderr com -l)"),
        }
    })?;
    if let Some(status) = child.0.try_wait()? {
        return Err(io::Error::new(
            io::ErrorKind::NotConnected,
            format!("servicemanager: {status}"),
        ));
    }
    consume().and(child.stop("servicemanager"))
}

impl Direct {
    fn prepare(
        display: PrivateDisplay,
        logs: &Path,
        arrivals: Option<Receiver<binder::Arrival>>,
    ) -> io::Result<(Self, Clients)> {
        let app = display
            .windows
            .as_ref()
            .ok_or(io::ErrorKind::PermissionDenied)?
            .app;
        if !display.active() {
            return Err(io::ErrorKind::NotConnected.into());
        }
        let mut participants = Vec::new();
        let mut pair = |role, notification| -> io::Result<(usize, UnixStream)> {
            let (server, client) = UnixStream::pair()?;
            let index = participants.len();
            participants.push((server, role, notification));
            Ok((index, client))
        };
        let notify = fd_events::pipe(true)?;
        let reader = notify[0].try_clone()?;
        let (_, manager) = pair(Principal::ServiceManager, Some(notify))?;
        let (index, activity) = pair(Principal::HostedActivity(app), None)?;
        let (_, worker) = pair(Principal::VisualProbe(app), None)?;
        let (_, installd) = pair(Principal::Installd, None)?;
        let (_, vold) = pair(Principal::Vold, None)?;
        let (_, allocator) = pair(Principal::GraphicsAllocator, None)?;
        let (_, audio) = pair(Principal::AudioServer, None)?;
        let (_, media) = pair(Principal::MediaServer, None)?;
        let (server, address) = UnixStream::pair()?;
        let (property, properties) = UnixStream::pair()?;
        let mut channel = ManagerChannel::new(server);
        channel.arrivals = arrivals;
        let ready = channel.subscribe();
        let profile = Service::profile("servicemanager").ok_or(io::ErrorKind::InvalidInput)?;
        let mut command = Service::command(&profile, None, logs, manager)?;
        Service::manager_endpoints(&mut command, reader, address, properties);
        let confinement = app_worker::hosted_base(crate::platforms::runtime::root(), logs)?;
        command
            // env_clear removes the Darwin temporary directory hint. Use the
            // same canonical directory the Core resolved for this profile.
            .env(
                "TMPDIR",
                crate::platforms::memory::file::temporary_directory()?,
            )
            .env(app_worker::CONFINEMENT, confinement.text())
            .stdin(Stdio::null());

        Ok((
            Self {
                participants,
                display: (index, display),
                manager: channel,
                properties: property,
            },
            Clients {
                opening: app_worker::OpeningChannels {
                    activity,
                    installd,
                    vold,
                    worker,
                    allocator,
                },
                manager: command,
                ready,
                silent: [audio, media],
            },
        ))
    }

    /// # Safety
    /// This session alone owns the property files. Keep sizes fixed and
    /// export only read-only views until the scoped broker has returned.
    unsafe fn supervise(
        self,
        logs: &Path,
        trace: bool,
        measure: bool,
        consume: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<()> {
        binder::hosted_visual_app(
            self.participants.iter().map(|p| p.1),
            [Principal::ServiceManager].into_iter(),
            Some(&self.display),
            false,
        )?
        .ok_or(io::ErrorKind::PermissionDenied)?;
        // SAFETY: the session owner retains the fixed-size clones through join.
        let readiness =
            timed("session.properties", || unsafe { snapshot::visual_readiness(logs) })?;
        let control = if trace || measure {
            Some(binder::SessionControl::Observe {
                output: trace.then(|| log(logs, "authority.stderr")).transpose()?,
                startup: measure.then(|| log(logs, "startup.txt")).transpose()?,
                count: std::env::var_os("AETHER_BINDER_COUNT").as_deref() == Some("1".as_ref()),
            })
        } else {
            None
        };
        let (evaluator, policy) = timed("session.policy", || binder_policy::direct(logs))?;
        let result = std::thread::scope(move |scope| {
            let broker = scope.spawn(move || {
                binder::supervise(
                    policy,
                    self.participants,
                    Some((self.manager, readiness)),
                    vec![(self.properties, Principal::ServiceManager)],
                    Some(self.display),
                    None,
                    control,
                )
            });
            // Consume all client ends before joining, including on spawn failure.
            let operation = consume();
            let transport = broker
                .join()
                .map_err(|_| io::Error::other("direct Binder broker"))?;
            operation.and(transport)
        });
        result.and(evaluator.finish(Duration::from_secs(3)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::{activity::authority::WindowReservation, display::DisplayConfiguration};
    #[test]
    fn channels_follow_the_reservation_and_cancel_without_a_manager() -> io::Result<()> {
        let app = VisualFixture::Counter.app();
        let display =
            || crate::display::private_display(DisplayConfiguration::new(1360, 768, 240)?);
        let logs = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        assert!(Direct::prepare(display()?, &logs, None).is_err());
        let mut panel = display()?;
        let windows = WindowReservation::reserve(app, &mut panel)?;
        let (mut domain, clients) = Direct::prepare(panel, &logs, None)?;
        assert_eq!(
            binder::hosted_visual_app(
                domain.participants.iter().map(|p| p.1),
                [Principal::ServiceManager].into_iter(),
                Some(&domain.display),
                false
            )?,
            Some(app)
        );
        let properties = domain
            .participants
            .iter()
            .map(|p| p.2.is_some())
            .collect::<Vec<_>>();
        assert_eq!(
            properties,
            [true, false, false, false, false, false, false, false]
        );
        let Clients {
            manager: command,
            ready,
            opening:
                app_worker::OpeningChannels {
                    activity,
                    installd,
                    vold,
                    worker,
                    allocator,
                },
            silent: [audio, media],
        } = clients;
        let args = command
            .get_args()
            .map(|s| s.to_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            &args[..5],
            &[
                "__hosted",
                "linux-launch",
                "binder-service-manager",
                "--no-trace",
                "remote"
            ]
        );
        let descriptors = args[5..]
            .iter()
            .map(|n| n.parse::<i32>().unwrap())
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(descriptors.len(), 4);
        assert_eq!(args.len(), 9);
        let [
            manager,
            host,
            visual,
            install,
            storage,
            graphics,
            sound,
            player,
        ] = domain.participants.as_mut_slice()
        else {
            panic!("unexpected topology")
        };
        assert!(matches!(manager.1, Principal::ServiceManager));
        assert!(matches!(host.1,Principal::HostedActivity(a) if a==app));
        assert!(matches!(visual.1,Principal::VisualProbe(a) if a==app));
        assert!(matches!(install.1, Principal::Installd));
        assert!(matches!(storage.1, Principal::Vold));
        assert!(matches!(graphics.1, Principal::GraphicsAllocator));
        assert!(matches!(sound.1, Principal::AudioServer));
        assert!(matches!(player.1, Principal::MediaServer));
        for (mut client, server) in [
            (activity, host),
            (worker, visual),
            (installd, install),
            (vold, storage),
            (allocator, graphics),
            (audio, sound),
            (media, player),
        ] {
            server.0.set_read_timeout(Some(Duration::from_secs(1)))?;
            client.write_all(b"x")?;
            server.0.read_exact(&mut [0])?;
        }
        drop(command);
        // Failure must precede the evaluator and every worker.
        visual_request::with_installed_code(|store, _, _| {
            // SAFETY: this private fixture has no property areas to map.
            let result =
                unsafe { domain.supervise(store, false, false, || panic!("unexpected consumer")) };
            assert!(matches!(result,Err(e) if e.kind()==io::ErrorKind::NotFound));
            assert!(!store.join("policy.stderr").exists());
            Ok(())
        })?;
        assert!(windows.configuration().is_err());
        assert!(ready.recv().is_err());
        Ok(())
    }

    #[test]
    #[ignore = "requires pinned property, framework and role APEX artifacts"]
    fn direct_files_match_consumers() -> io::Result<()> {
        visual_request::with_installed_code(|store, lease, _| {
            let (scratch, _stderr) = diagnostics::Scratch::new(&store.join("direct"))?;
            let logs = scratch.work.clone();
            let projection = stage(&logs, false)?;
            let base = logs.join("session");
            for path in [
                "data/system/ifw/aether.xml",
                "mutable-properties.txt",
                "dev/__properties__/u:object_r:default_prop:s0",
                "data/rollback",
            ] {
                assert!(!base.join(path).try_exists()?);
            }
            assert!(fs::read_dir(base.join("data/system"))?.next().is_none());
            let manifest = fs::read_to_string(base.join("manifest.txt"))?;
            let mut published = std::collections::HashSet::new();
            let mut system_stats = 0;
            for row in manifest.lines() {
                let mut fields = row.split_ascii_whitespace();
                let kind = fields.next().unwrap();
                let name = fields.next().unwrap();
                match kind {
                    "dir" | "file" | "alias" => {
                        if name == "/data/system" {
                            assert_eq!(row, "dir /data/system 1000 1000");
                            assert!(!published.contains(name));
                        }
                        published.insert(name);
                    }
                    "fs" => {
                        assert!(published.contains(name), "statfs before export: {name}");
                        system_stats += usize::from(name == "/data/system");
                    }
                    _ => panic!("unexpected snapshot row {kind}"),
                }
            }
            assert_eq!(system_stats, 1);
            let framework = fs::read_to_string(base.join("system/etc/vintf/manifest.xml"))?;
            assert!(!framework.contains("<hal"));
            let device = fs::read_to_string(base.join("vendor/etc/vintf/manifest.xml"))?;
            assert!(device.contains("IAllocator/default") && !device.contains("health"));
            // SAFETY: the private fixture keeps fixed-size clones through drop,
            // with only this thread able to update readiness.
            let mut ready = unsafe { snapshot::visual_readiness(&logs)? };
            assert_ne!(
                ready.set(b"media.metrics.enabled", b"0", false, |_| Ok(true)),
                0
            );
            ready.update(true)?;
            let _storage = internal_vold(store, lease.binding, &logs, UnixStream::pair()?.0)?;
            let apk = File::open(store.join("data/app/~~slot").join(format!(
                "{}-slot/base.apk",
                VisualFixture::Counter.app().package()
            )))?;
            app_snapshot::create(&logs, &apk, std::iter::empty(), &[], &projection)?;
            snapshot::set_time_zone(&logs)?;
            let areas = logs.join("app-session/dev/__properties__");
            let reader = crate::android::properties::PropertyReader::open(areas)?;
            assert_eq!(
                reader.checked_value("servicemanager.ready")?.as_deref(),
                Some("true")
            );
            assert!(reader.checked_value("media.metrics.enabled")?.is_none());
            let zone = reader.checked_value("persist.sys.timezone")?;
            assert!(fs::read_link("/etc/localtime")?.ends_with(zone.unwrap()));
            Ok(())
        })
    }

    #[test]
    fn registration_requires_exactly_one_marker() -> io::Result<()> {
        for bytes in [b"G".as_slice(), b"", b"V", b"GG"] {
            let (receiver, mut sender) = registration_pair()?;
            sender.write_all(bytes)?;
            drop(sender);
            let result = registration(receiver);
            if bytes == b"G" {
                result?;
            } else {
                assert!(result.is_err());
            }
        }
        Ok(())
    }

    #[test]
    fn manager_must_publish_and_survive_until_release() -> io::Result<()> {
        use std::sync::mpsc::channel;
        let child = || {
            crate::platforms::process::sealed("/bin/sleep")
                .arg("30")
                .spawn()
                .map(Running)
        };
        let (tx, rx) = channel();
        let err = with_manager(child()?, rx, Duration::ZERO, || panic!()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        assert!(err.to_string().contains("tempo esgotado"));
        drop(tx);
        let (tx, rx) = channel();
        drop(tx);
        let err = with_manager(child()?, rx, Duration::from_secs(1), || panic!()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotConnected);
        assert!(err.to_string().contains("canal encerrado"));
        let mut dead = Running(crate::platforms::process::sealed("/usr/bin/true").spawn()?);
        dead.0.wait()?;
        let published = || {
            let (tx, rx) = channel();
            tx.send(()).unwrap();
            rx
        };
        let err = with_manager(dead, published(), Duration::ZERO, || panic!()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotConnected);
        with_manager(child()?, published(), Duration::from_secs(1), || Ok(()))
    }
}
