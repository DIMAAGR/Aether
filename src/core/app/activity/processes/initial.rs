//! Bind package, display and permissions before assigning the live PID.
use super::*;

/// Inputs owned by the visual session, separate from package metadata.
pub(in crate::core::app::activity) struct VisualProfile {
    pub display: DisplayConfiguration,
    pub inherited_locales: String,
    pub global_sequence: i32,
    pub gender: GrammaticalGender,
    pub device_density: i32,
    pub activity_sequence: i32,
    pub ident: i32,
    pub low_ram: bool,
    pub night_mode_power_save: bool,
    pub shell_visible: bool,
}

/// The worker PID is unknown until spawn. No handles are valid before the
/// activity endpoint is registered in this session.
pub(in crate::core::app::activity) struct InitialActivity {
    pub(in super::super) facades: crate::android::facades::Profile,
    pub(in super::super) packages: PackageAuthority,
    pub(in super::super) display: DisplayConfiguration,
    pub(in super::super) bind: BindApplication,
    pub(in super::super) launch: LaunchActivity,
    pub(in super::super) settings: (ProviderInfo, SettingsAuthority),
    pub(in super::super) permissions: Permissions,
}

impl InitialActivity {
    pub(in crate::core::app::activity) fn prepare(
        profile: VisualProfile,
        permissions: Permissions,
        packages: PackageAuthority,
        info: ApplicationInfo,
        changes: CompatChanges,
        session: regime::SessionSettings,
    ) -> io::Result<Self> {
        let uid = u32::try_from(info.uid).map_err(|_| io::ErrorKind::InvalidData)?;
        let [installed] = packages.packages.as_slice() else {
            return Err(io::ErrorKind::PermissionDenied.into());
        };
        let manifest = &installed.manifest;
        if installed.state.app_id != info.uid || !permissions.installed_for(uid, &manifest.package)
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let regime::SessionSettings {
            facades,
            binding,
            provider: settings,
        } = session;
        if profile.global_sequence <= 0 || profile.activity_sequence <= 0 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // Fresh visual session, no SIM configuration or asset updates.
        // No unfiltered global configuration crosses into the app.
        let mut config = Configuration {
            locales: profile.inherited_locales,
            seq: profile.global_sequence,
            font_scale: binding.font_scale,
            font_weight_adjustment: binding.font_weight_adjustment,
            grammatical_gender: profile.gender.for_app(
                info.uid,
                binding.system_terms_enabled,
                &permissions,
            )?,
            ..Default::default()
        };
        config.apply_locales(binding.system_locales.as_deref(), binding.force_rtl)?;
        config.apply_visual_policy(
            binding.has_soft_input,
            binding.ui_mode_type,
            binding.night_mode,
            profile.night_mode_power_save,
        )?;
        let (start_elapsed_millis, start_uptime_millis) = start_millis()?;
        let compat = CompatibilityInfo::for_device(profile.device_density, &info, &changes)?;
        let layout = profile
            .display
            .initial_layout(config, profile.activity_sequence)?;
        let window = layout.window_info();
        let bind = BindApplication {
            providers: crate::android::package::app_info::binding_providers(manifest, &info)?,
            package_name: manifest.package.clone(),
            process_name: (info.process_name.as_ref())
                .unwrap_or(&manifest.package)
                .clone(),
            info,
            changes,
            compat,
            config: layout.global,
            services: Vec::new(),
            core_settings: binding.core,
            start_uptime_millis,
            start_elapsed_millis,
        };
        let launch = initial_launch(
            manifest,
            &bind,
            profile.ident,
            profile.low_ram,
            profile.shell_visible,
            layout.activity,
            window,
        )?;
        Ok(Self {
            packages,
            facades,
            display: profile.display,
            bind,
            launch,
            settings,
            permissions,
        })
    }

    /// Report only the public projection. Never log user settings values.
    pub(super) fn log_plan(&self) {
        let compat = &self.bind.compat;
        println!(
            "quickcore · compatibilidade · densidade do aplicativo {} dpi · escala {}",
            compat.application_density, compat.application_scale
        );
        println!(
            "quickcore · coreSettings · {} entradas para o vínculo · provedor {}",
            self.bind.core_settings.len(),
            self.settings.0.authority.as_deref().unwrap_or_default()
        );
        let config = &self.launch.override_config;
        println!(
            "quickcore · vínculo e lançamento preparados · {}×{} dp · {} dpi · origem visível={}",
            config.screen_width_dp,
            config.screen_height_dp,
            config.density_dpi,
            self.launch.referrer.is_some()
        );
    }

    pub(super) fn check_worker(&self, app: AdmittedApp) -> io::Result<()> {
        Start::check_visual(
            app,
            &self.bind,
            &self.launch,
            &self.settings.0,
            &self.permissions,
        )
    }

    #[cfg(test)]
    pub(in super::super) fn spawn(self, prepared: PreparedWorker) -> io::Result<(Worker, Start)> {
        self.spawn_observed(prepared, None, None)
    }
    pub(super) fn may_use_network(&self) -> io::Result<bool> {
        let uid = u32::try_from(self.bind.info.uid).map_err(|_| io::ErrorKind::InvalidData)?;
        let answer = self.permissions.check(Some(INTERNET), uid, 0, uid)?;
        Ok(answer == crate::android::permissions::PERMISSION_GRANTED)
    }
    pub(super) fn spawn_observed(
        self,
        mut prepared: PreparedWorker,
        record: Option<&Record>,
        code_server: Option<&visual::neighbors::CodeServer>,
    ) -> io::Result<(Worker, Start)> {
        let app = prepared.app;
        self.check_worker(app)?;
        if crate::core::contracts::activity::start_sequence(prepared.sequence).is_none() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        prepared.command.env(WAIT_FOR_ACTIVITY, "1");
        // r1 gives AID_INET to a process whose package holds INTERNET.
        if self.may_use_network()? {
            grant_network(&mut prepared.command)?;
        }
        if let Some(server) = code_server {
            grant_neighbor_code(&mut prepared.command, server)?;
        }
        let mut worker = timed_result("open.worker_spawn", 0, || prepared.spawn_observed(record))?;
        worker.require_live()?;
        let mut start = Start::visual(
            app,
            worker.child.0.id(),
            worker.sequence,
            self.bind,
            self.launch,
            self.settings,
            self.permissions,
        )?;
        start.packages = Some(self.packages);
        start.profile = Some(self.facades);
        Ok((worker, start))
    }
}
