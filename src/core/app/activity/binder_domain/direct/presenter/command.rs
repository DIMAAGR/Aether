//! Select and configure the window and only its permitted channels.
use crate::core::constants::environment as env_keys;
use super::*;

fn title(app: AdmittedApp) -> String {
    if let Some(fixture) = app.fixture() {
        let mut name = fixture.stem().to_owned();
        name[..1].make_ascii_uppercase();
        name
    } else {
        app.package().to_owned()
    }
}

/// The way to the web pages of an app, only when the device has a WebView.
pub(super) fn pages(rust: bool) -> io::Result<Option<(crate::android::web::Pages, UnixStream)>> {
    // The window in Rust does not show them yet (AET-211).
    if rust || !super::super::visual::web_installed() {
        return Ok(None);
    }
    let (own, window) = UnixStream::pair()?;
    Ok(Some((crate::android::web::Pages::new(own), window)))
}

pub(super) fn in_rust() -> io::Result<bool> {
    Ok(crate::core::app::graphics::presenter_backend()?
        == crate::core::contracts::graphics::PresenterBackend::RustAppKit)
}

/// The window process. The caller hands over the descriptors it names.
pub(super) fn command(
    frames: BorrowedFd<'_>,
    actions: BorrowedFd<'_>,
    pages: Option<BorrowedFd<'_>>,
    pid: u32,
    app: AdmittedApp,
    hold: Window<'_>,
    desktop: Option<[u32; 3]>,
    (opens, chosen): (Option<[u32; 2]>, Option<BorrowedFd<'_>>),
    #[cfg(feature = "counter-audit")] evidence: Option<&Path>,
) -> io::Result<Command> {
    #[cfg(feature = "counter-audit")]
    let counter = evidence.filter(|logs| {
        logs.is_absolute()
            && counter_request(
                app,
                hold,
                true,
                std::env::var_os(env_keys::COUNTER_CLICKS).as_deref() == Some("1".as_ref()),
            )
    });
    #[cfg(feature = "counter-audit")]
    let script = evidence
        .filter(|_| counter.is_none() && hold.record().is_none())
        .and_then(|logs| std::env::var_os(env_keys::APP_SCRIPT).map(|path| (path, logs)))
        .filter(|(path, logs)| Path::new(path).is_absolute() && logs.is_absolute());
    let rust = in_rust()?;
    #[cfg(feature = "counter-audit")]
    if rust && (counter.is_some() || script.is_some()) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "a janela em Rust ainda não aceita roteiros",
        ));
    }
    let mut cmd = if rust {
        let mut cmd = crate::platforms::process::sealed(std::env::current_exe()?);
        cmd.arg("__window");
        cmd
    } else {
        #[cfg(feature = "counter-audit")]
        let asset = assets::executable(counter.is_some(), script.is_some());
        #[cfg(not(feature = "counter-audit"))]
        let asset = assets::executable(false, false);
        crate::platforms::process::sealed(asset.verified_path()?)
    };
    cmd.env_clear().env("AETHER_DOCK_CONTROL", "1");
    // A Finder launcher already owns the Dock entry. This hint carries
    // no authority and is never forwarded to the Android worker.
    let launcher = crate::core::app::activity::visual::launcher_name(app);
    if app.fixture().is_none()
        && let Some(name) = launcher.as_deref().and_then(|n| n.strip_suffix(".app"))
    {
        cmd.env("AETHER_PRESENTER_NAME", name);
    }
    if std::env::var(env_keys::LAUNCHER_PACKAGE).as_deref() != Ok(app.package()) {
        cmd.env("AETHER_PRESENTER_DOCK", "1");
        if let Some(icon) = crate::platforms::app_launcher::installed_icon(app.package(), launcher)
        {
            cmd.env("AETHER_PRESENTER_ICON", icon);
        }
    }
    cmd.env("AETHER_WINDOW_ACTIONS_FD", actions.as_raw_fd().to_string());
    if let Some(pages) = pages {
        let library = assets::WEB.verified_path()?;
        cmd.env("AETHER_WINDOW_PAGES_FD", pages.as_raw_fd().to_string())
            .env("AETHER_WINDOW_PAGES_LIBRARY", library);
    }
    if let Some([width, height, scale]) = desktop {
        cmd.env("AETHER_DESKTOP_WINDOW", format!("{width}x{height}x{scale}"));
    }
    if let Some([width, height]) = opens {
        cmd.env("AETHER_WINDOW_OPENS", format!("{width}x{height}"));
    }
    if let Some(chosen) = chosen {
        cmd.env("AETHER_WINDOW_SIZE_FD", chosen.as_raw_fd().to_string());
    }
    #[cfg(feature = "counter-audit")]
    for name in [
        "AETHER_AUDIT_ACCOUNT",
        "AETHER_AUDIT_LANGUAGE",
        "AETHER_AUDIT_OPEN",
        "AETHER_AUDIT_SAVE",
        "AETHER_AUDIT_PERMISSION",
        "AETHER_AUDIT_SHARE",
        "AETHER_SCRIPT_ASIDE",
    ] {
        if let Some(value) = std::env::var_os(name) {
            cmd.env(name, value);
        }
    }
    cmd.arg(frames.as_raw_fd().to_string())
        .arg(pid.to_string())
        .arg(title(app))
        .arg(hold.argument());
    #[cfg(feature = "counter-audit")]
    if let Some(logs) = counter {
        counter_load(&mut cmd)?;
        let directory = logs.join("clicks");
        fs::DirBuilder::new().mode(0o700).create(&directory)?;
        cmd.arg(directory);
    }
    #[cfg(feature = "counter-audit")]
    if let Some((path, logs)) = script {
        cmd.arg(path).arg(logs);
    }
    Ok(cmd)
}

pub(super) fn keep_size(app: AdmittedApp, chosen: &File) -> io::Result<()> {
    use std::os::unix::fs::FileExt;
    let mut bytes = [0; 8];
    match chosen.read_exact_at(&mut bytes, 0) {
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(()),
        Err(e) => Err(e),
        Ok(()) => super::super::visual::keep_window_size(app, bytes),
    }
}

/// The file has no name: only the window and this process hold it.
pub(super) fn chosen_size(logs: &Path) -> io::Result<File> {
    let path = logs.join("window.size");
    let file = File::options()
        .create_new(true)
        .read(true)
        .write(true)
        .mode(0o600)
        .open(&path)?;
    fs::remove_file(path)?;
    Ok(file)
}

pub(super) fn pictures() -> io::Result<Pictures> {
    Ok((crate::core::app::graphics::configured_engine()
        == crate::core::contracts::graphics::GraphicsEngine::Zephyr)
        .then(crate::platforms::iosurface_hub::IosurfaceHub::new)
        .transpose()?
        .map(std::sync::Arc::new))
}
