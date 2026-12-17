//! Only Binder's authorized activation channel can start a generation.
use super::*;
use std::{ffi::OsString, path::PathBuf, time::Instant};

pub(super) struct Supervisor {
    control: UnixStream,
    logs: PathBuf,
    store: PathBuf,
    binding: volume::Binding,
    program: OsString,
    env: Vec<(OsString, Option<OsString>)>,
    trace: bool,
    generation: u32,
    current: Option<Running>,
}

impl Supervisor {
    pub(super) fn new(
        parent: &Command,
        control: UnixStream,
        logs: &Path,
        store: &Path,
        binding: volume::Binding,
    ) -> Self {
        Self {
            control,
            logs: logs.into(),
            store: store.into(),
            binding,
            program: parent.get_program().into(),
            env: parent
                .get_envs()
                .map(|(k, v)| (k.into(), v.map(Into::into)))
                .collect(),
            trace: parent
                .get_envs()
                .any(|(k, v)| k == "AETHER_TEST_ACTIVATION_TRACE" && v == Some("1".as_ref())),
            generation: 0,
            current: None,
        }
    }

    pub(super) fn serve(mut self) -> io::Result<()> {
        let queue = fd_events::ReadQueue::new()?;
        queue.change(self.control.as_fd(), Some(1))?;
        loop {
            let events = match queue.wait(2, None) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                other => other?,
            };
            if let Some(child) = &mut self.current
                && child.0.try_wait()?.is_some()
            {
                self.retire()?;
            }
            for event in events {
                if event.error {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                if event.token != 1 {
                    continue;
                }
                if event.hangup {
                    return self.retire();
                }
                let endpoint = stream(&self.control)?;
                self.control
                    .set_write_timeout(Some(Duration::from_secs(2)))?;
                if self.current.is_some() {
                    self.control.write_all(&[2])?;
                    continue;
                }
                if let Err(error) = self.start(endpoint, &queue) {
                    let _ = self.control.write_all(&[0]);
                    return Err(error);
                }
                self.control.write_all(&[1])?;
            }
        }
    }

    fn start(&mut self, endpoint: UnixStream, queue: &fd_events::ReadQueue) -> io::Result<()> {
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or(io::ErrorKind::InvalidData)?;
        let name = format!("artd-{}", self.generation);
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let framework = PROFILE
            .lines()
            .find_map(|line| line.strip_prefix("--framework-assets "))
            .ok_or(io::ErrorKind::InvalidData)?;
        let mut command = Command::new(&self.program);
        for (key, value) in &self.env {
            if let Some(value) = value {
                command.env(key, value);
            } else {
                command.env_remove(key);
            }
        }
        command
            .current_dir(root)
            .args(["__hosted", "linux-launch", "artd", "--no-trace"]);
        process::inherit_adapter_endpoint(&mut command, endpoint);
        command
            .arg(root.join("target/store/sha256"))
            .arg(root.join(framework))
            .env_remove("AETHER_VERIFIED_FRAMEWORK_CACHE")
            .env_remove("AETHER_TEST_ARTD_VERIFY")
            .env("AETHER_TEST_SESSION_PROPERTIES", self.logs.join("session"))
            .env("AETHER_TEST_ARTD_DATA", self.store.join("data"))
            .env("AETHER_TEST_TETHERING_APEX", "1")
            .env("AETHER_TEST_ROLE_APEX", self.logs.join("role-apex.tsv"))
            .stdin(Stdio::piped())
            .stdout(log(&self.logs, &format!("{name}.stdout"))?)
            .stderr(log(&self.logs, &format!("{name}.stderr"))?);
        self.binding.checked(&self.store)?;
        let mut child = Running(command.spawn()?);
        drop(command);
        self.event(&mut child, "started")?;
        let exited =
            process::watch_child(queue, &mut child.0, Instant::now(), Duration::from_secs(1))?
                .is_some();
        self.current = Some(child);
        if exited {
            self.retire()?;
        }
        Ok(())
    }

    fn retire(&mut self) -> io::Result<()> {
        let Some(mut child) = self.current.take() else {
            return Ok(());
        };
        self.event(&mut child, "before_cleanup")?;
        let outcome = if child.0.try_wait()?.is_none() {
            child.0.kill()?;
            process::wait_for_exit(&mut child.0, Duration::from_secs(3), [], |_, _| {})?
                .ok_or(io::ErrorKind::TimedOut)?;
            "kill_requested.reaped"
        } else {
            "already_exited.reaped"
        };
        self.event(&mut child, outcome)
    }

    fn event(&self, child: &mut Running, phase: &str) -> io::Result<()> {
        if !self.trace {
            return Ok(());
        }
        child_sample::record(
            &self.logs,
            child,
            &format!("worker.artd-{}.{phase}", self.generation),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn busy_generation_refuses_duplicate_and_reaps_on_disconnect() -> io::Result<()> {
        let (control, mut peer) = UnixStream::pair()?;
        peer.set_read_timeout(Some(Duration::from_secs(3)))?;
        let mut supervisor = Supervisor::new(
            &Command::new("unused"),
            control,
            Path::new("."),
            Path::new("."),
            Default::default(),
        );
        let mut child = Running(Command::new("/bin/sleep").arg("30").spawn()?);
        assert!(process::child_usage(&mut child.0)?.timebase[1] > 0);
        supervisor.current = Some(child);
        let worker = std::thread::spawn(move || supervisor.serve());
        let (client, _server) = UnixStream::pair()?;
        unix_rights::send_marked_file(peer.as_fd(), &File::from(OwnedFd::from(client)))?;
        let mut reply = [0];
        peer.read_exact(&mut reply)?;
        assert_eq!(reply, [2]);
        drop(peer);
        worker.join().unwrap()
    }

    #[test]
    fn rejects_files_and_stops_on_withdrawal() -> io::Result<()> {
        for bad in [true, false] {
            let (control, peer) = UnixStream::pair()?;
            let supervisor = Supervisor::new(
                &Command::new("unused"),
                control,
                Path::new("."),
                Path::new("."),
                Default::default(),
            );
            if bad {
                unix_rights::send_marked_file(peer.as_fd(), &File::open("/dev/null")?)?;
            } else {
                drop(peer);
            }
            assert_eq!(supervisor.serve().is_err(), bad);
        }
        Ok(())
    }
}
