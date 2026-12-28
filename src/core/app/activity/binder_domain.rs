//! Fixed hosted Binder topology. Only the service ends still owned by the
//! adapter cross SCM_RIGHTS. The policy and server ends stay with the Core.
use super::{binder_policy::Running, *};
use crate::platforms::{fd_events, unix_rights};
use std::os::{
    fd::{AsFd, OwnedFd},
    unix::fs::OpenOptionsExt,
};

#[path = "artd.rs"]
mod artd;
#[path = "child_sample.rs"]
pub(super) mod child_sample;
#[path = "direct_domain.rs"]
pub(super) mod direct;
#[path = "installer.rs"]
mod installer;
pub(super) use installer::DispatchGate;
#[path = "managed.rs"]
mod managed;

use crate::android::binder::FixturePrincipal as Principal;
use layout::{Mode as BrokerMode, PROPERTIES};
#[path = "broker_layout.rs"]
mod layout;
#[path = "session_broker.rs"]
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

impl Domain {
    pub(super) fn prepare(
        phase: &Phase,
        adapter: &Command,
        client: &Path,
        digest: &str,
        decisions: visual_request::Decisions,
    ) -> io::Result<Self> {
        let (mode, app) = match phase {
            Phase::Install => (BrokerMode::Install, None),
            Phase::Prepare => (BrokerMode::Prepare, None),
            Phase::Preview(window, Some(owner)) => (
                if window.is_some() { BrokerMode::Window } else { BrokerMode::Preview },
                Some(owner.entry.app),
            ),
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        };
        let roles = layout::roles(app);
        let mut command = crate::platforms::process::sealed(std::env::current_exe()?);
        command
            .current_dir(crate::platforms::runtime::root())
            .args(["__hosted", "session-broker", mode.tag(), app.map_or("-", |a| a.stem())]);
        for (key, value) in adapter.get_envs() {
            if let Some(value) = value {
                command.env(key, value);
            } else {
                command.env_remove(key);
            }
        }
        if matches!(phase, Phase::Preview(Some(Window::Measure(_)), _)) {
            command.env("AETHER_STARTUP_MARKS", "1");
        } else {
            command.env_remove("AETHER_STARTUP_MARKS");
        }
        // activity derives this from LaunchLogs once. Copying an environment
        // into a child is transport, never permission to start observation.
        let trace = decisions.trace;
        Ok(Self {
            setup: matches!(phase, Phase::Prepare).then(|| decisions.clone()),
            managed: managed::Plan::new(&command, phase, digest, decisions.clone(), trace)?,
            receipt: decisions.receipt,
            installer: installer::Plan::new(decisions.dispatch, phase, client, digest, trace)?,
            command,
            trace,
            roles,
            mode,
            app,
        })
    }

