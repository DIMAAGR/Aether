//! Build the authority command and transfer one endpoint per layout slot.
//! The adapter must receive every client before it sees the broker PID.
use crate::core::constants::logs as log_files;
use crate::core::constants::session as session_files;
use crate::core::constants::environment as env_keys;
use super::*;

impl Domain {
    pub(in super::super) fn prepare(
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
        copy_env(&mut command, adapter.get_envs());
        if matches!(phase, Phase::Preview(Some(Window::Measure(_)), _)) {
            command.env(env_keys::STARTUP_MARKS, "1");
        } else {
            command.env_remove(env_keys::STARTUP_MARKS);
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

    pub(in super::super) fn launch(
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
            .stdout(log(logs, log_files::AUTHORITY_STDOUT)?)
            .stderr(log(logs, log_files::AUTHORITY_STDERR)?);
        let areas = logs.join(session_files::PROPERTIES_DIR);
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
