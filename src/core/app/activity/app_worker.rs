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
use crate::platforms::stages::{self, timed};
use crate::platforms::{confinement, unix_rights};
use std::os::unix::net::UnixDatagram;
#[cfg(test)]
use std::os::unix::process::ExitStatusExt;
use std::os::{
    fd::{AsFd, BorrowedFd, OwnedFd},
    unix::ffi::OsStrExt,
};

/// The worker applies this profile to itself before loading the linker.
pub(super) const CONFINEMENT: &str = "AETHER_HOST_CONFINEMENT";

pub(super) const WAIT_FOR_ACTIVITY: &str = "AETHER_HOST_WAIT_FOR_ACTIVITY";
const RUN_ACTIVITY: u8 = b'R';
const INTERNET: &str = "android.permission.INTERNET";

// One byte on the existing private stdin pipe, before the linker. Never
// buffer bytes intended for the guest or give it a second control channel.
pub(super) fn wait_for_activity(mut input: impl Read) -> io::Result<()> {
    let mut command = [0];
    input.read_exact(&mut command)?;
    if command != [RUN_ACTIVITY] {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

/// What every hosted worker of a session may read (ADR 079): verified
/// artifacts and this session's logs. Other sessions, other environments,
/// suite logs and external APK copies are denied. Memory backings use the
/// exclusive temporary prefix. Nothing else is writable.
pub(super) fn hosted_base(root: &Path, logs: &Path) -> io::Result<confinement::Profile> {
    let target = root.join("target").canonicalize()?;
    let differential = target.join("differential");
    let mut profile = confinement::Profile::new();
    profile.read(&target)?;
    profile.deny_prefix(&differential.join("activity-"))?;
    profile.deny(&differential.join("suites"))?;
    let essentials = root.join("essentials").canonicalize()?;
    profile.read(&essentials)?;
    profile.deny(&essentials.join("apps"))?;
    profile.read(&logs.canonicalize()?)?;
    profile.prefix(&crate::platforms::memory::file::temporary_directory()?.join("aether-vm."))?;
    Ok(profile)
}

/// QuickCore grants of one visual worker: the hosted base, and only the
/// app's own private data directories are writable.
fn profile(
    root: &Path,
    logs: &Path,
    store: &Path,
    package: &str,
    storage: Option<&SharedStorage>,
) -> io::Result<confinement::Profile> {
    let mut profile = hosted_base(root, logs)?;
    let store = store.canonicalize()?;
    profile.write(&store.join("data/data").join(package))?;
    profile.write(&store.join("data/user_de/0").join(package))?;
    if let Some(storage) = storage {
        let root = storage.root.canonicalize()?;
        let user = root.join("0");
        let android = user.join("Android");
        let media = android.join("media");
        profile.open_entry(&root)?;
        if storage.all_files {
            profile.write(&user)?;
        } else {
            profile.open_entry(&user)?;
            profile.open_entry(&android)?;
            profile.open_entry(&media)?;
            if storage.later.is_some() {
                profile.later(&user)?;
            }
        }
        let data = android.join("data");
        let obb = android.join("obb");
        for shared in [&data, &obb] {
            profile.deny(shared)?;
            profile.open_entry(shared)?;
        }
        for shared in [&data, &obb, &media] {
            profile.write(&shared.join(package))?;
        }
    }
    Ok(profile)
}

/// The storage that the apps share, and whether this one reaches all of it.
pub(super) struct SharedStorage {
    pub(super) root: std::path::PathBuf,
    pub(super) all_files: bool,
    /// The end of the worker, when the user may still allow all of it.
    pub(super) later: Option<UnixDatagram>,
}

impl SharedStorage {
    /// Open the whole storage to the running worker. Nothing of it reaches
    /// the directories that the profile denies after this grant.
    pub(super) fn opener(&mut self) -> io::Result<Box<dyn FnMut() -> io::Result<()> + Send>> {
        let user = self.root.canonicalize()?.join("0");
        let (owner, worker) = UnixDatagram::pair()?;
        owner.set_nonblocking(true)?;
        self.later = Some(worker);
        Ok(Box::new(move || {
            let token = confinement::offer(&user)?;
            owner.send(token.as_bytes_with_nul()).map(drop)
        }))
    }
}

// The admitted launch inputs are independent of who supplies the endpoints.
struct WorkerSpec<'a> {
    /// The prefix of what the process prints.
    log: &'a str,
    logs: &'a Path,
    store: &'a Path,
    installed: &'a File,
    app: AdmittedApp,
    sequence: u64,
    counter_text: bool,
    trace: bool,
    storage: Option<&'a SharedStorage>,
}

impl WorkerSpec<'_> {
    fn command<T>(
        self,
        endpoints: impl FnOnce() -> io::Result<(UnixStream, UnixStream, T)>,
    ) -> io::Result<(PreparedWorker, T)> {
        let Self {
            log: name,
            logs,
            store,
            installed,
            app,
            sequence,
            counter_text,
            trace,
            storage,
        } = self;
        let root = crate::platforms::runtime::root();
        let option = |prefix: &str| {
            PROFILE
                .lines()
                .find_map(|s| s.strip_prefix(prefix))
                .map(|p| root.join(p))
                .ok_or(io::ErrorKind::InvalidData)
        };
        let path = private_files::path_of(installed)?;
        let relative = Path::new(std::ffi::OsStr::from_bytes(&path))
            .strip_prefix(store)
            .map_err(|_| io::ErrorKind::PermissionDenied)?;
        let guest = Path::new("/").join(relative);
        if !guest.starts_with("/data/app")
            || !guest.ends_with("base.apk")
            || installed.metadata()?.nlink() != 1
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let package = app.package();
        let profile = profile(root, logs, store, package, storage)?;
        let (binder, egl, owner) = endpoints()?;
        let mut command = crate::platforms::process::sealed(std::env::current_exe()?);
        let fd = process::inherit_private_fd(&mut command, binder.into());
        let gpu = process::inherit_private_fd(&mut command, egl.into());
        command
            .current_dir(root)
            .env_clear()
            .args(["__hosted", "linux-launch", "dex-high-heap"])
            // Audit builds can record every guest call of the app.
            .args(
                (!cfg!(feature = "counter-audit")
                    || std::env::var_os("AETHER_TRACE_APP").is_none())
                .then_some("--no-trace"),
            )
            .arg("framework")
            .arg(option("--framework-assets ")?)
            .arg("activity-thread")
            .env("AETHER_TEST_ANDROID_SNAPSHOT", logs.join("app-session"))
            .env("AETHER_TEST_MANAGED_BINDER_CONTEXT_FD", fd.to_string())
            .env("AETHER_TEST_EGL_FD", gpu.to_string())
            .env("AETHER_TEST_BOOT_ID", logs.join("boot-id"))
            .env(
                "AETHER_TEST_WINDOW_MANAGER_PROFILE",
                option("--window-manager-profile ")?,
            )
            .env("AETHER_TEST_ROLE_APEX", logs.join("role-apex.tsv"))
            .env("AETHER_TEST_TETHERING_APEX", "1")
            .env(
                "AETHER_TEST_PROBE_DEVICE_DATA",
                store.join("data/user_de/0").join(package),
            )
            .env(
                "AETHER_TEST_PROBE_DATA",
                store.join("data/data").join(package),
            )
            .env("AETHER_TEST_PROBE_SEQUENCE", sequence.to_string())
            .env("AETHER_TEST_INSTALLED_HASH", app.digest())
            .env("AETHER_TEST_INSTALLED_PATH", guest)
            // Read here: the confined process does not reach the zone files.
            .env(
                "AETHER_LOG_UTC_OFFSET",
                crate::platforms::process::utc_offset().to_string(),
            )
            // env_clear removes the Darwin temporary directory hint. Use the
            // same canonical directory the Core resolved for this profile.
            .env(
                "TMPDIR",
                crate::platforms::memory::file::temporary_directory()?,
            )
            .env(CONFINEMENT, profile.text())
            .stdin(Stdio::piped())
            .stdout(log(logs, &format!("{name}.stdout"))?)
            .stderr(log(logs, &format!("{name}.stderr"))?);
        let splits = app.splits();
        if !splits.is_empty() {
            let splits: Vec<_> = splits
                .iter()
                .map(|split| format!("{}={}", split.name, split.digest))
                .collect();
            command.env("AETHER_TEST_INSTALLED_SPLITS", splits.join(","));
        }
        if app.external() {
            let code = process::inherit_private_fd(&mut command, installed.try_clone()?.into());
            command.env("AETHER_HOST_INSTALLED_CODE_FD", code.to_string());
        }
        if app.is(VisualFixture::Counter) && counter_text {
            command.env("AETHER_TEST_COUNTER_TEXT", "1");
        }
        if let Some(storage) = storage {
            command.env("AETHER_APP_STORAGE", &storage.root);
            if storage.all_files {
                command.env("AETHER_APP_ALL_FILES", "1");
            } else if let Some(later) = &storage.later {
                let fd = process::inherit_private_fd(&mut command, later.try_clone()?.into());
                command.env("AETHER_APP_STORAGE_LATER_FD", fd.to_string());
            }
        }
        if trace {
            command.env(stages::VARIABLE, "1");
            command.env("AETHER_TEST_ARTIFACT_IO", "1");
            command.env("AETHER_TEST_WAL_TRACE", "1");
        }
        Ok((
            PreparedWorker {
                command,
                app,
                sequence,
            },
            owner,
        ))
    }
}

