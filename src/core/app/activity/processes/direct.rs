//! A direct launch owns its display reservation until storage and code
//! are attested. The supervisor releases the worker only after handoff.
use super::*;

/// One installed opening. The lease outlives worker admission. The
/// supervisor supplies the endpoints only after installd has attested data.
pub(in crate::core::app::activity) struct DirectLaunch<'a> {
    pub(in crate::core::app::activity) languages: Option<AppLanguages>,
    pub(in crate::core::app::activity) user_choices:
        crate::android::activity::authority::UserChoices,
    pub(in crate::core::app::activity) documents: Documents,
    pub(in crate::core::app::activity) storage: Option<SharedStorage>,
    pub(in crate::core::app::activity) open_storage:
        crate::android::activity::authority::OpenStorage,
    pub(crate) actions: Option<crate::platforms::window_actions::WindowActions>,
    pub(in crate::core::app::activity) record: Option<&'a Record>,
    /// The way in for more processes of the app: each brings one channel.
    companion: Option<std::sync::mpsc::Sender<Arrival>>,
    /// The other installed apps, for an app in its container.
    pub(in crate::core::app::activity) others: Option<visual::neighbors::Neighbors>,
    /// Another app uses this session. It has no window.
    pub(in crate::core::app::activity) background: bool,
    /// What it tells the window that it may open later.
    pub(crate) later_actions: Option<crate::platforms::window_actions::WindowActions>,
    pub(crate) pages: Option<crate::android::web::Pages>,
    initial: InitialActivity,
    code: visual_request::InstalledCode,
    data: [u64; 2],
    lease: &'a volume::Lease,
    owner: [u8; 16],
}

impl<'a> DirectLaunch<'a> {
    pub(in crate::core::app::activity) fn new(
        initial: InitialActivity,
        code: visual_request::InstalledCode,
        lease: &'a volume::Lease,
        owner: [u8; 16],
        data: [u64; 2],
    ) -> io::Result<Self> {
        initial.check_worker(code.app())?;
        if identity(&lease.root)? != owner {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(Self {
            actions: None,
            languages: None,
            user_choices: Default::default(),
            open_storage: None,
            storage: None,
            documents: Documents::default(),
            record: None,
            companion: None,
            others: None,
            background: false,
            later_actions: None,
            pages: None,
            initial,
            code,
            data,
            lease,
            owner,
        })
    }

    pub(in crate::core::app::activity) fn facades(&self) -> crate::android::facades::Profile {
        self.initial.facades
    }

    pub(in crate::core::app::activity) fn window_opening(&self) -> Option<[u32; 2]> {
        self.initial.display.opening()
    }

    pub(in crate::core::app::activity) fn desktop_extent(&self) -> Option<[u32; 3]> {
        self.initial.display.desktop_extent()
    }

    pub(in crate::core::app::activity) fn app(&self) -> AdmittedApp {
        self.code.app()
    }

    /// What enters the domain once it is open: the other processes that the
    /// app declares, and other apps.
    pub(in crate::core::app::activity) fn arrivals(
        &mut self,
    ) -> Option<std::sync::mpsc::Receiver<Arrival>> {
        let info = &self.initial.bind.info;
        let declares = (self.initial.packages.packages.iter()).any(|package| {
            crate::android::package::app_info::has_other_process(&package.manifest, info)
        });
        if !declares && self.others.is_none() {
            return None;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        self.companion = match &mut self.others {
            Some(others) if !declares => {
                others.attach(sender);
                None
            }
            Some(others) => {
                others.attach(sender.clone());
                Some(sender)
            }
            None => Some(sender),
        };
        Some(receiver)
    }

    pub(in crate::core::app::activity) fn log_plan(&self) {
        self.initial.log_plan();
    }

    /// The supervisor takes the unique grant before starting the broker.
    /// This consumes the opening so no second display can be substituted.
    pub(in crate::core::app::activity) fn reserve(
        self,
    ) -> io::Result<(ReservedLaunch<'a>, PrivateDisplay)> {
        let mut display = crate::display::private_display(self.initial.display)?;
        let windows = WindowReservation::reserve(self.code.app(), &mut display)?;
        Ok((
            ReservedLaunch {
                launch: self,
                windows,
                receipt: install_receipt::Grant::default(),
            },
            display,
        ))
    }
}

pub(in crate::core::app::activity) struct ReservedLaunch<'a> {
    launch: DirectLaunch<'a>,
    windows: WindowReservation,
    // The parent worker's tests exercise the single-use handoff directly.
    // Keep the grant private to that subtree, even though the reservation
    // itself has to travel through the session coordinator.
    pub(in crate::core::app::activity::app_worker) receipt: install_receipt::Grant,
}

/// Direct session endpoints. Only the worker channel goes to the app.
pub(in crate::core::app::activity) struct OpeningChannels {
    pub(in crate::core::app::activity) worker: UnixStream,
    pub(in crate::core::app::activity) allocator: UnixStream,
    pub(in crate::core::app::activity) activity: UnixStream,
    pub(in crate::core::app::activity) installd: UnixStream,
    pub(in crate::core::app::activity) vold: UnixStream,
}

pub(in crate::core::app::activity) fn start_service(
    mut command: Command,
    logs: &Path,
    name: &str,
) -> io::Result<Running> {
    command
        .stdout(log(logs, &format!("{name}.stdout"))?)
        .stderr(log(logs, &format!("{name}.stderr"))?);
    // Drop Command and all parent copies of the inherited endpoints now.
    Ok(Running(command.spawn()?))
}

impl ReservedLaunch<'_> {
    pub(in crate::core::app::activity) fn open(
        self,
        store: &Path,
        logs: &Path,
        projection: &app_snapshot::Projection,
        channels: OpeningChannels,
        trace: bool,
        egl: impl FnOnce() -> io::Result<UnixStream>,
    ) -> io::Result<RunningActivity> {
        let binding = self.launch.lease.binding;
        let mut installer = timed_result("open.installd_spawn", 0, || {
            start_service(self.installd(store, channels.installd)?, logs, "installd")
        })?;
        self.start(
            store,
            logs,
            projection,
            || {
                let (command, signal) =
                    binder_domain::internal_vold(store, binding, logs, channels.vold)?;
                let vold = start_service(command, logs, "vold")?;
                Ok((channels.activity, signal, vold))
            },
            trace,
            move || {
                // The last storage inspection has completed, including EOF.
                // No installer authority follows the guest into its session.
                installer.stop("installd")?;
                let allocator = binder_domain::direct::start_allocator(logs, channels.allocator)?;
                Ok((channels.worker, egl()?, allocator))
            },
        )
    }

