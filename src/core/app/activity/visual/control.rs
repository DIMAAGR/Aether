//! Show and close use the existing session's acknowledgement and lock.
use super::*;

/// Opens an installed app, or brings forward the window it already has.
pub fn open_or_show(
    target: &str,
    hold: u16,
    logs: LaunchLogs,
    regime: super::Regime,
) -> io::Result<bool> {
    let selected = selection_with_data(target)?
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "aplicativo não instalado"))?;
    let app = selected.0;
    let shown = || -> io::Result<bool> {
        let dir = installed(app)?;
        match private_files::open_directory_nofollow(&dir) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            other => session_control::ask(&other?, Request::Show),
        }
    };
    if shown()? {
        return Ok(true);
    }
    let environment = Environment::Installed;
    let first = launch_request(
        target, Some(selected), environment, environment.mode(false),
        Window::Interactive(hold), logs, regime,
        #[cfg(feature = "telemetry")]
        None,
    );
    match first {
        // Another opening won. It listens once its own checks are over.
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
            let limit = std::time::Instant::now() + Duration::from_secs(10);
            while std::time::Instant::now() < limit {
                if shown()? {
                    return Ok(true);
                }
                // Or it was opening without a window, for another app.
                if end_background(&installed(app)?)? {
                    return launch_in(target, Environment::Installed, false, hold, logs, regime);
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e)
        }
        other => other,
    }
}

/// Asks the open session of an app to close and waits until it has given its
/// data back. The user of the app sees an ordinary close.
pub fn stop(target: &str, environment: Option<&str>) -> io::Result<()> {
    let app = selection(target)?
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "informe um aplicativo instalado"));
    let (dir, _place) = match environment {
        None => (installed(app?)?, None),
        Some(name) => {
            let app = match app {
                Ok(app) => app,
                Err(_) => {
                    let bytes = read_source(Path::new(target))?;
                    admitted(&bytes, &sha256_hex(&bytes))?
                }
            };
            let place = environment::Area::open(name, app, false)?;
            (place.path.join("runtime"), Some(place))
        }
    };
    let closed = || io::Error::new(io::ErrorKind::NotConnected, "o aplicativo não está aberto");
    let directory = private_files::open_directory_nofollow(&dir).map_err(|_| closed())?;
    if !session_control::ask(&directory, Request::Close)?
        && !session_control::end_background(&directory)?
    {
        return Err(closed());
    }
    wait_closed(&dir, &directory)
}

/// Ends the session that another app opened without a window. The one that
/// takes its place serves the same apps.
pub(super) fn end_background(dir: &Path) -> io::Result<bool> {
    let directory = match private_files::open_directory_nofollow(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        other => other?,
    };
    let ending = session_control::end_background(&directory)?;
    if ending {
        wait_closed(dir, &directory)?;
    }
    Ok(ending)
}

/// Waits for the session of `asked`, the directory where the request was
/// delivered. Whatever takes its name meanwhile answers for another session:
/// it is refused before being locked, and never receives a second request.
fn wait_closed(dir: &Path, asked: &File) -> io::Result<()> {
    // The caller keeps `asked` open, so its inode cannot be recycled.
    let asked = asked.metadata()?;
    let current = || -> io::Result<File> {
        let named = private_files::open_directory_nofollow(dir)?;
        if !private_files::same_directory(&asked, &named.metadata()?) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "o runtime do aplicativo foi substituído durante o encerramento, que não foi confirmado",
            ));
        }
        Ok(named)
    };
    // The window and the app have 10 and 12 seconds to leave.
    let limit = std::time::Instant::now() + Duration::from_secs(40);
    loop {
        // Lock the very descriptor that was compared. The volume may be found
        // by name, so the name must still lead here once both locks are held.
        let closed = current()
            .and_then(hold)
            .and_then(|reservation| Room::reserved(dir, reservation))
            .and_then(|_room| current().map(drop));
        match closed {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                if std::time::Instant::now() > limit {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "o aplicativo não encerrou a tempo",
                    ));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            other => return other,
        }
    }
}