    pub(super) fn launch(
        mut self,
        mut control: UnixStream,
        policy: UnixStream,
        logs: &Path,
        store: &Path,
        binding: volume::Binding,
    ) -> io::Result<Broker> {
        control.set_read_timeout(Some(Duration::from_secs(5)))?;
        control.set_write_timeout(Some(Duration::from_secs(5)))?;
        binding.checked(store)?;
        // Compare the complete, ordered plan before granting any endpoint.
        let mut plan = if self.mode == BrokerMode::Window {
            String::from("1|")
        } else {
            String::from("0|")
        };
        for (index, (name, _)) in self.roles.iter().enumerate() {
            if index != 0 {
                plan.push(',');
            }
            plan.push_str(name);
        }
        plan.push('|');
        plan.push_str(&PROPERTIES.map(|(name, _)| name).join(","));
        plan.push('\n');
        control.write_all(plan.as_bytes())?;
        let command = &mut self.command;
        command
            .stdin(Stdio::piped())
            .stdout(log(logs, "authority.stdout")?)
            .stderr(log(logs, "authority.stderr")?);
        let areas = logs.join("session/dev/__properties__");
        command.arg(&areas);
        process::inherit_adapter_endpoint(command, policy);
        if self.mode.visual() {
            process::inherit_adapter_endpoint(command, stream(&control)?);
            if self.mode == BrokerMode::Window {
                process::inherit_adapter_endpoint(command, stream(&control)?);
            }
        }
        let (compiler, endpoint) = UnixStream::pair()?;
        process::inherit_adapter_endpoint(command, endpoint);
        let artd =
            artd::Supervisor::new(command, compiler, logs, store, binding).with_trace(self.trace);
        if self.mode != BrokerMode::Install {
            for _ in 0..2 {
                process::inherit_adapter_endpoint(command, stream(&control)?);
            }
        }
        let (manager_peer, manager_properties) = UnixStream::pair()?;
        let (address, manager_address) = UnixStream::pair()?;
        let (system_peer, system_properties) = UnixStream::pair()?;
        process::inherit_adapter_endpoint(command, system_peer);
        for _ in &PROPERTIES[1..3] {
            process::inherit_adapter_endpoint(command, stream(&control)?);
        }
        process::inherit_adapter_endpoint(command, manager_peer);
        process::inherit_adapter_endpoint(command, address);
        for name in ["u:object_r:servicemanager_prop:s0", "properties_serial"] {
            let file = File::options()
                .read(true)
                .write(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(areas.join(name))?;
            if !file.metadata()?.is_file() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let fd = process::inherit_private_fd(command, file.into());
            command.arg(fd.to_string());
        }
        let [reader, writer] = fd_events::pipe(true)?;
        let mut manager = Some((reader.try_clone()?, manager_address, manager_properties));
        let read = process::inherit_private_fd(command, reader);
        let write = process::inherit_private_fd(command, writer);
        command.arg(read.to_string()).arg(write.to_string());
        let mut clients = Vec::with_capacity(self.roles.len());
        let mut services = Vec::new();
        let mut plan = Some(self.installer);
        let mut installer = None;
        let mut system = Some((self.managed, system_properties));
        let mut managed = None;
        let mut lmkd = false;
        for (index, (role, principal)) in self.roles.iter().enumerate() {
            let (server, client) = UnixStream::pair()?;
            process::inherit_adapter_endpoint(command, server);
            let spare = matches!(principal, Principal::Lmkd) && std::mem::replace(&mut lmkd, true);
            let client = if role == "system_server" {
                let (owner, remote) = UnixStream::pair()?;
                let (plan, properties) = system.take().ok_or(io::ErrorKind::InvalidData)?;
                managed = Some(plan.bind(logs, store, binding, client, properties, owner));
                remote
            } else if role == "shell" {
                let (owner, remote) = UnixStream::pair()?;
                installer = Some(
                    plan.take()
                        .ok_or(io::ErrorKind::InvalidData)?
                        .bind(logs, client, owner)?,
                );
                remote
            } else if !spare && let Some(spec) = Service::profile(role) {
                let (owner, remote) = UnixStream::pair()?;
                let mut service = Service::prepare(spec, command, logs, owner, client)?;
                if index == 0 {
                    let (notify, address, properties) =
                        manager.take().ok_or(io::ErrorKind::InvalidData)?;
                    service.manager_grants(notify, address, properties)?;
                }
                services.push(service);
                remote
            } else {
                client
            };
            clients.push(File::from(OwnedFd::from(client)));
        }
        // Grant the optional journal only after preparing all sibling commands.
        session::grant_trace(command, self.trace, logs);
        let child = Running(command.spawn()?);
        drop(self.command);
        for file in &clients {
            unix_rights::send_marked_file(control.as_fd(), file)?;
        }
        control.write_all(&child.0.id().to_le_bytes())?;
        control.set_read_timeout(None)?;
        Ok(Broker {
            artd: Some(artd),
            installer,
            managed,
            child,
            control,
            services,
            grants: grants::Session {
                trace: self.trace,
                receipt: self.receipt,
                setup: self.setup,
                store: store.to_owned(),
                binding,
                reopen: self.mode != BrokerMode::Install,
                app: self.app,
            },
        })
    }
}

#[path = "binder_grants.rs"]
mod grants;
pub(super) use grants::internal_vold;
#[path = "binder_services.rs"]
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

impl Drop for Broker {
    fn drop(&mut self) {
        // The authority plays the kernel driver, which outlives every service
        // process. Fields drop in declaration order, which would reap the
        // authority first: a service thread still in joinThreadPool then reads
        // EIO and libbinder aborts it. Reap the services while it is alive.
        self.services.clear();
    }
}

impl Broker {
    pub(super) fn supervise(mut self) -> io::Result<()> {
        let Some(compiler) = self.artd.take() else {
            return self.monitor();
        };
        let installer = self.installer.take().ok_or(io::ErrorKind::InvalidData)?;
        let server = self.managed.take().ok_or(io::ErrorKind::InvalidData)?;
        std::thread::scope(|scope| {
            let managed = scope.spawn(move || server.serve());
            let shell = scope.spawn(move || installer.serve());
            let worker = scope.spawn(move || compiler.serve());
            // monitor consumes the broker guard, closing the compiler channel
            // even when the adapter disconnects early.
            let result = self.monitor();
            let compiled = worker
                .join()
                .map_err(|_| io::Error::other("artd supervisor failed"))?;
            let installed = shell
                .join()
                .map_err(|_| io::Error::other("installer supervisor failed"))?;
            let served = managed
                .join()
                .map_err(|_| io::Error::other("server supervisor failed"))?;
            result.and(compiled).and(installed).and(served)
        })
    }

    fn monitor(mut self) -> io::Result<()> {
        // One monitor blocks on all control sockets. Only the requested
        // service can transition. All live guards reap on early return.
        loop {
            let interests: Vec<_> = std::iter::once(&self.control)
                .chain(self.services.iter().map(|service| &service.control))
                .map(|channel| fd_events::Interest {
                    fd: channel.as_fd(),
                    read: true,
                    write: false,
                })
                .collect();
            let events = match fd_events::poll(&interests, None) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                result => result?,
            };
            for (index, event) in events.into_iter().enumerate().rev() {
                if !event.read && !event.error && !event.hangup && !event.invalid {
                    continue;
                }
                if index == 0 {
                    let mut op = [0];
                    self.control.read_exact(&mut op)?;
                    if services::request(&mut self.control, &mut self.child, false, op[0])? {
                        if !self.services.is_empty() {
                            return Err(io::Error::other("Binder exited with pending services"));
                        }
                        return Ok(());
                    }
                } else if self.services[index - 1].advance(&self.grants)? {
                    self.services.swap_remove(index - 1);
                }
            }
        }
    }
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
