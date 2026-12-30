//! Fixed hosted Binder topology. Only the service ends still owned by the
//! adapter cross SCM_RIGHTS. The policy and server ends stay with the Core.
use super::{binder_policy::Running, *};
use crate::platforms::{fd_events, unix_rights};
use std::{
    ffi::OsStr,
    os::{
        fd::{AsFd, OwnedFd},
        unix::fs::OpenOptionsExt,
    },
};

mod artd;
mod broker;
mod participants;
pub(super) mod child_sample;
pub(super) mod direct;
mod installer;
pub(super) use installer::DispatchGate;
mod managed;

use crate::android::binder::FixturePrincipal as Principal;
use layout::{Mode as BrokerMode, PROPERTIES};
#[path = "../broker_layout.rs"]
mod layout;
#[path = "../session_broker.rs"]
mod session;
pub use session::session_broker;

pub(super) struct Domain {
    receipt: install_receipt::Grant,
    setup: Option<visual_request::Decisions>,
    installer: installer::Plan,
    managed: managed::Plan,
    command: Command,
    trace: bool,
    roles: Vec<layout::Role>,
    mode: BrokerMode,
    app: Option<AdmittedApp>,
}

pub(super) fn stream(control: &UnixStream) -> io::Result<UnixStream> {
    let file = unix_rights::receive_marked_descriptor(control.as_fd())?;
    let endpoint = UnixStream::from(OwnedFd::from(file));
    endpoint.peer_addr()?;
    Ok(endpoint)
}

pub(super) fn log(logs: &Path, name: &str) -> io::Result<File> {
    File::options()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(logs.join(name))
}

fn log_reader(logs: &Path, name: &str, output: &File) -> io::Result<File> {
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(logs.join(name))?;
    let (a, b) = (file.metadata()?, output.metadata()?);
    if !a.is_file() || (a.dev(), a.ino()) != (b.dev(), b.ino()) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(file)
}

/// Pass on what `source` sets and what it removes. The child inherits the rest
/// from this process, so a removal is a decision as much as a value is.
pub(super) fn copy_env<'a>(
    command: &mut Command,
    source: impl IntoIterator<Item = (&'a OsStr, Option<&'a OsStr>)>,
) {
    for (key, value) in source {
        match value {
            Some(value) => command.env(key, value),
            None => command.env_remove(key),
        };
    }
}

/// The value of one option of the pinned profile. `option` ends in a space.
pub(super) fn profile_path(option: &str) -> io::Result<&'static str> {
    PROFILE
        .lines()
        .find_map(|line| line.strip_prefix(option))
        .ok_or(io::ErrorKind::InvalidData.into())
}

mod grants;
pub(super) use grants::internal_vold;
mod services;
use services::Service;

pub(super) struct Broker {
    artd: Option<artd::Supervisor>,
    installer: Option<installer::Client>,
    managed: Option<managed::Server>,
    child: Running,
    control: UnixStream,
    services: Vec<Service>,
    grants: grants::Session,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn broker(program: &str) -> io::Result<(Broker, UnixStream)> {
        let (control, client) = UnixStream::pair()?;
        let child = Running(
            crate::platforms::process::sealed("/bin/sh")
                .args(["-c", program])
                .spawn()?,
        );
        Ok((
            Broker {
                artd: None,
                installer: None,
                managed: None,
                child,
                control,
                services: Vec::new(),
                grants: grants::Session::default(),
            },
            client,
        ))
    }

    #[test]
    fn wait_reports_recorded_status() -> io::Result<()> {
        for code in [0, 17] {
            let (worker, mut client) = broker(&format!("exit {code}"))?;
            client.write_all(b"W")?;
            assert_eq!(worker.supervise().is_ok(), code == 0);
            let mut response = [0; 4];
            client.read_exact(&mut response)?;
            assert_eq!(i32::from_le_bytes(response), code);
        }
        Ok(())
    }

    #[test]
    fn poll_then_disconnect_or_cancel_reaps_child() -> io::Result<()> {
        for action in [b"".as_slice(), b"K", b"X"] {
            let (worker, mut client) = broker("exec /bin/sleep 30")?;
            client.set_read_timeout(Some(Duration::from_secs(3)))?;
            let monitor = std::thread::spawn(move || worker.supervise());
            let mut reply = [0; 4];
            client.write_all(b"P")?;
            client.read_exact(&mut reply)?;
            assert_eq!(i32::from_le_bytes(reply), i32::MAX);
            client.write_all(action)?;
            if action == b"K" {
                client.read_exact(&mut reply)?;
                assert_eq!(i32::from_le_bytes(reply), -libc::SIGKILL);
            }
            drop(client);
            assert!(monitor.join().unwrap().is_err());
        }
        Ok(())
    }

    #[test]
    fn non_socket_cannot_be_a_binder_peer() -> io::Result<()> {
        let (control, client) = UnixStream::pair()?;
        unix_rights::send_marked_file(client.as_fd(), &File::open("/dev/null")?)?;
        assert!(stream(&control).is_err());
        Ok(())
    }
}
