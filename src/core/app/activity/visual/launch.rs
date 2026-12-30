//! A request must pass policy again even when a launcher is installed.
use super::*;

pub fn launch_visual(target: &str, hold: u16) -> io::Result<bool> {
    launch_visual_with_logs(target, hold, LaunchLogs::Off, super::Regime::default())
}
pub fn launch_visual_with_logs(
    target: &str,
    hold: u16,
    logs: LaunchLogs,
    regime: super::Regime,
) -> io::Result<bool> {
    let environment = Environment::implied(target)?;
    launch_in(target, environment, false, hold, logs, regime)
}

/// `automation`: a script asks, under the declaration of this user.
pub fn launch_in(
    target: &str,
    environment: Environment<'_>,
    automation: bool,
    hold: u16,
    logs: LaunchLogs,
    regime: super::Regime,
) -> io::Result<bool> {
    let mode = environment.mode(automation);
    let hold = Window::Interactive(hold);
    launch(target, environment, mode, hold, logs, regime)
}

pub(in super::super) fn launch(
    target: &str,
    environment: Environment<'_>,
    mode: Mode,
    hold: Window<'_>,
    logs: LaunchLogs,
    regime: super::Regime,
) -> io::Result<bool> {
    launch_request(
        target, None, environment, mode, hold, logs, regime,
        #[cfg(feature = "telemetry")]
        None,
    )
}

/// `selected`: what the caller has just authenticated under this name. It
/// applies to an installed app only, and never after waiting for a session.
pub(super) fn launch_request(
    target: &str,
    selected: Option<Selected>,
    environment: Environment<'_>,
    mode: Mode,
    hold: Window<'_>,
    logs: LaunchLogs,
    regime: super::Regime,
    #[cfg(feature = "telemetry")] profile: Option<&profiling::Ticket>,
) -> io::Result<bool> {
    match regime {
        Regime::SystemServer => {}
        Regime::Hybrid => eprintln!(
            "hybrid experimental · núcleo SystemServer, relógio do macOS, sem novas transferências G11"
        ),
        Regime::QuickCore => {
            eprintln!("quickcore experimental · sem SystemServer, inicialização parcial")
        }
    }
    let start = (logs == LaunchLogs::Full).then(uptime_ns).transpose()?;
    if logs == LaunchLogs::Full {
        stages::enable();
    }
    if matches!(hold, Window::Interactive(301..)) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let opening = Opening {
        hold,
        logs,
        start,
        regime,
        container: environment == Environment::Installed,
    };
    let result = if opening.container {
        // The volume check repeats this with the facts of the APK.
        policy::decide(&policy::Request {
            mode,
            origin: Origin::Registered,
            signature: Signature::Verified,
            debuggable: false,
            operation: Operation::Run,
            place: Place::Container,
            declared: false,
        })?;
        launch_installed(
            target, selected, opening,
            #[cfg(feature = "telemetry")]
            profile,
        )
    } else {
        environment::recover(&workspace()?);
        let (app, bytes) = subject(target, environment, mode)?;
        external::check_regime(app, regime)?;
        return match environment {
            Environment::Named(name) => launch_named(app, bytes, name, opening),
            _ => create(app, bytes, opening),
        };
    };
    environment::recover(&workspace()?);
    result
}

/// The app and the bytes to open outside the installation, an APK file or
/// what is already installed, once the policy has allowed it.
fn subject(
    target: &str,
    environment: Environment<'_>,
    mode: Mode,
) -> io::Result<(AdmittedApp, Vec<u8>)> {
    let (app, digest, bytes) = match selection_with_data(target)? {
        Some((app, Some((bytes, _)))) => (
            Ok(app),
            std::borrow::Cow::Borrowed(app.digest()),
            bytes.to_vec(),
        ),
        Some((app, None)) => (
            Ok(app),
            std::borrow::Cow::Borrowed(app.digest()),
            container::admitted_bytes(app)?,
        ),
        None => {
            let bytes = read_source(Path::new(target))?;
            let digest = sha256_hex(&bytes);
            (admitted(&bytes, &digest), digest.into(), bytes)
        }
    };
    authorize(&app, &bytes, &digest, Operation::Run, environment, mode)?;
    Ok((app?, bytes))
}

/// Gathers the facts about these bytes and asks the policy. The reason they
/// did not enter the profile goes along with the refusal. `digest` is the
/// SHA-256 that the caller took from these same bytes.
fn authorize(
    app: &io::Result<AdmittedApp>,
    bytes: &[u8],
    digest: &str,
    operation: Operation,
    environment: Environment<'_>,
    mode: Mode,
) -> io::Result<()> {
    let signature = match app {
        Ok(_) => Signature::Verified,
        Err(_) => match signature::verify_for_storage_with_digest(bytes, digest) {
            Ok(Some(_)) => Signature::Verified,
            Ok(None) => Signature::Legacy,
            Err(signature::SignatureError::Rejected(_)) => Signature::Invalid,
            Err(error) => return Err(io::Error::other(error)),
        },
    };
    let (name, place) = match environment {
        Environment::Installed => (None, Place::Container),
        Environment::Named(name) => (Some(name), Place::Named),
        Environment::Disposable => (None, Place::Disposable),
    };
    let declared = match app {
        Ok(app) if mode == Mode::Automation => {
            environment::declaration()?.automation(name, app.signer())
        }
        _ => false,
    };
    // Bytes nobody signed say nothing about the build.
    let debuggable = signature != Signature::Invalid && {
        // An admission has already read all the code in these bytes. A refused
        // APK is still inspected whole, so a damaged one says so.
        let manifest = match app {
            Ok(_) => package::outline(bytes, digest).map(|apk| apk.manifest),
            Err(_) => package::inspect_with_arm64_native_compat_and_digest(
                bytes,
                Some(digest),
                |_, _| {},
            )
            .map(|apk| apk.manifest),
        }
        .map_err(io::Error::other)?;
        package::app_info::debuggable(&manifest)?
    };
    let decision = policy::decide(&policy::Request {
        mode,
        origin: origin(app.as_ref().ok()),
        signature,
        debuggable,
        operation,
        place,
        declared,
    });
    decision.map_err(|denial| match app {
        Err(cause) if operation != Operation::Install => io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{denial} ({cause})"),
        ),
        _ => denial.into(),
    })
}

