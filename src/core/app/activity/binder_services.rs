//! Each worker receives one private Binder client and only its named grants.
//! No process identifiers or executable paths are accepted from the adapter.
use super::*;

pub(super) struct Profile {
    marker: u8,
    name: &'static str,
    program: &'static str,
    flags: &'static [&'static str],
}

enum State {
    Pending(Box<Command>, std::path::PathBuf, Profile),
    Active(Running, Option<grants::Settings>),
}

pub(super) struct Service {
    pub(super) control: UnixStream,
    state: State,
    stop_sample: Option<(std::path::PathBuf, &'static str)>,
}

impl Service {
    pub(super) fn profile(role: &str) -> Option<Profile> {
        let (marker, name, program, flags): (_, _, _, &'static [&str]) = match role {
            "servicemanager" => (b'M', "manager", "binder-service-manager", &[]),
            "apexd" => (b'E', "provider", "apex-service", &["apexd", "-"]),
            "hal_health_default" => (b'H', "health", "health", &[]),
            "gatekeeperd" => (b'D', "gatekeeper", "gatekeeperd", &[]),
            "keystore" => (b'S', "keystore", "keystore", &[]),
            "lmkd" => (b'L', "lmkd", "lmkd", &[]),
            "installd" => (b'I', "installd", "installd", &[]),
            "vold" => (b'V', "vold", "vold", &[]),
            "netd" => (b'N', "netd", "netd", &["--dnsresolver"]),
            "audioserver" => (b'A', "audio", "audioserver", &["--parameters"]),
            "hal_graphics_allocator_default" => {
                (b'G', "graphics-allocator", "graphics-allocator", &[])
            }
            _ => return None,
        };
        Some(Profile {
            marker,
            name,
            program,
            flags,
        })
    }

    pub(super) fn command(
        spec: &Profile,
        parent: Option<&Command>,
        logs: &Path,
        client: UnixStream,
    ) -> io::Result<Command> {
        let mut command = match parent {
            Some(parent) => crate::platforms::process::sealed(parent.get_program()),
            None => crate::platforms::process::sealed(std::env::current_exe()?),
        };

        command
            .current_dir(crate::platforms::runtime::root())
            .arg("__hosted");
        if let Some(parent) = parent {
            for (key, value) in parent.get_envs() {
                if let Some(value) = value {
                    command.env(key, value);
                } else {
                    command.env_remove(key);
                }
            }
        } else {
            command.env_clear();
        }
        if matches!(spec.name, "manager" | "provider") {
            command
                .args(["linux-launch", spec.program, "--no-trace"])
                .env_remove("AETHER_VERIFIED_FRAMEWORK_CACHE")
                .env("AETHER_TEST_SESSION_PROPERTIES", logs.join("session"));
            if spec.name == "manager" {
                command.arg("remote");
            } else {
                let archive = PROFILE
                    .lines()
                    .find_map(|line| line.strip_prefix("--apex-archive "))
                    .ok_or(io::ErrorKind::InvalidData)?;
                command
                    .env(
                        "AETHER_TEST_PROJECTED_APEX",
                        crate::platforms::runtime::root().join(archive),
                    )
                    .env("AETHER_TEST_ROLE_APEX", logs.join("role-apex.tsv"))
                    .env(
                        "AETHER_TEST_APEX_INVENTORY",
                        logs.join("projected-apex.tsv"),
                    )
                    .env("AETHER_TEST_TETHERING_APEX", "1");
            }
        } else {
            command.arg(spec.program);
        }
        process::inherit_adapter_endpoint(&mut command, client);
        command.args(spec.flags).stdin(Stdio::piped());
        Ok(command)
    }

    pub(super) fn prepare(
        spec: Profile,
        parent: &Command,
        logs: &Path,
        control: UnixStream,
        client: UnixStream,
    ) -> io::Result<Self> {
        control.set_write_timeout(Some(Duration::from_secs(5)))?;
        let command = Self::command(&spec, Some(parent), logs, client)?;
        Ok(Self {
            control,
            stop_sample: None,
            state: State::Pending(Box::new(command), logs.to_owned(), spec),
        })
    }

