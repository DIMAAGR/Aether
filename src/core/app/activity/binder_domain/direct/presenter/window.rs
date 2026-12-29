//! Observe the selected window process until the producer and its receipts settle.
use super::*;

pub(super) enum ViewProc {
    Std(Running),
    Posix(crate::platforms::iosurface_hub::SpawnedProc),
}

impl ViewProc {
    fn try_wait(&mut self) -> io::Result<Option<std::process::ExitStatus>> {
        match self {
            Self::Std(r) => r.0.try_wait(),
            Self::Posix(p) => p.try_wait(),
        }
    }
    fn wait_success(self, name: &str, timeout: Duration) -> io::Result<()> {
        match self {
            Self::Std(r) => r.wait_success(name, timeout),
            Self::Posix(p) => p.wait_success(name, timeout),
        }
    }
}

pub(super) fn observe(
    view: &mut ViewProc,
    mut events: UnixStream,
    pid: u32,
    mut worker: File,
    hold: u16,
    mut guest: diagnostics::GuestLog,
    orders: &mut Orders,
) -> io::Result<()> {
    const GUEST: usize = 7;
    // The window waits for the app to leave for at most 12 seconds.
    const CLOSING: Duration = Duration::from_secs(16);
    let queue = fd_events::ReadQueue::new()?;
    events.set_nonblocking(true)?;
    queue.change(events.as_fd(), Some(1))?;
    // A regular file is readable only while there is something after the
    // offset, so an idle worker never wakes this thread.
    queue.change(guest.file().as_fd(), Some(GUEST))?;
    orders.watch(&queue)?;
    let start = Instant::now();
    // A GLES app links dozens of programs before its first frame, once per
    // installation: 8 seconds, and over 20 on a busy Mac. The window gives up
    // first, at 60.
    let startup = Duration::from_secs(65);
    // Never arm a PID that was already collected. The last probe closes
    // the race with a window exiting while NOTE_EXIT was being registered.
    let exited = view.try_wait()?.is_some()
        || match view {
            ViewProc::Std(r) => process::watch_child(&queue, &mut r.0, start, startup)?,
            ViewProc::Posix(p) => process::watch_child(&queue, p, start, startup)?,
        }
        .is_some()
        || view.try_wait()?.is_some();
    if exited {
        return Err(io::Error::new(
            io::ErrorKind::NotConnected,
            "a janela encerrou antes de receber o app",
        ));
    }
    let mut deadline = Some(start + startup);
    let mut packet = [0; 13];
    let mut used = 0;
    let mut presented = false;
    loop {
        let timeout = deadline.map(|limit| limit.saturating_duration_since(Instant::now()));
        if timeout == Some(Duration::ZERO) {
            // Nothing is presented on a Mac that is locked or has its display
            // off. The window waits for the user too.
            if !presented && !orders.closing && crate::platforms::user_display::unseen() {
                deadline = Some(Instant::now() + startup);
                continue;
            }
            return Err(io::ErrorKind::TimedOut.into());
        }
        let ready = match queue.wait(5, timeout) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            other => other?,
        };
        if ready.is_empty() {
            continue;
        }
        for event in &ready {
            if matches!(event.token, Orders::SESSION | Orders::LAUNCHER)
                && orders.relay(&queue, event.token)?
            {
                orders.closing = true;
                let limit = Instant::now() + CLOSING;
                deadline = Some(deadline.map_or(limit, |deadline| deadline.min(limit)));
            }
        }
        let disconnected = ready.iter().any(|event| match event.token {
            Orders::SESSION | Orders::LAUNCHER => false,
            1 | GUEST => event.error || event.hangup,
            _ => true,
        });
        // The presenter can disconnect before the queue delivers the last
        // file notification. Consume already written bytes before reporting EOF.
        if (disconnected || ready.iter().any(|event| event.token == GUEST))
            && let Some(failure) = guest.read()?.map(str::to_owned)
        {
            // The trace is written line by line. Let it settle for the report.
            let limit = Instant::now() + Duration::from_secs(2);
            let mut size = 0;
            while Instant::now() < limit {
                let next = guest.file().metadata()?.len();
                if next == size {
                    break;
                }
                size = next;
                std::thread::sleep(Duration::from_millis(100));
            }
            return Err(io::Error::other(failure));
        }
        if disconnected {
            // Name what left first: the window, or the channel it writes to.
            let cause = match view.try_wait()? {
                Some(status) => format!("a janela encerrou com {status}"),
                None => "o canal da janela foi fechado".into(),
            };
            return Err(io::Error::new(io::ErrorKind::NotConnected, cause));
        }
        if !ready.iter().any(|event| event.token == 1) {
            continue;
        }
        match events.read(&mut packet[used..]) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(count) => used += count,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
                ) =>
            {
                continue;
            }
            Err(error) => return Err(error),
        }
        if used != packet.len() {
            continue;
        }
        match control(&packet, pid, presented)? {
            Control::Presented => {
                presented = true;
                orders.presented = true;
                if orders.announce {
                    // Presentation is already confirmed. The Dock hint is advisory.
                    let mut pipe = io::stdout().lock();
                    let _ = writeln!(pipe, "AETHER_FIRST_FRAME").and_then(|_| pipe.flush());
                }
                if orders.window.is_some() {
                    deadline = (hold != 0)
                        .then(|| Instant::now() + Duration::from_secs(u64::from(hold)) + startup);
                }
                // The first receipt necessarily follows the worker release byte.
                fd_events::set_nonblocking(worker.as_fd(), true)?;
            }
            Control::Resize => {}
            Control::Close => return Ok(()),
        }
        // One write smaller than PIPE_BUF. Never block presenter withdrawal.
        if worker.write(&packet)? != packet.len() {
            return Err(io::ErrorKind::WriteZero.into());
        }
        used = 0;
    }
}