/// The answer of the policy for an APK file. Nothing is written or started.
/// `tool` is the SHA-256 of the key a debugging tool presents.
pub fn review(
    path: &Path,
    operation: &str,
    environment: Environment<'_>,
    automation: bool,
    tool: Option<&str>,
) -> io::Result<()> {
    let operation = match operation {
        "install" => Operation::Install,
        "run" => Operation::Run,
        "debug" => Operation::Debug {
            authorized: match (environment, tool) {
                (Environment::Named(name), Some(key)) => {
                    environment::declaration()?.tool(name, key)
                }
                _ => false,
            },
        },
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    let bytes = read_source(path)?;
    let digest = sha256_hex(&bytes);
    let app = admitted(&bytes, &digest);
    authorize(
        &app,
        &bytes,
        &digest,
        operation,
        environment,
        environment.mode(automation),
    )
}

pub(super) fn origin(app: Option<&AdmittedApp>) -> Origin {
    match app {
        None => Origin::Unadmitted,
        Some(app) if app.external() => Origin::External,
        Some(_) => Origin::Registered,
    }
}

/// Every opening of the installed app decides again, from its own bytes.
pub(in super::super) fn authorize_installed(
    app: AdmittedApp,
    manifest: &package::Manifest,
) -> io::Result<()> {
    policy::decide(&policy::Request {
        mode: Mode::Consumer,
        origin: origin(Some(&app)),
        signature: Signature::Verified,
        debuggable: package::app_info::debuggable(manifest)?,
        operation: Operation::Run,
        place: Place::Container,
        declared: false,
    })?;
    Ok(())
}

fn launch_named(
    app: AdmittedApp,
    bytes: Vec<u8>,
    name: &str,
    opening: Opening<'_>,
) -> io::Result<bool> {
    let place = environment::Area::open(name, app, true)?;
    let dir = place.path.join("runtime");
    let Opening { logs, regime, .. } = opening;
    if installation(&dir)? == Installation::Installed {
        // The runtime owns its installed copy. Only prepare needs the
        // caller's bytes, which can be as large as the admitted APK limit.
        drop(bytes);
        place.check(app)?;
    } else if !prepare(app, bytes, logs, regime, &place.parent, &place.path)? {
        return Ok(false);
    }
    open(&Room::open(&dir)?, app, None, opening)
}

/// A direct request owns this call. Existing-window Show, measurements,
/// background services and logged launches leave a one-shot request alone.
#[cfg(feature = "telemetry")]
fn profile_request<'a>(
    opening: &Opening<'_>,
    shared: Option<&'a private_files::Held>,
    direct: Option<&'a profiling::Ticket>,
) -> io::Result<Option<next_profile::Request<'a>>> {
    use next_profile::Request;
    if let Some(ticket) = direct {
        let held = shared.ok_or(io::ErrorKind::NotFound)?;
        return Ok(Some(Request::Direct(ticket, &held.0)));
    }
    if opening.container
        && matches!(opening.hold, Window::Interactive(_))
        && matches!(opening.logs, LaunchLogs::Off)
    {
        return Ok(shared.map(|held| Request::Next(&held.0)));
    }
    Ok(None)
}

fn launch_installed(
    target: &str,
    selected: Option<Selected>,
    opening: Opening<'_>,
    #[cfg(feature = "telemetry")] profile: Option<&profiling::Ticket>,
) -> io::Result<bool> {
    let Opening {
        hold, logs, regime, ..
    } = opening;
    let (app, preverified) = match selected {
        Some(selected) => selected,
        None => timed_result("launch.select", 0, || selection_with_data(target))?.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "aplicativo não instalado e nenhum APK com esse nome",
            )
        })?,
    };
    external::check_regime(app, regime)?;
    let shared = has_container(app)?
        .then(|| container::share(app))
        .transpose()?;
    #[cfg(feature = "telemetry")]
    let request = profile_request(&opening, shared.as_ref(), profile)?;
    let dir = installed(app)?;
    if hold != Window::Background {
        end_background(&dir)?;
    }
    let state = installation_of(app, &dir)?;
    let rebuild = state != Installation::Installed && kept(&container::path(app)?)?;
    let preverified = if state == Installation::Absent || rebuild {
        let bytes = match preverified {
            Some((bytes, _)) => bytes.to_vec(),
            None => container::admitted_bytes(app).map_err(|e| match e.kind() {
                io::ErrorKind::NotFound => io::Error::new(
                    e.kind(),
                    format!(
                        "{} não instalado. Use aether install <caminho.apk>",
                        app.package()
                    ),
                ),
                _ => e,
            })?,
        };
        if !prepare_installed(app, bytes, logs, regime)? {
            return Ok(false);
        }
        None
    } else {
        if preverified.is_none()
            && (shared.is_some() || named(target).is_none() || has_container(app)?)
        {
            timed_result("launch.verify_admitted", 0, || container::verify_admitted(app))?;
        }
        preverified
    };
    if let Some(container) = &shared {
        administration::opened(&container.0);
    }
    let room = timed_result("launch.room", 0, || Room::open(&dir))?;
    open_with_preverified(
        &room, app, None, preverified, opening,
        #[cfg(feature = "telemetry")]
        request,
    )
}
