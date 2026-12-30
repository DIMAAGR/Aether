//! Prepare the in-process topology and join its policy and broker owners.
//! The parent keeps the client endpoints until it can launch the session.
use super::*;
use crate::core::constants::environment as env_keys;
use crate::core::constants::logs as log_files;

impl Direct {
    pub(super) fn prepare(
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
        app_worker::confine(&mut command, &confinement)?;
        command.stdin(Stdio::null());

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
    pub(super) unsafe fn supervise(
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
        let readiness = timed_result("session.properties", 0, || unsafe {
            snapshot::visual_readiness(logs)
        })?;
        let control = if trace || measure {
            Some(binder::SessionControl::Observe {
                output: trace
                    .then(|| log(logs, log_files::AUTHORITY_STDERR))
                    .transpose()?,
                startup: measure.then(|| log(logs, log_files::STARTUP)).transpose()?,
                count: std::env::var_os(env_keys::BINDER_COUNT).as_deref() == Some("1".as_ref()),
            })
        } else {
            None
        };
        let (evaluator, policy) =
            timed_result("session.policy", 0, || binder_policy::direct(logs))?;
        let result = std::thread::scope(move |scope| {
            let link = stages::link();
            let broker = std::thread::Builder::new().spawn_scoped(scope, move || {
                link.run(move || {
                    binder::supervise(
                        policy,
                        self.participants,
                        Some((self.manager, readiness)),
                        vec![(self.properties, Principal::ServiceManager)],
                        Some(self.display),
                        None,
                        control,
                    )
                })
            })?;
            // Consume all client ends before joining, including on spawn failure.
            let operation = consume();
            crate::core::services::concurrency::collect_scoped(
                operation,
                [("direct Binder broker", broker)],
            )
        });
        result.and(evaluator.finish(Duration::from_secs(3)))
    }
}
