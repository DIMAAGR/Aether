use super::*;
use crate::core::constants::android::binder::FLAT_BINDER_FLAG_TXN_SECURITY_CTX;

impl VisualHost {
    pub(crate) fn prepare(
        app: AdmittedApp,
        channel: std::os::unix::net::UnixStream,
        storage: std::os::unix::net::UnixStream,
    ) -> io::Result<Self> {
        let domain = Domain::remote(channel, FixturePrincipal::HostedActivity(app))?;
        let service = HostService::connect(domain)?;
        let storage = crate::android::vold::InternalStorage::prepare(&service, storage)?;
        Ok(Self {
            app,
            service,
            storage,
        })
    }

    pub(crate) fn check(&self) -> io::Result<()> {
        self.storage.check()
    }
}

impl WindowReservation {
    pub(crate) fn configuration(
        &self,
    ) -> io::Result<crate::android::display::DisplayConfiguration> {
        self.view
            .configuration()
            .ok_or(io::ErrorKind::NotConnected.into())
    }

    pub(crate) fn reserve(
        app: AdmittedApp,
        display: &mut crate::android::display::PrivateDisplay,
    ) -> io::Result<Self> {
        if display.windows.is_some() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        if !display.active() {
            return Err(io::ErrorKind::NotConnected.into());
        }
        let (registered, ready) = std::sync::mpsc::sync_channel(1);
        let (plan, receiver) = std::sync::mpsc::sync_channel(1);
        display.windows = Some(Box::new(crate::android::display::WindowPublication {
            app,
            plan: receiver,
            registered,
        }));
        Ok(Self {
            app,
            view: display.view(),
            plan,
            ready,
        })
    }
}

impl Start {
    /// Information available before spawning the app or issuing endpoints.
    pub(crate) fn check_visual(
        app: AdmittedApp,
        bind: &BindApplication,
        launch: &LaunchActivity,
        provider: &ProviderInfo,
        permissions: &Permissions,
    ) -> io::Result<()> {
        let uid = FixturePrincipal::VisualProbe(app).uid();
        if !bind.services.is_empty() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if bind.package_name != app.package()
            || !valid_application(uid, bind, launch)
            || !permissions.installed_for(uid, app.package())
            || bind.info.target_sdk_version != i32::from(app.target_sdk())
            || launch.info.component.application.target_sdk_version != bind.info.target_sdk_version
            || launch.info.component.item.name.as_deref() != Some(app.launcher())
            || !launch.info.component.enabled
            || !launch.info.component.exported
            || provider.authority.as_deref() != Some("settings")
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }

    /// Hosted visual worker with the pinned preinstalled font assets. r1
    /// Typeface.setSystemFontMap(null) constructs the map in the app. Do
    /// not import a reference FD or Binder handles from another domain.
    pub(crate) fn visual(
        app: AdmittedApp,
        pid: u32,
        sequence: u64,
        bind: BindApplication,
        launch: LaunchActivity,
        settings: (ProviderInfo, SettingsAuthority),
        permissions: Permissions,
    ) -> io::Result<Self> {
        let start_seq = crate::core::contracts::activity::start_sequence(sequence)
            .ok_or(io::ErrorKind::InvalidInput)?;
        if pid == 0 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Self::check_visual(app, &bind, &launch, &settings.0, &permissions)?;
        let start = Self {
            uid: FixturePrincipal::VisualProbe(app).uid(),
            pid,
            start_seq,
            bind,
            launch,
            profile: None,
            packages: None,
            font_map: None,
            display: None,
            actions: None,
            languages: None,
            documents: Documents::default(),
            compositor_registered: None,
            settings: Some(settings),
            permissions,
            user_choices: UserChoices::default(),
            shared_storage: None,
            open_storage: None,
            spawn: None,
            wake: None,
            others: None,
            background: false,
            later_actions: None,
            pages: None,
        };
        start.host_principal(app)?;
        Ok(start)
    }