    /// Only the worker of this opening receives the producer. The app
    /// never inherits the volume root or the witness channel.
    pub(in crate::core::app::activity) fn installd(
        &self,
        store: &Path,
        client: UnixStream,
    ) -> io::Result<Command> {
        self.windows.configuration()?;
        let launch = &self.launch;
        let data = launch.lease.data(store)?;
        launch
            .code
            .verify_dispatch_target(store, &launch.lease.root, &launch.owner)?;
        let mut command = crate::platforms::process::sealed(std::env::current_exe()?);
        command
            .env_clear()
            .current_dir(crate::platforms::runtime::root())
            .args(["__hosted", "installd"])
            .stdin(Stdio::null());
        process::inherit_adapter_endpoint(&mut command, client);
        let fd = process::inherit_private_fd(&mut command, data.into());
        command
            .arg(fd.to_string())
            .arg(crate::android::installd::session_contexts())
            .args(["--reopen", "--installed-receipt"]);
        process::inherit_adapter_endpoint(&mut command, self.receipt.issue()?);
        command.arg(launch.code.app().digest());
        launch.code.inherit_external_code(&mut command)?;
        if stages::enabled() {
            command.env(stages::VARIABLE, "1");
        }
        Ok(command)
    }

    pub(in crate::core::app::activity) fn start(
        self,
        store: &Path,
        logs: &Path,
        projection: &app_snapshot::Projection,
        storage_channels: impl FnOnce() -> io::Result<(UnixStream, UnixStream, Running)>,
        trace: bool,
        endpoints: impl FnOnce() -> io::Result<(UnixStream, UnixStream, Running)>,
    ) -> io::Result<RunningActivity> {
        let Self {
            launch,
            windows,
            receipt,
        } = self;
        windows.configuration()?;
        let app = launch.code.app();
        launch.lease.binding.checked(store)?;
        let witness = receipt.register(&launch.lease.root)?;
        windows.configuration()?;
        launch.lease.binding.checked(store)?;
        launch
            .code
            .verify_dispatch_target(store, &launch.lease.root, &launch.owner)?;
        let (activity, storage, vold) = storage_channels()?;
        let host = VisualHost::prepare(app, activity, storage)?;
        // The vold channel can close or send a second marker during the
        // installd wait, projection or endpoint handoff. Each check protects
        // the next step independently, including the final spawn.
        windows.configuration()?;
        launch.lease.binding.checked(store)?;
        let (command, (allocator, installed)) = launch.code.admit_direct(
            store,
            &launch.lease.root,
            &launch.owner,
            launch.data,
            witness,
            |code| {
                let installed = code.installed();
                host.check()?;
                timed_result("open.app_projection", 0, || {
                    reuse::measure(trace, logs, "app", || {
                        let libraries =
                            visual_request::installed_libraries(&launch.lease.root, app.package())?;
                        app_snapshot::create(
                            logs,
                            installed,
                            code.splits(),
                            &libraries,
                            projection,
                        )?;
                        if launch.initial.may_use_network()?
                            && let Err(error) = app_snapshot::add_trusted_roots(logs)
                        {
                            eprintln!("activity: trusted roots of the Mac not read: {error}");
                        }
                        snapshot::set_time_zone(logs)
                    })
                })?;
                WorkerSpec {
                    log: "activity-probe",
                    logs,
                    store,
                    installed,
                    app,
                    // A single worker per fresh private domain.
                    sequence: 1,
                    counter_text: false,
                    trace,
                    storage: launch.storage.as_ref(),
                }
                .command(|| {
                    windows.configuration()?;
                    host.check()?;
                    let (binder, egl, allocator) = endpoints()?;
                    let installed = launch.companion.as_ref().map(|_| installed.try_clone());
                    Ok((binder, egl, (allocator, installed.transpose()?)))
                })
            },
        )?;
        launch.lease.binding.checked(store)?;
        windows.configuration()?;
        host.check()?;
        let code_server = launch.others.as_ref().map(|others| others.code_server());
        let (worker, mut start) =
            launch
                .initial
                .spawn_observed(command, launch.record, code_server.as_ref())?;
        if let Some((arrivals, installed)) = launch.companion.zip(installed) {
            let uid = start.uid;
            let mut companions = Companions {
                arrivals,
                logs: logs.to_owned(),
                store: store.to_owned(),
                installed,
                app,
                // Storage allowed while the app runs reaches only its first
                // process. The others get it when the app opens again.
                storage: (launch.storage.as_ref()).map(|storage| SharedStorage {
                    root: storage.root.clone(),
                    all_files: storage.all_files,
                    later: None,
                }),
                trace,
                network: start.holds(INTERNET, uid),
                code_server,
                running: Vec::new(),
            };
            start.spawn = Some(Box::new(move |sequence| companions.start(sequence)));
        }
        // The hosted product currently has no animation disable policy.
        // Running reaps the child if the compositor disappeared meanwhile.
        start.font_map = Some(system_fonts::map()?);
        start.actions = launch.actions;
        start.languages = launch.languages;
        start.user_choices = launch.user_choices;
        start.documents = launch.documents;
        start.open_storage = launch.open_storage;
        start.background = launch.background;
        start.later_actions = launch.later_actions;
        start.pages = launch.pages;
        start.others = launch.others.map(|others| Box::new(others) as _);
        start.shared_storage = (launch.storage.as_ref())
            .map(|storage| File::open(&storage.root))
            .transpose()?;
        start.bind_windows(windows, false)?;
        Ok(RunningActivity {
            worker,
            start,
            app,
            host,
            vold,
            allocator,
        })
    }
}

/// Keep the child guard with its one activity until the endpoint drains.
/// An error drops the guard without acknowledging an orderly shutdown.
pub(in crate::core::app::activity) struct RunningActivity {
    worker: Worker,
    start: Start,
    app: AdmittedApp,
    host: VisualHost,
    vold: Running,
    allocator: Running,
}

impl RunningActivity {
    pub(in crate::core::app::activity) fn serve(
        self,
        trace: Option<&Path>,
        compositor_timeout: Duration,
        drain_timeout: Duration,
        ready: impl FnOnce(u32, FinishRequest, File) -> io::Result<()>,
    ) -> io::Result<()> {
        let pid = self.worker.child.0.id();
        if let Some(logs) = trace {
            child_sample::activity(logs, "spawn", pid)?;
        }
        let mut vold = self.vold;
        self.worker.serve(
            self.start,
            self.app,
            || Ok(self.host),
            compositor_timeout,
            drain_timeout,
            ready,
        )?;
        // serve returns success only after the matching drain and child wait.
        if let Some(logs) = trace {
            child_sample::activity(logs, "reaped", pid)?;
        }
        let mut allocator = self.allocator;
        allocator.stop("graphics-allocator").and(vold.stop("vold"))
    }
}
