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

pub(super) struct Domain {
    receipt: install_receipt::Grant,
    setup: Option<visual_request::Decisions>,
    installer: installer::Plan,
    managed: managed::Plan,
    command: Command,
    trace: bool,
    roles: Vec<String>,
    launch: Option<&'static str>,
    window: bool,
    app: Option<AdmittedApp>,
}

const PROPERTIES: [&str; 4] = ["system_server", "lmkd", "lmkd", "servicemanager"];

pub(super) fn stream(control: &UnixStream) -> io::Result<UnixStream> {
    let file = unix_rights::receive_marked_descriptor(control.as_fd())?;
    let endpoint = UnixStream::from(OwnedFd::from(file));
    endpoint.peer_addr()?;
    Ok(endpoint)
}

fn receive(command: &mut Command, control: &UnixStream) -> io::Result<String> {
    let endpoint = stream(control)?;
    Ok(process::inherit_private_fd(command, endpoint.into()).to_string())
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
        let mut roles = [
            "servicemanager",
            "system_server",
            "apexd",
            "hal_health_default",
            "lmkd",
            "lmkd",
            "audioserver",
            "gatekeeperd",
            "keystore",
        ]
        .map(String::from)
        .to_vec();
        let launch = match phase {
            Phase::Install => None,
            Phase::Prepare => Some("--direct-provision-no-metrics"),
            Phase::Preview(_, Some(owner)) => {
                roles.push("hal_graphics_allocator_default".into());
                roles.push(format!("visual-{}", owner.entry.app.stem()));
                Some("--direct-visual-no-metrics")
            }
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        };
        roles.extend(["shell", "netd", "vold", "installd"].map(String::from));
        let mut command = crate::platforms::process::sealed(std::env::current_exe()?);
        command
            .current_dir(crate::platforms::runtime::root())
            .args(["__hosted", "binder-domain"]);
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
            launch,
            app: match phase {
                Phase::Preview(_, Some(owner)) => Some(owner.entry.app),
                _ => None,
            },
            window: matches!(phase, Phase::Preview(Some(_), _)),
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
        let plan = format!(
            "{}|{}|{}\n",
            u8::from(self.window),
            self.roles.join(","),
            PROPERTIES.join(",")
        );
        control.write_all(plan.as_bytes())?;
        let command = &mut self.command;
        command
            .stdin(Stdio::piped())
            .stdout(log(logs, "authority.stdout")?)
            .stderr(log(logs, "authority.stderr")?);
        process::inherit_adapter_endpoint(command, policy);
        command.args(["--private-display", "1"]);
        if self.app.is_some() {
            command.arg(if self.window {
                "--visual-window"
            } else {
                "--visual-preview"
            });
            process::inherit_adapter_endpoint(command, stream(&control)?);
            if self.window {
                process::inherit_adapter_endpoint(command, stream(&control)?);
            }
        }
        let (compiler, endpoint) = UnixStream::pair()?;
        command.arg("--artd-control");
        process::inherit_adapter_endpoint(command, endpoint);
        let artd =
            artd::Supervisor::new(command, compiler, logs, store, binding).with_trace(self.trace);
        if let Some(flag) = self.launch {
            command.arg(flag);
            for _ in 0..2 {
                process::inherit_adapter_endpoint(command, stream(&control)?);
            }
        } else {
            command.arg("--install-no-metrics");
        }
        let areas = logs.join("session/dev/__properties__");
        let mut grants = Vec::new();
        let (manager_peer, manager_properties) = UnixStream::pair()?;
        let (address, manager_address) = UnixStream::pair()?;
        let (system_peer, system_properties) = UnixStream::pair()?;
        let fd = process::inherit_private_fd(command, system_peer.into());
        grants.push(format!("{fd}:system_server"));
        for role in &PROPERTIES[1..3] {
            grants.push(format!("{}:{role}", receive(command, &control)?));
        }
        let fd = process::inherit_private_fd(command, manager_peer.into());
        grants.push(format!("{fd}:servicemanager"));
        command
            .arg("--properties")
            .arg(&areas)
            .arg(grants.join(","))
            .arg("-");
        command.arg("--readiness");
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
        let mut clients = Vec::new();
        let mut services = Vec::new();
        let mut plan = Some(self.installer);
        let mut installer = None;
        let mut system = Some((self.managed, system_properties));
        let mut managed = None;
        for (index, role) in self.roles.iter().enumerate() {
            let (server, client) = UnixStream::pair()?;
            let fd = process::inherit_private_fd(command, server.into());
            let mut participant = format!("{fd}:{role}");
            if index == 0 {
                participant.push_str(&format!(":{read}:{write}"));
            }
            command.arg(participant);
            // The second lmkd endpoint is reserved for recovery. The hosted
            // profile currently never requests a replacement.
            let spare = role == "lmkd" && self.roles[..index].iter().any(|prior| prior == role);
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
                reopen: self.launch.is_some(),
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
