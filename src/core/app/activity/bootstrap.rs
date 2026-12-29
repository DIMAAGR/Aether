//! Diagnostic CLI and hosted worker entry points. Keep confinement before
//! any activation wait, and resolve the temporary directory before confinement.
#[cfg(feature = "keystore")]
use super::{AdmittedApp, catalog};
use super::{app_worker, execute};
#[cfg(feature = "keystore")]
use std::os::unix::net::UnixStream;
use std::{fs::File, io, path::Path, time::Duration};

/// The visual diagnostic uses only a previously provisioned visual volume.
/// The Activity Probe installation and admission profile remain independent.
/// A failed install leaves evidence and is never silently retried or replaced.
pub fn run(name: &str, apk: &Path, install: bool) -> io::Result<bool> {
    execute(name, apk, install, false, None)
}

/// Observe one submitted buffer only, without claiming interactive presentation.
pub fn preview(name: &str, apk: &Path) -> io::Result<bool> {
    execute(name, apk, false, true, None)
}

/// Run the signed visual fixture until close, optionally bounded in the lab.
pub fn window(name: &str, apk: &Path, seconds: u16) -> io::Result<bool> {
    if seconds > 300 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    execute(name, apk, false, true, Some(seconds))
}

/// Called by a hosted worker before it loads the linker. When the Core
/// composed a confinement profile for this worker, apply it or fail closed.
/// Returns the time spent, or None when this worker has no profile.
pub fn confine_worker() -> io::Result<Option<Duration>> {
    let wait = match std::env::var_os(app_worker::WAIT_FOR_ACTIVITY) {
        None => false,
        Some(value) if value == "1" => true,
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    match std::env::var(app_worker::CONFINEMENT) {
        Ok(profile) => {
            // Resolved before confinement, which denies confstr's lookup.
            crate::platforms::memory::file::temporary_directory()?;
            let spent = crate::platforms::confinement::apply(&profile)?;
            if wait {
                use std::os::fd::AsFd;
                let input = File::from(io::stdin().as_fd().try_clone_to_owned()?);
                app_worker::wait_for_activity(input)?;
            }
            Ok(Some(spent))
        }
        Err(std::env::VarError::NotPresent) if !wait => Ok(None),
        Err(_) => Err(io::ErrorKind::InvalidData.into()),
    }
}

#[cfg(feature = "keystore")]
#[doc(hidden)]
pub fn launch_client(channel: UnixStream, digest: &str) -> io::Result<()> {
    let app = AdmittedApp::from_digest(digest).ok_or(io::ErrorKind::InvalidInput)?;
    let (signer, component) = catalog::Entry::pins(app)?;
    let mut cert = [0; 32];
    for (i, byte) in cert.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&signer[2 * i..2 * i + 2], 16)
            .map_err(|_| io::ErrorKind::InvalidData)?;
    }
    crate::android::binder::host_service::launch::run(
        channel,
        app.package(),
        app.version(),
        component,
        &cert,
    )
}