    /// Both sides of the private channel are assigned by the supervisor.
    /// No worker-supplied role or service name is accepted here.
    pub(crate) fn host_principal(&self, app: AdmittedApp) -> io::Result<FixturePrincipal> {
        if !self.valid_target()
            || !self.permissions.installed_for(self.uid, app.package())
            || self.bind.package_name != app.package()
            || self.uid != FixturePrincipal::VisualProbe(app).uid()
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(FixturePrincipal::HostedActivity(app))
    }

    pub(super) fn check_window_start(&self) -> io::Result<()> {
        if !self.valid_target() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if self.bind.services.iter().any(|(name, _)| name == "window") {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        Ok(())
    }

    pub(crate) fn bind_windows(
        &mut self,
        reservation: WindowReservation,
        animations_disabled: bool,
    ) -> io::Result<()> {
        self.check_window_start()?;
        self.host_principal(reservation.app)?;
        if self.display.is_some() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let configuration = reservation.configuration()?;
        let disconnect = reservation.view.disconnect_reader()?;
        // WindowManagerService.getCurrentAnimatorScale and WindowManager.fixScale.
        // The session supplies the effective power policy, never an app value.
        let animator_scale = if animations_disabled {
            0.0
        } else {
            let (_, settings) = self.settings.as_ref().ok_or(io::ErrorKind::NotConnected)?;
            settings.animator_duration_scale()?.clamp(0., 20.).abs()
        };
        let windows = crate::android::display::window_manager::HostedWindows::prepare(
            self,
            configuration,
            animator_scale,
        )?;
        // Capacity one, sole sender consumed here. No waiting for the
        // compositor on the worker's admission path.
        reservation
            .plan
            .try_send(Box::new(windows))
            .map_err(|_| io::ErrorKind::BrokenPipe)?;
        self.display = Some((reservation.view, disconnect));
        self.compositor_registered = Some(reservation.ready);
        Ok(())
    }

    pub(super) fn check_display(&self) -> io::Result<()> {
        if self
            .display
            .as_ref()
            .is_some_and(|(view, _)| view.configuration().is_none())
        {
            return Err(io::ErrorKind::NotConnected.into());
        }
        Ok(())
    }

    pub(super) fn wait_for_compositor(&mut self, timeout: Duration) -> io::Result<()> {
        let ready = self
            .compositor_registered
            .take()
            .ok_or(io::ErrorKind::NotConnected)?;
        crate::core::contracts::completion::receive_once(
            ready,
            timeout,
            io::ErrorKind::BrokenPipe,
        )
    }

    /// Run on the activity endpoint's thread. The supervisor owns the
    /// worker and receives the stop capability only after all publications.
    pub(crate) fn serve_visual(
        mut self,
        connect: impl FnOnce() -> io::Result<VisualHost>,
        app: AdmittedApp,
        compositor_timeout: Duration,
        drain_timeout: Duration,
        ready: impl FnOnce(FinishRequest) -> io::Result<()>,
    ) -> io::Result<DrainedActivity> {
        if compositor_timeout.is_zero() || drain_timeout.is_zero() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.check_window_start()?;
        if self.compositor_registered.is_none() || self.settings.is_none() {
            return Err(io::ErrorKind::NotConnected.into());
        }
        self.check_display()?;
        let profile = self.profile.ok_or(io::ErrorKind::NotConnected)?;
        let packages = self.packages.as_ref().ok_or(io::ErrorKind::NotConnected)?;
        if let Some(launch_proc) = self.launch.info.component.process_name.as_deref()
            && launch_proc != self.bind.process_name
        {
            // Android AMS starts the launcher's declared android:process and
            // binds only providers targeting that process.
            let providers = packages.providers_in(&self.bind.info, launch_proc)?;
            launch_proc.clone_into(&mut self.bind.process_name);
            self.bind.providers = providers;
        }
        if let Some(resolved) = packages
            .packages
            .first()
            .and_then(|installed| installed.libraries.as_ref())
            .map(|libraries| libraries.resolved())
            .filter(|resolved| !resolved.is_empty())
        {
            // Android 15 r1 ActivityManagerService uses STOCK_PM_FLAGS
            // (GET_SHARED_LIBRARY_FILES) when populating AppBindData.appInfo
            // so LoadedApk creates the shared-library ClassLoader.
            app_info::apply_shared_libraries(&mut self.bind.info, resolved);
            app_info::apply_shared_libraries(&mut self.launch.info.component.application, resolved);
            for provider in &mut self.bind.providers {
                app_info::apply_shared_libraries(&mut provider.component.application, resolved);
            }
        }
        let host = self.register(connect, app)?;
        let mut owner = ActivityAuthority::new(&host.service, self);
        owner.storage = Some(&host.storage);
        let finish = owner.arm_finish(drain_timeout)?;
        owner.publish_window(compositor_timeout)?;
        owner.offer_display()?;
        host.service
            .add_service("package", PACKAGE_NODE, Stability::System, FLAT_BINDER_FLAG_TXN_SECURITY_CTX as i32)?;
        owner
            .start
            .bind
            .services
            .push(("package".into(), Binder::Local(PACKAGE_NODE)));
        host.service
            .add_service("display", DISPLAY_NODE, Stability::System, FLAT_BINDER_FLAG_TXN_SECURITY_CTX as i32)?;
        // The CE grant is already held for this app. Offer the local node
        // in the ordinary service cache without starting a user controller.
        for (name, node) in [("user", USER_NODE)].into_iter().chain(profile.offers()) {
            host.service
                .add_service(name, node, Stability::System, FLAT_BINDER_FLAG_TXN_SECURITY_CTX as i32)?;
            owner
                .start
                .bind
                .services
                .push((name.into(), Binder::Local(node)));
        }
        if owner.start.shared_storage.is_some() {
            host.service.add_service(
                "storagestats",
                STORAGE_STATS_NODE,
                Stability::System,
                FLAT_BINDER_FLAG_TXN_SECURITY_CTX as i32,
            )?;
        }
        // StorageManager uses the bound process cache. The private node
        // needs neither a global registration nor another storage owner.
        owner
            .start
            .bind
            .services
            .push(("mount".into(), Binder::Local(MOUNT_NODE)));
        owner.start.check_display()?;
        host.check()?;
        ready(finish)?;
        owner.wake_or_rest()?;
        let drained = owner.run_until_destroyed()?;
        host.check()?;
        Ok(drained)
    }

    pub(super) fn register(
        &self,
        connect: impl FnOnce() -> io::Result<VisualHost>,
        app: AdmittedApp,
    ) -> io::Result<VisualHost> {
        self.host_principal(app)?;
        let host = connect()?;
        if host.app != app {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        host.check()?;
        host.service
            .add_service("activity", ACTIVITY_MANAGER_NODE, Stability::System, FLAT_BINDER_FLAG_TXN_SECURITY_CTX as i32)?;
        host.service.add_service(
            "activity_task",
            ACTIVITY_TASK_MANAGER_NODE,
            Stability::System,
            FLAT_BINDER_FLAG_TXN_SECURITY_CTX as i32,
        )?;
        Ok(host)
    }

    pub(crate) fn holds(&self, permission: &str, uid: u32) -> bool {
        (self.permissions)
            .check(Some(permission), uid, 0, uid)
            .is_ok_and(|answer| answer == crate::android::permissions::PERMISSION_GRANTED)
    }

    pub(crate) fn valid_target(&self) -> bool {
        self.pid != 0 && valid_application(self.uid, &self.bind, &self.launch)
    }
}

// This profile has no isolated or SDK sandbox process. Check the application
// before acquiring a PID as well as when serving the live process.
pub(super) fn valid_application(uid: u32, bind: &BindApplication, launch: &LaunchActivity) -> bool {
    let component = &launch.info.component;
    let same_target = launch
        .intent
        .component
        .as_ref()
        .is_some_and(|(pkg, class)| {
            pkg == &bind.package_name
                && !class.is_empty()
                && component.item.name.as_ref() == Some(class)
        });
    app_info::APPLICATION_UIDS.contains(&uid)
        && u32::try_from(bind.info.uid).ok() == Some(uid)
        && bind.info.item.package_name.as_deref() == Some(&bind.package_name)
        && component.application.uid == bind.info.uid
        && component.application.item.package_name == bind.info.item.package_name
        && component.item.package_name == bind.info.item.package_name
        && same_target
}