    pub(super) fn manager_grants(
        &mut self,
        notify: OwnedFd,
        address: UnixStream,
        properties: UnixStream,
    ) -> io::Result<()> {
        let State::Pending(command, _, spec) = &mut self.state else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        if spec.name != "manager" {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Self::manager_endpoints(command, notify, address, properties);
        Ok(())
    }

    pub(super) fn manager_endpoints(
        command: &mut Command,
        notify: OwnedFd,
        address: UnixStream,
        properties: UnixStream,
    ) {
        let fd = process::inherit_private_fd(command, notify);
        command.arg(fd.to_string());
        process::inherit_adapter_endpoint(command, address);
        process::inherit_adapter_endpoint(command, properties);
    }

    pub(super) fn advance(&mut self, grants: &grants::Session) -> io::Result<bool> {
        match &mut self.state {
            State::Pending(command, logs, spec) => {
                let mut marker = [0];
                self.control.read_exact(&mut marker)?;
                if marker[0] != spec.marker {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                grants.configure(spec.name, command, &mut self.control, logs)?;
                command
                    .stdout(log(logs, &format!("{}.stdout", spec.name))?)
                    .stderr(log(logs, &format!("{}.stderr", spec.name))?);
                let settings = if spec.name == "installd" && grants.reopen {
                    Some(grants.settings(logs)?)
                } else {
                    None
                };
                let child = Running(command.spawn()?);
                self.control.write_all(&child.0.id().to_le_bytes())?;
                // Pending already owns the log directory. Move it only once
                // the adapter can request termination of this exact child.
                if grants.trace
                    && matches!(
                        spec.name,
                        "installd" | "provider" | "gatekeeper" | "keystore" | "vold"
                    )
                {
                    self.stop_sample = Some((std::mem::take(logs), spec.name));
                }
                self.state = State::Active(child, settings);
                Ok(false)
            }
            State::Active(child, settings) => {
                let mut op = [0];
                self.control.read_exact(&mut op)?;
                match op[0] {
                    b'U' => {
                        settings
                            .take()
                            .ok_or(io::ErrorKind::InvalidInput)?
                            .verify(grants, &mut self.control)?;
                        Ok(false)
                    }
                    b'T' if settings.is_some() => Err(io::ErrorKind::PermissionDenied.into()),
                    b'T' => {
                        let observed = self
                            .stop_sample
                            .take()
                            .map(|(logs, name)| {
                                child_sample::record(
                                    &logs,
                                    child,
                                    &format!("worker.{name}.before_stop"),
                                )
                            })
                            .transpose();
                        // Reap even if the diagnostic destination disappeared.
                        let done = request(&mut self.control, child, true, b'T')?;
                        observed?;
                        Ok(done)
                    }
                    action => request(&mut self.control, child, true, action),
                }
            }
        }
    }
}

pub(super) fn request(
    control: &mut UnixStream,
    child: &mut Running,
    service: bool,
    action: u8,
) -> io::Result<bool> {
    let status = match action {
        b'P' => child.0.try_wait()?,
        b'W' => process::wait_for_exit(&mut child.0, Duration::from_secs(12), [], |_, _| {})?,
        b'T' if service => {
            child.stop_reporting("Binder child", |code| {
                control.write_all(&code.to_le_bytes())
            })?;
            return Ok(true);
        }
        b'K' => {
            child.0.kill()?;
            process::wait_for_exit(&mut child.0, Duration::from_secs(3), [], |_, _| {})?
        }
        _ => return Err(io::ErrorKind::InvalidData.into()),
    };
    if let Some(status) = status {
        let result = Running::reported_code(status);
        control.write_all(&result.to_le_bytes())?;
        return if (service && result == -libc::SIGTERM) || (!service && status.success()) {
            Ok(true)
        } else {
            Err(io::Error::other(format!("Binder child: {status}")))
        };
    }
    if action != b'P' {
        return Err(io::ErrorKind::TimedOut.into());
    }
    control.write_all(&i32::MAX.to_le_bytes())?;
    Ok(false)
}

#[cfg(test)]
mod reconstrucao_stop {
    use super::*;

    #[test]
    fn status_is_not_proof_of_a_stop_request() -> io::Result<()> {
        binder_policy::check_stop_reply(|mut child, mut control| {
            let mut op = [0];
            control.read_exact(&mut op)?;
            assert!(request(&mut control, &mut child, true, op[0])?);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_manager_receives_readiness_descriptors() -> io::Result<()> {
        for role in ["servicemanager", "apexd"] {
            let (client, _server) = UnixStream::pair()?;
            let (owner, _peer) = UnixStream::pair()?;
            let mut service = Service::prepare(
                Service::profile(role).unwrap(),
                &Command::new("unused"),
                Path::new("unused"),
                owner,
                client,
            )?;
            let [notify, _] = fd_events::pipe(true)?;
            let (address, properties) = UnixStream::pair()?;
            let result = service.manager_grants(notify, address, properties);
            assert_eq!(result.is_ok(), role == "servicemanager");
            let State::Pending(command, _, _) = service.state else {
                unreachable!()
            };
            let args = command.get_args().collect::<Vec<_>>();
            if role == "servicemanager" {
                assert_eq!(args[4], "remote");
                assert_eq!(args.len(), 9);
                assert!(
                    args[5..]
                        .iter()
                        .all(|fd| fd.to_str().unwrap().parse::<i32>().is_ok())
                );
            } else {
                assert_eq!(args[5], "apexd");
                assert_eq!(args[6], "-");
            }
        }
        Ok(())
    }

    #[test]
    fn dormant_role_cannot_start_a_different_service() -> io::Result<()> {
        assert!(Service::profile("system_server").is_none());
        let (client, _server) = UnixStream::pair()?;
        let (owner, mut peer) = UnixStream::pair()?;
        let mut service = Service::prepare(
            Service::profile("hal_health_default").unwrap(),
            &Command::new("unused"),
            Path::new("unused"),
            owner,
            client,
        )?;
        peer.write_all(b"N")?;
        assert_eq!(
            service
                .advance(&grants::Session::default())
                .unwrap_err()
                .kind(),
            io::ErrorKind::PermissionDenied
        );
        Ok(())
    }

    #[test]
    fn service_is_started_once_and_collected_by_its_owner() -> io::Result<()> {
        for marker in *b"HT" {
            let (control, mut peer) = UnixStream::pair()?;
            let child = Running(
                crate::platforms::process::sealed("/bin/sleep")
                    .arg("30")
                    .spawn()?,
            );
            let mut service = Service {
                control,
                state: State::Active(child, None),
                stop_sample: None,
            };
            peer.write_all(&[marker])?;
            if marker == b'H' {
                assert_eq!(
                    service
                        .advance(&grants::Session::default())
                        .unwrap_err()
                        .kind(),
                    io::ErrorKind::InvalidData
                );
            } else {
                assert!(service.advance(&grants::Session::default())?);
                let mut response = [0; 4];
                peer.read_exact(&mut response)?;
                assert_eq!(i32::from_le_bytes(response), -libc::SIGTERM);
            }
        }
        Ok(())
    }

    #[test]
    fn broker_reaps_services_before_the_authority() -> io::Result<()> {
        // Observe NOTE_EXIT directly. Concurrent forks can hold inherited
        // pipe writers past the exit of either child and delay or reorder EOF.
        let queue = fd_events::ReadQueue::new()?;
        let watched_child = || -> io::Result<Running> {
            let mut child = Running(
                crate::platforms::process::sealed("/bin/sleep")
                    .arg("30")
                    .spawn()?,
            );
            let early = process::watch_child(
                &queue,
                &mut child.0,
                std::time::Instant::now(),
                Duration::from_secs(2),
            )?;
            assert!(early.is_none(), "child exited before broker teardown");
            Ok(child)
        };
        // Register in the opposite order from the required teardown.
        let authority = watched_child()?;
        let service = watched_child()?;
        let expected = [Some(service.0.id()), Some(authority.0.id())];
        let (control, _peer) = UnixStream::pair()?;
        let (service_control, _service_peer) = UnixStream::pair()?;
        drop(Broker {
            artd: None,
            installer: None,
            managed: None,
            child: authority,
            control,
            services: vec![Service {
                control: service_control,
                state: State::Active(service, None),
                stop_sample: None,
            }],
            grants: grants::Session::default(),
        });
        let order = queue
            .wait(2, Some(Duration::from_secs(2)))?
            .into_iter()
            .map(|event| event.exit_pid)
            .collect::<Vec<_>>();
        assert_eq!(order, expected, "service, then authority");
        Ok(())
    }

    #[test]
    fn stop_sample_precedes_reap_even_if_log_is_missing() -> io::Result<()> {
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let root =
            std::env::temp_dir().join(format!("child-sample-{:x}", u128::from_le_bytes(nonce)));
        fs::create_dir(&root)?;
        let path = root.join("activation.jsonl");
        for available in [false, true] {
            if available {
                File::create_new(&path)?;
            }
            let (control, mut peer) = UnixStream::pair()?;
            let child = Running(
                crate::platforms::process::sealed("/bin/sleep")
                    .arg("30")
                    .spawn()?,
            );
            let pid = child.0.id();
            let mut s = Service {
                control,
                state: State::Active(child, None),
                stop_sample: Some((root.clone(), "provider")),
            };
            peer.write_all(b"T")?;
            let result = s.advance(&grants::Session::default());
            let mut response = [0; 4];
            peer.set_read_timeout(Some(Duration::from_secs(2)))?;
            peer.read_exact(&mut response)?;
            assert_eq!(i32::from_le_bytes(response), -libc::SIGTERM);
            if available {
                assert!(result?);
                let line = fs::read_to_string(&path)?;
                assert_eq!(line.lines().count(), 1);
                assert!(line.contains("worker.provider.before_stop"));
                assert!(line.contains(&format!(r#""pid":{pid},"#)));
                assert!(line.contains("start_ticks"));
            } else {
                assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound);
            }
        }
        fs::remove_file(path)?;
        fs::remove_dir(root)
    }
}