/// Inputs owned by the visual session, separate from package metadata.
pub(super) struct VisualProfile {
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
pub(super) struct InitialActivity {
    facades: crate::android::facades::Profile,
    packages: PackageAuthority,
    display: DisplayConfiguration,
    bind: BindApplication,
    launch: LaunchActivity,
    settings: (ProviderInfo, SettingsAuthority),
    permissions: Permissions,
}

impl InitialActivity {
    pub(super) fn prepare(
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
    fn log_plan(&self) {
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

    fn check_worker(&self, app: AdmittedApp) -> io::Result<()> {
        Start::check_visual(
            app,
            &self.bind,
            &self.launch,
            &self.settings.0,
            &self.permissions,
        )
    }

    #[cfg(test)]
    fn spawn(self, prepared: PreparedWorker) -> io::Result<(Worker, Start)> {
        self.spawn_observed(prepared, None, None)
    }
    fn may_use_network(&self) -> io::Result<bool> {
        let uid = u32::try_from(self.bind.info.uid).map_err(|_| io::ErrorKind::InvalidData)?;
        let answer = self.permissions.check(Some(INTERNET), uid, 0, uid)?;
        Ok(answer == crate::android::permissions::PERMISSION_GRANTED)
    }
    fn spawn_observed(
        self,
        mut prepared: PreparedWorker,
        record: Option<&Record>,
        code_server: Option<&super::visual::neighbors::CodeServer>,
    ) -> io::Result<(Worker, Start)> {
        let app = prepared.app;
        self.check_worker(app)?;
        if !(1..1 << 63).contains(&prepared.sequence) {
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
        let mut worker = timed("open.worker_spawn", || prepared.spawn_observed(record))?;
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

/// What starts another process of an app that is already open. It has the
/// code, data and limits of the first one, and no channel in common with it.
struct Companions {
    arrivals: std::sync::mpsc::Sender<Arrival>,
    logs: std::path::PathBuf,
    store: std::path::PathBuf,
    installed: File,
    app: AdmittedApp,
    storage: Option<SharedStorage>,
    trace: bool,
    network: bool,
    code_server: Option<super::visual::neighbors::CodeServer>,
    /// They end with the session, or before it by themselves.
    running: Vec<Worker>,
}

impl Companions {
    fn start(&mut self, sequence: u64) -> io::Result<StartedProcess> {
        // Reap the ones that ended.
        self.running
            .retain_mut(|worker| worker.require_live().is_ok());
        let (server, client) = UnixStream::pair()?;
        // It draws no window, so nothing answers on this one.
        let (egl, _) = UnixStream::pair()?;
        let (mut prepared, ()) = WorkerSpec {
            log: &format!("companion-{sequence}"),
            logs: &self.logs,
            store: &self.store,
            installed: &self.installed,
            app: self.app,
            sequence,
            counter_text: false,
            trace: self.trace,
            storage: self.storage.as_ref(),
        }
        .command(|| Ok((client, egl, ())))?;
        prepared.command.env(WAIT_FOR_ACTIVITY, "1");
        if self.network {
            grant_network(&mut prepared.command)?;
        }
        if let Some(server) = &self.code_server {
            grant_neighbor_code(&mut prepared.command, server)?;
        }
        let (elapsed_millis, uptime_millis) = start_millis()?;
        let mut worker = timed("companion.spawn", || prepared.spawn_observed(None))?;
        worker.require_live()?;
        self.arrivals
            .send(Arrival::Process(server))
            .map_err(|_| io::ErrorKind::NotConnected)?;
        // It loads the app only now that its channel has an owner.
        worker.release_activity(|_| Ok(()))?;
        let pid = worker.child.0.id();
        self.running.push(worker);
        Ok(StartedProcess {
            pid,
            elapsed_millis,
            uptime_millis,
        })
    }
}

/// Each process of the app has its own channel, which ends with it.
fn grant_network(command: &mut Command) -> io::Result<()> {
    let (app, own) = UnixStream::pair()?;
    crate::android::netd::serve_app(own)?;
    let fd = process::inherit_private_fd(command, app.into());
    command.env("AETHER_APP_NETWORK_FD", fd.to_string());
    Ok(())
}

fn grant_neighbor_code(
    command: &mut Command,
    server: &super::visual::neighbors::CodeServer,
) -> io::Result<()> {
    let (app, own) = UnixStream::pair()?;
    server.serve(own)?;
    let fd = process::inherit_private_fd(command, app.into());
    command.env("AETHER_APP_PACKAGES_FD", fd.to_string());
    Ok(())
}

/// Same pair and order as ProcessList.startProcessLocked and the guest
/// clock_gettime paths. Presentation and wall time do not enter.
fn start_millis() -> io::Result<(i64, i64)> {
    let millis = |clock| {
        let (seconds, nanos) = process::clock_time(clock)?;
        regime::clock_millis(seconds, nanos)
    };
    let uptime = millis(process::Clock::Monotonic)?;
    Ok((millis(process::Clock::BootTime)?, uptime))
}

/// The footprint an app may reach, in megabytes: half of this Mac. Java alone
/// is bounded by the runtime; this also bounds native code. A test can only
/// ask for less.
fn memory_limit() -> io::Result<u32> {
    let limit = (crate::platforms::memory_pressure::physical_memory()? / 2).max(2048);
    let asked = std::env::var("AETHER_APP_MEMORY_MB")
        .ok()
        .and_then(|value| value.parse().ok());
    Ok(asked.map_or(limit, |asked: u32| asked.clamp(256, limit)))
}

/// The words a killed app is reported with. The kernel ends it at the limit, so
/// a peak below that has another cause.
pub(super) const KILLED: &str = "encerrado pelo macOS";

/// `System.exit(0)` or `Process.killProcess` of its own process.
pub(super) const ENDED: &str = "encerrado pelo próprio aplicativo";
fn killed(peak: u64, limit: Option<u32>) -> String {
    match limit {
        Some(limit) if peak + 16 >= u64::from(limit) => {
            format!("{KILLED} ao passar do limite de {limit} MB de memória")
        }
        _ => format!("{KILLED} com SIGKILL, com pico de {peak} MB de memória"),
    }
}

// Consumed on spawn. The identity and sequence come from the same spec as
// the inherited channels and command environment.
struct PreparedWorker {
    command: Command,
    app: AdmittedApp,
    sequence: u64,
}

impl PreparedWorker {
    #[cfg(test)]
    fn spawn(self) -> io::Result<Worker> {
        self.spawn_observed(None)
    }
    fn spawn_observed(mut self, record: Option<&Record>) -> io::Result<Worker> {
        let before = record.map(|_| uptime_ns()).transpose()?;
        process::limit_memory(&mut self.command, memory_limit()?)?;
        let child = self.command.spawn().map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("visual worker {}: {error}", self.app.package()),
            )
        })?;

        let mut child = Running(child);
        if let (Some(record), Some(before)) = (record, before) {
            record.spawned(before, &mut child.0)?;
        }
        Ok(Worker {
            sequence: self.sequence,
            child,
        })
    }
}

struct Worker {
    sequence: u64,
    child: Running,
}

impl Worker {
    fn require_live(&mut self) -> io::Result<()> {
        if let Some(status) = self.child.0.try_wait()? {
            return Err(io::Error::new(
                io::ErrorKind::NotConnected,
                format!("visual worker exited: {status}"),
            ));
        }
        Ok(())
    }

    // A companion needs only the release byte. Borrow the writer until the
    // handoff succeeds and consume it even if the supervisor refuses.
    fn release_activity(
        &mut self,
        ready: impl FnOnce(BorrowedFd<'_>) -> io::Result<()>,
    ) -> io::Result<()> {
        self.require_live()?;
        let mut input = self.child.0.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
        ready(input.as_fd())?;
        input.write_all(&[RUN_ACTIVITY])
    }

    /// QuickCore owns the child through wait. The reference adapter has
    /// its own T command and cannot manufacture this drain confirmation.
    fn stop_after_drain(
        &mut self,
        drained: crate::android::activity::authority::DrainedActivity,
    ) -> io::Result<()> {
        if !drained.matches(self.child.0.id(), self.sequence) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.child.stop("visual worker")
    }
}

/// One installed opening. The lease outlives worker admission. The
/// supervisor supplies the endpoints only after installd has attested data.
pub(super) struct DirectLaunch<'a> {
    pub(super) languages: Option<AppLanguages>,
    pub(super) user_choices: crate::android::activity::authority::UserChoices,
    pub(super) documents: Documents,
    pub(super) storage: Option<SharedStorage>,
    pub(super) open_storage: crate::android::activity::authority::OpenStorage,
    pub(crate) actions: Option<crate::platforms::window_actions::WindowActions>,
    pub(super) record: Option<&'a Record>,
    /// The way in for more processes of the app: each brings one channel.
    companion: Option<std::sync::mpsc::Sender<Arrival>>,
    /// The other installed apps, for an app in its container.
    pub(super) others: Option<super::visual::neighbors::Neighbors>,
    /// Another app uses this session. It has no window.
    pub(super) background: bool,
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
    pub(super) fn new(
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

    pub(super) fn facades(&self) -> crate::android::facades::Profile {
        self.initial.facades
    }

    pub(super) fn window_opening(&self) -> Option<[u32; 2]> {
        self.initial.display.opening()
    }

    pub(super) fn desktop_extent(&self) -> Option<[u32; 3]> {
        self.initial.display.desktop_extent()
    }

    pub(super) fn app(&self) -> AdmittedApp {
        self.code.app()
    }

    /// What enters the domain once it is open: the other processes that the
    /// app declares, and other apps.
    pub(super) fn arrivals(&mut self) -> Option<std::sync::mpsc::Receiver<Arrival>> {
        let info = &self.initial.bind.info;
        let declares = (self.initial.packages.packages.iter()).any(|package| {
            crate::android::package::app_info::has_other_process(&package.manifest, info)
        });
        if !declares && self.others.is_none() {
            return None;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        if let Some(others) = &mut self.others {
            others.attach(sender.clone());
        }
        self.companion = declares.then_some(sender);
        Some(receiver)
    }

    pub(super) fn log_plan(&self) {
        self.initial.log_plan();
    }

    /// The supervisor takes the unique grant before starting the broker.
    /// This consumes the opening so no second display can be substituted.
    pub(super) fn reserve(self) -> io::Result<(ReservedLaunch<'a>, PrivateDisplay)> {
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

pub(super) struct ReservedLaunch<'a> {
    launch: DirectLaunch<'a>,
    windows: WindowReservation,
    receipt: install_receipt::Grant,
}

/// Direct session endpoints. Only the worker channel goes to the app.
pub(super) struct OpeningChannels {
    pub(super) worker: UnixStream,
    pub(super) allocator: UnixStream,
    pub(super) activity: UnixStream,
    pub(super) installd: UnixStream,
    pub(super) vold: UnixStream,
}

pub(super) fn start_service(mut command: Command, logs: &Path, name: &str) -> io::Result<Running> {
    command
        .stdout(log(logs, &format!("{name}.stdout"))?)
        .stderr(log(logs, &format!("{name}.stderr"))?);
    // Drop Command and all parent copies of the inherited endpoints now.
    Ok(Running(command.spawn()?))
}

impl ReservedLaunch<'_> {
    pub(super) fn open(
        self,
        store: &Path,
        logs: &Path,
        projection: &app_snapshot::Projection,
        channels: OpeningChannels,
        trace: bool,
        egl: impl FnOnce() -> io::Result<UnixStream>,
    ) -> io::Result<RunningActivity> {
        let binding = self.launch.lease.binding;
        let mut installer =
            timed("open.installd_spawn", || {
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
    pub(super) fn installd(&self, store: &Path, client: UnixStream) -> io::Result<Command> {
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

    pub(super) fn start(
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
                timed("open.app_projection", || reuse::measure(trace, logs, "app", || {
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
                }))?;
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
        start.font_map = Some(super::system_fonts::map()?);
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
pub(super) struct RunningActivity {
    worker: Worker,
    start: Start,
    app: AdmittedApp,
    host: VisualHost,
    vold: Running,
    allocator: Running,
}

impl RunningActivity {
    pub(super) fn serve(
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

impl Worker {
    fn serve(
        mut self,
        mut start: Start,
        app: AdmittedApp,
        connect: impl FnOnce() -> io::Result<VisualHost>,
        compositor_timeout: Duration,
        drain_timeout: Duration,
        ready: impl FnOnce(u32, FinishRequest, File) -> io::Result<()>,
    ) -> io::Result<()> {
        let pid = self.child.0.id();
        if pid != start.pid || i64::try_from(self.sequence).ok() != Some(start.start_seq) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.require_live()?;
        // The presenter keeps its own writer, even if the window will only
        // be shown later. Duplicate before ready can commit component use.
        let presenter_input = |input: BorrowedFd<'_>| input.try_clone_to_owned().map(File::from);
        let waits = if start.background {
            let mut input = self.child.0.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
            let copy = presenter_input(input.as_fd())?;
            start.wake = Some(Box::new(move || input.write_all(&[RUN_ACTIVITY])));
            Some(copy)
        } else {
            None
        };
        let drained =
            start.serve_visual(connect, app, compositor_timeout, drain_timeout, |finish| {
                match waits {
                    Some(input) => ready(pid, finish, input),
                    None => self.release_activity(|input| ready(pid, finish, presenter_input(input)?)),
                }
            });
        match drained {
            Ok(drained) => self.stop_after_drain(drained),
            Err(error) => Err(self.explain(error)),
        }
    }

    /// The channels close when the app dies. Say so when macOS killed it, or
    /// when the app itself asked to end.
    fn explain(&self, error: io::Error) -> io::Error {
        if error.kind() != io::ErrorKind::NotConnected {
            return error;
        }
        match process::ending(&self.child.0, Duration::from_secs(1)) {
            Some(process::Ending::Killed(Some(peak))) => {
                io::Error::new(error.kind(), killed(peak, memory_limit().ok()))
            }
            Some(process::Ending::Exited(0)) => io::Error::new(error.kind(), ENDED),
            _ => error,
        }
    }
}

/// Only the managed adapter owns the control protocol and stdin handoff.
pub(super) struct ManagedWorker {
    worker: Worker,
    control: UnixStream,
    interactive: bool,
}

impl ManagedWorker {
    pub(super) fn start(
        channel: &mut UnixStream,
        host: &visual_request::Hosted<'_>,
        store: &Path,
        installed: &File,
        app: AdmittedApp,
        sequence: u64,
        interactive: bool,
    ) -> io::Result<Self> {
        let (command, ()) = WorkerSpec {
            log: "activity-probe",
            logs: host.logs,
            store,
            installed,
            app,
            sequence,
            counter_text: host.counter_text,
            trace: host.decisions.trace,
            storage: None,
        }
        .command(|| Ok((stream(channel)?, stream(channel)?, ())))?;
        let (mut control, client) = UnixStream::pair()?;
        control.set_write_timeout(Some(Duration::from_secs(5)))?;
        let worker = command.spawn_observed(host.record)?;
        unix_rights::send_marked_file(channel.as_fd(), &File::from(OwnedFd::from(client)))?;
        control.write_all(&worker.child.0.id().to_le_bytes())?;
        Ok(Self {
            worker,
            control,
            interactive,
        })
    }

    pub(super) fn id(&self) -> i32 {
        self.worker.child.0.id() as i32
    }

    pub(super) fn supervise(mut self) -> io::Result<()> {
        let mut op = [0];
        loop {
            self.control.read_exact(&mut op)?;
            let child = &mut self.worker.child.0;
            let status = match op[0] {
                b'R' if self.interactive => {
                    self.interactive = false;
                    let stdin = child.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
                    unix_rights::send_marked_file(
                        self.control.as_fd(),
                        &File::from(OwnedFd::from(stdin)),
                    )?;
                    continue;
                }
                b'P' => child.try_wait()?,
                b'T' => {
                    return self.worker.child.stop_reporting(
                        format_args!("visual worker sequence {}", self.worker.sequence),
                        |code| self.control.write_all(&code.to_le_bytes()),
                    );
                }
                _ => return Err(io::ErrorKind::InvalidData.into()),
            };
            if let Some(status) = status {
                let code = Running::reported_code(status);
                self.control.write_all(&code.to_le_bytes())?;
                return Err(io::Error::other(format!(
                    "visual worker sequence {}: {status}",
                    self.worker.sequence
                )));
            }
            self.control.write_all(&i32::MAX.to_le_bytes())?;
        }
    }
}

#[cfg(test)]
mod reconstrucao_stop {
    use super::*;

    #[test]
    fn status_is_not_proof_of_a_stop_request() -> io::Result<()> {
        binder_policy::check_stop_reply(|child, control| {
            ManagedWorker {
                worker: Worker {
                    sequence: 15,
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
            regime::clock_millis(s, n)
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
