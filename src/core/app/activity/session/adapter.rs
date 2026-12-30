//! Translate a validated phase to the adapter command and its private channels.
//! The adapter receives a request. Authority stays with the Core.
use crate::core::constants::units::MIB;
use crate::core::constants::environment as env_keys;
use super::*;
use std::path::PathBuf;

pub(in super::super) struct Diagnostic {
    pub(in super::super) client: PathBuf,
    pub(in super::super) digest: String,
    pub(in super::super) workspace: PathBuf,
    pub(in super::super) store: PathBuf,
    pub(in super::super) fixture: Option<AdmittedApp>,
}

// Keep the diagnostic APK cohort separate from the public visual path.
// The caller chooses provisioning or session only after these checks.
pub(in super::super) fn execute(name: &str, apk: &Path, visual: bool) -> io::Result<Diagnostic> {
    if !valid_name(name)
        || !apk.symlink_metadata()?.is_file()
        || apk.metadata()?.len() > 16 * MIB
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let digest = sha256_hex(&fs::read(apk)?);
    let fixture = if visual {
        let app = AdmittedApp::from_digest(&digest).ok_or(io::ErrorKind::InvalidInput)?;
        let expected = format!("{}.apk", app.stem());
        if apk.file_name() != Some(expected.as_ref()) || !visual_environment(name, app) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Some(app)
    } else {
        if apk.file_name() != Some("activity-probe.apk".as_ref()) || digest != APK {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        None
    };
    let client = apk.canonicalize()?;
    let workspace = workspace()?;
    let store = if visual {
        workspace.join(name)
    } else {
        essentials().join(format!("volumes/m05-close-{name}"))
    };
    Ok(Diagnostic {
        client,
        digest,
        workspace,
        store,
        fixture,
    })
}

type Admission = (
    UnixStream,
    File,
    [u8; 16],
    Option<visual_request::VisualRequest>,
);

pub(super) struct Prepared {
    pub(super) command: Command,
    pub(super) observations: Option<[UnixStream; 3]>,
    pub(super) scratch: Option<diagnostics::Scratch>,
    pub(super) setup_grant: Option<std::sync::Arc<package_cache::Setup>>,
    pub(super) admission: Option<Admission>,
    pub(super) audit: bool,
}

// Order on argv is the ABI: control, UI, installer. Register each remote
// immediately so partial creation leaves every descriptor under RAII.
fn endpoints(command: &mut Command) -> io::Result<[UnixStream; 3]> {
    let mut next = || -> io::Result<UnixStream> {
        let (supervisor, adapter) = UnixStream::pair()?;
        process::inherit_adapter_endpoint(command, adapter);
        Ok(supervisor)
    };
    Ok([next()?, next()?, next()?])
}

pub(super) fn prepare(
    session: &Session<'_>,
    checkout: &Path,
    generation: [u8; 16],
) -> io::Result<Prepared> {
    let Session {
        store,
        client,
        digest,
        phase,
        logging,
        lease,
        hosted,
        logs,
        ..
    } = *session;
    #[cfg(feature = "counter-audit")]
    let record = session.record;
    let mut command = crate::platforms::process::sealed("python3");
    #[cfg(feature = "counter-audit")]
    let audit = matches!(
        phase,
        Phase::Preview(Some(hold), Some(Launch { marks: Some(_), .. }))
            if AdmittedApp::from_digest(digest).is_some_and(|app| counter_request(
                app, *hold, logging == LaunchLogs::Full,
                std::env::var_os(env_keys::COUNTER_CLICKS).as_deref() == Some("1".as_ref())))
    );
    #[cfg(not(feature = "counter-audit"))]
    let audit = false;
    // Build 42: a scripted functional battery for any admitted app. Only the
    // instrumented build carries it; the script is an absolute path read by
    // the presenter, never by the guest.
    #[cfg(feature = "counter-audit")]
    let script = std::env::var_os(env_keys::APP_SCRIPT).filter(|path| {
        !audit
            && hosted
            && logging == LaunchLogs::Full
            && record.is_none()
            && matches!(phase, Phase::Preview(Some(_), Some(_)))
            && Path::new(path).is_absolute()
    });
    #[cfg(not(feature = "counter-audit"))]
    let script: Option<std::ffi::OsString> = None;
    let observations = if hosted {
        let asset = assets::executable(audit, script.is_some());
        let window = if matches!(phase, Phase::Preview(..)) {
            asset.verified_path()?
        } else {
            asset.path()
        };
        command
            .arg("-I")
            .arg("tools/android_session/hosted.py")
            .arg(std::env::current_exe()?)
            .arg(window);
        Some(endpoints(&mut command)?)
    } else {
        command.arg("tests/differential/binder-domain.py");
        None
    };
    if let Some(lease) = lease {
        lease.binding.checked(store)?;
        lease.inherit(&mut command)?;
    }
    let scratch = if hosted && logging != LaunchLogs::Full {
        Some(diagnostics::Scratch::create(&logs, &mut command)?)
    } else {
        None
    };
    let session_logs = session.work(scratch.as_ref());
    command
        .current_dir(checkout)
        .args(PROFILE.split_ascii_whitespace())
        .arg("--logs")
        .arg(session_logs)
        .arg("--user-store")
        .arg(store)
        .stdin(Stdio::null());
    if !hosted || !matches!(phase, Phase::Preview(..)) {
        command.args([
            "--window-manager-boundary",
            "D SystemServerTiming: UpdateWatchdogTimeout",
        ]);
    }
    // Consume the launcher input here. Even an invalid selector would
    // otherwise leak into children that inherit the parent environment.
    // Install the internal key only after removing all inherited test keys.
    let mut capture = None;
    for (key, value) in std::env::vars_os() {
        if key == "AETHER_BINDER_CAPTURE" {
            capture = value.into_string().ok();
            command.env_remove(key);
        } else if key.as_encoded_bytes().starts_with(b"AETHER_TEST_")
            || (hosted && key.as_encoded_bytes().starts_with(b"AETHER_LAB_"))
        {
            command.env_remove(key);
        }
    }
    for key in [
        "MEDIA_JNI",
        "NO_WALLPAPER",
        "PREPARE_AUDIO",
        "NO_MEDIA_METRICS",
        "LOCAL_CODECS",
    ] {
        command.env(format!("AETHER_TEST_{key}"), "1");
    }
    if logging == LaunchLogs::Full {
        command.env(env_keys::TEST_ACTIVATION_TRACE, "1");
        if hosted && matches!(phase, Phase::Preview(..)) {
            command.env(env_keys::TEST_FIRST_USE, "1");
            // AET-169 A8/G1: the on-demand Binder count, in any regime.
            if std::env::var(env_keys::BINDER_COUNT).as_deref() == Ok("1") {
                command.env(env_keys::TEST_BINDER_COUNT, "1");
            }
            // AET-169 G5: reference parcels for the chosen platform calls.
            // The authority validates the selection again before using it.
            if let Some(spec) = capture
                && spec.len() <= 1024
                && spec
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".:,;_$".contains(&b))
            {
                command.env(env_keys::TEST_BINDER_CAPTURE, spec);
            }
            if let Some(path) = &script {
                command.env("AETHER_TEST_APP_SCRIPT", path);
            }
            if audit {
                command.env("AETHER_TEST_COUNTER_CLICKS", "1");
                if std::env::var("AETHER_COUNTER_TEXT").as_deref() == Ok("1") {
                    command.env(env_keys::TEST_COUNTER_TEXT, "1");
                }
                #[cfg(feature = "counter-audit")]
                counter_load(&mut command)?;
            }
        }
    } else {
        command.stdout(Stdio::null());
    }
    if let Phase::Preview(Some(hold), _) = phase {
        command.arg("--visual-window").arg(hold.argument());
    }
    // Prepare pins its setup record before staging. The diagnostic adapter
    // has no hosted evaluator and needs none of its shared decision slots.
    let mut setup_grant = None;
    let admission = if *phase == Phase::Install {
        if !hosted && store.try_exists()? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        if !hosted {
            command.arg("--artd-verify");
        }
        command.args([
            "--launch-mode",
            "hosted",
            "--keystore",
            "create",
            "--install-activity",
        ]);
        if hosted {
            // Same catalog record as setup. The launcher catalog itself is
            // published only after the PackageInstaller commit is verified.
            let fd: std::os::fd::OwnedFd = catalog::Entry::installation(client, digest)?.into();
            command.stdin(Stdio::from(fd));
        }
        None
    } else {
        if !store.symlink_metadata()?.is_dir() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        command.args([
            "--launch-mode",
            "direct",
            "--reopen-users",
            "--keystore",
            "reopen",
        ]);
        if *phase == Phase::Prepare {
            command.arg("--prepare-user");
            if hosted {
                let volume = package_cache::directory(store)?;
                let (record, setup) = catalog::Entry::preparation(&volume, digest)?;
                setup_grant = Some(std::sync::Arc::new(setup));
                let fd: std::os::fd::OwnedFd = record.into();
                command.stdin(Stdio::from(fd));
            }
            None
        } else {
            let directory = File::open(store)?;
            let expected = identity(&directory)?;
            if let Phase::Preview(_, Some(owner)) = phase {
                if expected != owner.entry.owner || digest != owner.entry.app.digest() {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
            }
            let (local, remote) = UnixStream::pair()?;
            local.set_read_timeout(Some(Duration::from_secs(240)))?;
            let fd: std::os::fd::OwnedFd = remote.into();
            command.stdin(Stdio::from(fd)).arg("--core-admission");
            let visual = if let Phase::Preview(hold, _) = phase {
                Some(visual_request::VisualRequest::acquire(
                    &directory,
                    digest,
                    hold.is_some(),
                    generation,
                )?)
            } else {
                None
            };
            Some((local, directory, expected, visual))
        }
    };
    if *phase != Phase::Install {
        command.arg("--launch-activity");
    }
    command
        .arg(client.parent().ok_or(io::ErrorKind::InvalidInput)?)
        .arg(digest);
    if logging == LaunchLogs::Full {
        println!("evidência {}", logs.display());
    }
    if let Phase::Preview(
        _,
        Some(Launch {
            marks: Some((start, resolved)),
            ..
        }),
    ) = phase
    {
        command.env(
            "AETHER_TEST_CORE_UPTIME",
            format!("{start},{resolved},{}", uptime_ns()?),
        );
    }
    Ok(Prepared {
        command,
        observations,
        scratch,
        setup_grant,
        admission,
        audit,
    })
}

pub(super) fn authorize(
    session: &Session<'_>,
    session_logs: &Path,
    admission: Option<Admission>,
    projection: Option<&(app_snapshot::Projection, visual_request::Decisions)>,
    audit: bool,
) -> io::Result<visual_request::VisualOutcome> {
    let Session {
        store,
        phase,
        record,
        ..
    } = *session;
    if let Some((mut channel, dir, id, visual)) = admission {
        match visual {
            Some(request) => {
                let setup = match phase {
                    Phase::Preview(_, Some(launch)) => launch.entry.send(&mut channel),
                    _ => Ok(()),
                };
                setup.and_then(|()| {
                    request.authorize(
                        &mut channel,
                        store,
                        &dir,
                        &id,
                        projection.map(|(projection, decisions)| visual_request::Hosted {
                            record,
                            projection,
                            logs: session_logs,
                            decisions,
                            counter_text: audit
                                && std::env::var("AETHER_COUNTER_TEXT").as_deref() == Ok("1"),
                        }),
                    )
                })
            }
            None => admit(&mut channel, store, &dir, &id)
                .map(|()| visual_request::VisualOutcome::Complete),
        }
    } else {
        Ok(visual_request::VisualOutcome::Complete)
    }
}