impl WindowSide<'_> {
    /// Open the window and stay until it leaves.
    pub(super) fn present(
        self,
        pid: u32,
        mut finish: FinishRequest,
        worker: File,
        guest: diagnostics::GuestLog,
        orders: &mut Orders,
    ) -> io::Result<FinishRequest> {
        let chosen = self.keeps.then(|| chosen_size(self.logs)).transpose()?;
        // The window gets the first one under its own number.
        let read = chosen.as_ref().map(File::try_clone).transpose()?;
        let mut cmd = command(
            self.frames.as_fd(),
            self.actions.as_fd(),
            self.pages.as_ref().map(|pages| pages.as_fd()),
            pid,
            self.app,
            self.hold,
            self.desktop,
            (self.opens, chosen.as_ref().map(|file| file.as_fd())),
            #[cfg(feature = "counter-audit")]
            self.evidence,
        )?;
        let mut view = match self.ios_port {
            // Only posix_spawn carries the port of the shared pictures.
            Some(port) => {
                cmd.env("AETHER_IOSURFACE", "1");
                let output = log(self.logs, "preview.stdout")?;
                let errors = log(self.logs, "preview.stderr")?;
                let mut fds = vec![self.frames.as_raw_fd(), self.actions.as_raw_fd()];
                fds.extend(self.pages.as_ref().map(|pages| pages.as_raw_fd()));
                fds.extend(chosen.as_ref().map(|chosen| chosen.as_raw_fd()));
                ViewProc::Posix(crate::platforms::iosurface_hub::spawn_sealed_with_port(
                    &cmd,
                    [&self.orders, &output, &errors].map(|file| file.as_raw_fd()),
                    &fds,
                    port,
                )?)
            }
            None => {
                cmd.stdin(self.orders);
                process::inherit_private_fd(&mut cmd, self.frames.into());
                process::inherit_private_fd(&mut cmd, self.actions.into());
                if let Some(pages) = self.pages {
                    process::inherit_private_fd(&mut cmd, pages.into());
                }
                if let Some(chosen) = chosen {
                    process::inherit_private_fd(&mut cmd, chosen.into());
                }
                ViewProc::Std(app_worker::start_service(cmd, self.logs, "preview")?)
            }
        };
        let observed = observe(
            &mut view,
            self.events,
            pid,
            worker,
            self.hold.seconds(),
            guest,
            orders,
        );
        // The size is the choice of the user, however the session ends.
        if let Some(read) = &read
            && let Err(error) = keep_size(self.app, read)
        {
            eprintln!(
                "{} · tamanho da janela não guardado: {error}",
                self.app.package()
            );
        }
        observed.map_err(|error| match error.kind() {
            // The app was on screen and its channels closed.
            io::ErrorKind::NotConnected
            | io::ErrorKind::UnexpectedEof
            | io::ErrorKind::BrokenPipe
                if orders.presented =>
            {
                io::Error::new(io::ErrorKind::NotConnected, GONE)
            }
            _ => error,
        })?;
        if let Some(record) = self.hold.record() {
            record.idle();
        }
        finish.request(pid)?;
        view.wait_success("aether-window", self.timeout)?;
        // Keep the finish writer live until the activity loop has drained.
        Ok(finish)
    }
}
