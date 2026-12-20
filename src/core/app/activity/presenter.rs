//! AppKit is the consumer of the frame grant. Lifecycle messages only
//! come from the compositor after it has verified the drawable receipt.
use super::*;
use std::{os::fd::AsFd, time::Instant};

fn title(app: AdmittedApp) -> String {
    if let Some(fixture) = app.fixture() {
        let mut name = fixture.stem().to_owned();
        name[..1].make_ascii_uppercase();
        name
    } else {
        app.package().to_owned()
    }
}

fn command(
    frames: UnixStream,
    pid: u32,
    app: AdmittedApp,
    hold: Window<'_>,
    #[cfg(feature = "counter-audit")] evidence: Option<&Path>,
) -> io::Result<Command> {
    #[cfg(feature = "counter-audit")]
    let script = evidence
        .filter(|_| hold.record().is_none())
        .and_then(|logs| std::env::var_os("AETHER_APP_SCRIPT").map(|path| (path, logs)))
        .filter(|(path, logs)| Path::new(path).is_absolute() && logs.is_absolute());
    #[cfg(feature = "counter-audit")]
    let (binary, expected) = if script.is_some() {
        script_asset()
    } else {
        window_asset()
    };
    #[cfg(not(feature = "counter-audit"))]
    let (binary, expected) = window_asset();
    if fs::read(binary)? != expected {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut cmd = Command::new(binary);
    cmd.env_clear().stdin(Stdio::null());
    process::inherit_adapter_endpoint(&mut cmd, frames);
    cmd.arg(pid.to_string())
        .arg(title(app))
        .arg(hold.argument());
    #[cfg(feature = "counter-audit")]
    if let Some((path, logs)) = script {
        cmd.arg(path).arg(logs);
    }
    Ok(cmd)
}

#[derive(PartialEq, Debug)]
enum Control {
    Presented,
    Resize,
    Close,
}

fn control(packet: &[u8; 13], pid: u32, presented: bool) -> io::Result<Control> {
    if pid == 0 || packet[1..5] != pid.to_be_bytes() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let empty = packet[5..] == [0; 8];
    match packet[0] {
        7 if !presented && empty => Ok(Control::Presented),
        // The compositor already bounds both dimensions by this producer's
        // complete extent. No second display profile in the controller.
        8 if presented && packet[5..9] != [0; 4] && packet[9..] != [0; 4] => Ok(Control::Resize),
        9 if presented && empty => Ok(Control::Close),
        _ => Err(io::ErrorKind::InvalidData.into()),
    }
}

fn observe(
    view: &mut Running,
    mut events: UnixStream,
    pid: u32,
    mut worker: File,
    hold: u16,
) -> io::Result<()> {
    let queue = fd_events::ReadQueue::new()?;
    events.set_nonblocking(true)?;
    queue.change(events.as_fd(), Some(1))?;
    let start = Instant::now();
    let startup = Duration::from_secs(25);
    if process::watch_child(&queue, &mut view.0, start, startup)?.is_some() {
        return Err(io::ErrorKind::NotConnected.into());
    }
    let mut deadline = Some(start + startup);
    let mut packet = [0; 13];
    let mut used = 0;
    let mut presented = false;
    loop {
        let timeout = deadline.map(|limit| limit.saturating_duration_since(Instant::now()));
        if timeout == Some(Duration::ZERO) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let ready = match queue.wait(2, timeout) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            other => other?,
        };
        if ready.is_empty() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        if ready
            .iter()
            .any(|event| event.token != 1 || event.error || event.hangup)
        {
            return Err(io::ErrorKind::NotConnected.into());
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
                deadline = (hold != 0)
                    .then(|| Instant::now() + Duration::from_secs(u64::from(hold)) + startup);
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

pub(in super::super::super) fn show(
    launch: app_worker::DirectLaunch<'_>,
    session: Session<'_>,
    hold: Window<'_>,
) -> io::Result<()> {
    let app = launch.app();
    let logs = session.logs;
    let timeout = session.drain_timeout;
    #[cfg(feature = "counter-audit")]
    let evidence = session.trace.then_some(logs);
    let (frames, endpoint) = UnixStream::pair()?;
    let (events, control) = UnixStream::pair()?;
    std::thread::scope(|scope| {
        let mut presenter = None;
        let result = run(
            launch,
            session,
            Some((endpoint, Some(control))),
            |pid, mut finish, worker| {
                presenter = Some(scope.spawn(move || -> io::Result<FinishRequest> {
                    let mut view = app_worker::start_service(
                        command(
                            frames,
                            pid,
                            app,
                            hold,
                            #[cfg(feature = "counter-audit")]
                            evidence,
                        )?,
                        logs,
                        "preview",
                    )?;
                    observe(&mut view, events, pid, worker, hold.seconds())?;
                    if let Some(record) = hold.record() {
                        record.idle();
                    }
                    finish.request(pid)?;
                    view.wait_success("aether-window", timeout)?;
                    // Keep the finish writer live until the activity loop has drained.
                    Ok(finish)
                }));
                Ok(())
            },
        );
        if let Some(thread) = presenter {
            thread
                .join()
                .map_err(|_| io::Error::other("window supervisor"))??;
        }
        result
    })?;
    diagnostics::check_direct(logs)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn packet(action: u8, pid: u32, w: u32, h: u32) -> [u8; 13] {
        let mut p = [0; 13];
        p[0] = action;
        p[1..5].copy_from_slice(&pid.to_be_bytes());
        p[5..9].copy_from_slice(&w.to_be_bytes());
        p[9..].copy_from_slice(&h.to_be_bytes());
        p
    }

    #[test]
    fn only_the_presented_producer_can_request_close() {
        for (action, w, h) in [(7, 0, 0), (8, 560, 420), (9, 0, 0)] {
            let p = packet(action, 41, w, h);
            assert!(control(&p, 42, true).is_err());
            assert_eq!(control(&p, 41, false).is_ok(), action == 7);
            assert_eq!(control(&p, 41, true).is_ok(), action != 7);
        }
        for bad in [
            packet(0, 41, 1, 1),
            packet(8, 41, 0, 320),
            packet(9, 41, 1, 0),
            packet(9, 0, 0, 0),
        ] {
            assert!(control(&bad, 41, true).is_err());
        }
    }

    #[test]
    fn control_transfers_only_presentation_and_resize_to_stdin() -> io::Result<()> {
        let mut child = Running(Command::new("/bin/sleep").arg("30").spawn()?);
        let (mut tx, rx) = UnixStream::pair()?;
        let [read, write] = fd_events::pipe(false).map_err(io::Error::from)?;
        let presented = packet(7, 41, 0, 0);
        let resize = packet(8, 41, 560, 420);
        tx.write_all(&presented)?;
        tx.write_all(&resize)?;
        tx.write_all(&packet(9, 41, 0, 0))?;
        observe(&mut child, rx, 41, File::from(write), 0)?;
        let mut output = Vec::new();
        File::from(read).read_to_end(&mut output)?;
        assert_eq!(output, [presented, resize].concat());
        Ok(())
    }
}
