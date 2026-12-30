//! AppKit is the consumer of the frame grant. Lifecycle messages only
//! come from the compositor after it has verified the drawable receipt.
use crate::core::constants::environment as env_keys;
mod command;
mod orders;
mod window;

use command::{chosen_size, command, in_rust, keep_size, pages, pictures};
#[cfg(test)]
use orders::answers;
use orders::control;
#[cfg(test)]
use window::{ViewProc, observe};

use super::*;
use crate::android::activity::authority::CHANGED;
use crate::platforms::session_control::{Request, SessionControl};
#[cfg(feature = "counter-audit")]
use std::os::unix::fs::DirBuilderExt;
use std::{
    os::{
        fd::{AsFd, AsRawFd, BorrowedFd},
        unix::net::UnixDatagram,
    },
    time::Instant,
};

#[derive(PartialEq, Debug)]
enum Control {
    Presented,
    Resize,
    Close,
}

/// What the window is asked to do, by the tools of this user, by a signal or
/// by the launcher that opened the session. The window reads one pipe: a byte
/// shows it and the end of the file closes it.
struct Orders {
    session: SessionControl,
    launcher: Option<File>,
    /// An answer to a notification that has not arrived whole.
    partial: Vec<u8>,
    notices: Option<UnixDatagram>,
    window: Option<File>,
    /// The launcher waits for the first frame to be told on standard output.
    announce: bool,
    presented: bool,
    /// The session was asked to end.
    closing: bool,
}

#[test]
fn launcher_requests_are_whole_and_known() -> io::Result<()> {
    let (window, activity) = UnixDatagram::pair()?;
    activity.set_nonblocking(true)?;
    let mut bytes = vec![1, 2, 0, 0, 0];
    assert_eq!(answers(&mut bytes, Some(&window)), Some(true));
    assert_eq!(bytes, [2, 0, 0, 0], "the rest is still to come");
    let mut answer = [0; 16];
    assert!(activity.recv(&mut answer).is_err());
    bytes.extend([0, 0, 0, 0, 7, 2]);
    assert_eq!(answers(&mut bytes, Some(&window)), Some(false));
    assert!(bytes.is_empty());
    assert_eq!(activity.recv(&mut answer)?, 9);
    assert_eq!(answer[..9], [0, 0, 0, 0, 0, 0, 0, 7, 2]);
    for wrong in [vec![3], vec![1, 0], vec![2, 0, 0, 0, 0, 0, 0, 0, 7, 9]] {
        assert_eq!(answers(&mut wrong.clone(), None), None, "{wrong:?}");
    }
    Ok(())
}

/// What the process of the window needs. A session for other apps may never
/// open it.
struct WindowSide<'a> {
    frames: UnixStream,
    events: UnixStream,
    actions: UnixDatagram,
    pages: Option<UnixStream>,
    /// The end that the window reads.
    orders: File,
    app: AdmittedApp,
    hold: Window<'a>,
    desktop: Option<[u32; 3]>,
    opens: Option<[u32; 2]>,
    /// Whether the size that the user chooses stays in the container.
    keeps: bool,
    ios_port: Option<u32>,
    logs: &'a Path,
    timeout: Duration,
    #[cfg(feature = "counter-audit")]
    evidence: Option<&'a Path>,
}

/// The channels of a session to its window, and the pictures they share.
type Preview = (UnixStream, Option<UnixStream>);
type Pictures = Option<std::sync::Arc<crate::platforms::iosurface_hub::IosurfaceHub>>;

pub(in super::super::super) fn show(
    mut launch: app_worker::DirectLaunch<'_>,
    session: Session<'_>,
    hold: Window<'_>,
    control: SessionControl,
) -> io::Result<()> {
    let app = launch.app();
    let desktop = launch.desktop_extent();
    let opens = launch.window_opening();
    let logs = session.logs;
    // Only an app in its container has shared storage.
    let keeps = opens.is_some() && launch.storage.is_some();
    let timeout = session.drain_timeout;
    #[cfg(feature = "counter-audit")]
    let evidence = session.trace.then_some(logs);
    let (mut actions, window_actions) = crate::platforms::window_actions::WindowActions::pair()?;
    let launcher = std::env::var(env_keys::LAUNCHER_PACKAGE).as_deref() == Ok(app.package());
    let notices = launcher.then(|| actions.launched()).transpose()?;
    launch.actions = Some(actions);
    let (pages, window_pages) = pages(in_rust()?)?.unzip();
    launch.pages = pages;
    // Only the launcher of this app hands over its private pipe.
    let pipe = (launcher && std::env::var(env_keys::LAUNCHER_CONTROL).as_deref() == Ok("1"))
        .then(|| io::stdin().as_fd().try_clone_to_owned().map(File::from))
        .transpose()?;
    let (mut orders, window_orders) = Orders::new(control, pipe, notices, launcher)?;
    let (frames, endpoint) = UnixStream::pair()?;
    let (events, control) = UnixStream::pair()?;
    let iosurface = pictures()?;
    let side = WindowSide {
        frames,
        events,
        actions: window_actions,
        pages: window_pages,
        orders: window_orders,
        app,
        hold,
        desktop,
        opens,
        keeps,
        ios_port: iosurface.as_ref().map(|hub| hub.send_port()),
        logs,
        timeout,
        #[cfg(feature = "counter-audit")]
        evidence,
    };
    let preview: Preview = (endpoint, Some(control));
    let result = std::thread::scope(|scope| {
        let mut presenter = None;
        let result = run(
            launch,
            session,
            Some(preview),
            iosurface.clone(),
            |pid, finish, worker| {
                let guest = diagnostics::GuestLog::open(logs)?;
                let orders = &mut orders;
                let link = stages::link();
                presenter = Some(scope.spawn(move || {
                    link.run(move || side.present(pid, finish, worker, guest, orders))
                }));
                Ok(())
            },
        );
        let presented = match presenter {
            Some(thread) => thread
                .join()
                .map_err(|_| io::Error::other("window supervisor"))
                .and_then(|result| result.map(drop)),
            None => Ok(()),
        };
        supervision_result(logs, result, presented)
    })
    .and_then(|end| diagnostics::check_direct(logs, end));
    if result.is_err() {
        // Advisory only. Never replace a supervision or ADR 084 failure.
        let _ = diagnostics::report_stack(logs, app.package());
        if hold.record().is_some() {
            return result.map_err(|error| diagnostics::benchmark_failure(logs, error));
        }
    }
    result
}

/// A session for other apps. It ends when the authority sees no more use for
/// it, or when the app is opened with a window. Its own window opens with the
/// first picture, when another app asks for a screen of this one.
pub(in super::super::super) fn attend(
    mut launch: app_worker::DirectLaunch<'_>,
    session: Session<'_>,
    control: SessionControl,
) -> io::Result<()> {
    let logs = session.logs;
    let (mut actions, window_actions) = crate::platforms::window_actions::WindowActions::pair()?;
    let (mut orders, window_orders) = Orders::new(control, None, None, false)?;
    let (frames, endpoint) = UnixStream::pair()?;
    let (events, control) = UnixStream::pair()?;
    let iosurface = pictures()?;
    let opened = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    actions.opens_later(crate::platforms::window_actions::Later {
        pictures: frames.try_clone()?,
        opened: opened.clone(),
    });
    launch.later_actions = Some(actions);
    let (pages, window_pages) = pages(in_rust()?)?.unzip();
    launch.pages = pages;
    let side = WindowSide {
        frames,
        events,
        actions: window_actions,
        pages: window_pages,
        orders: window_orders,
        app: launch.app(),
        // The user closes it. There is no time limit.
        hold: Window::Interactive(0),
        desktop: launch.desktop_extent(),
        opens: launch.window_opening(),
        keeps: false,
        ios_port: iosurface.as_ref().map(|hub| hub.send_port()),
        logs,
        timeout: session.drain_timeout,
        #[cfg(feature = "counter-audit")]
        evidence: session.trace.then_some(logs),
    };
    let preview: Preview = (endpoint, Some(control));
    let (stop, stopped) = UnixStream::pair()?;
    let mut shown = false;
    let result = std::thread::scope(|scope| {
        let mut watcher = None;
        let result = run(
            launch,
            session,
            Some(preview),
            iosurface.clone(),
            |pid, mut finish, worker| {
                let mut guest = diagnostics::GuestLog::open(logs)?;
                let (orders, shown) = (&mut orders, &mut shown);
                let link = stages::link();
                watcher = Some(scope.spawn(move || {
                    link.run(move || {
                        let opens =
                            watch(orders, &mut guest, pid, &mut finish, &side.frames, &stopped)?;
                        if opens {
                            // The authority may ask the window from here on.
                            opened.store(true, std::sync::atomic::Ordering::SeqCst);
                            *shown = true;
                            finish = side.present(pid, finish, worker, guest, orders)?;
                        }
                        // Whoever joins keeps the writer until the authority drains.
                        Ok(finish)
                    })
                }));
                Ok(())
            },
        );
        drop(stop);
        let watched = match watcher {
            Some(thread) => (thread.join())
                .map_err(|_| io::Error::other("session watcher"))?
                .map(drop),
            None => Ok(()),
        };
        Ok::<_, io::Error>((result, watched))
    });
    let result = result.and_then(|(result, watched)| {
        if shown {
            return supervision_result(logs, result, watched)
                .and_then(|end| diagnostics::check_direct(logs, end));
        }
        match result {
            // The app ended its own process, as a service may.
            Err(error) if error.to_string() == app_worker::ENDED && watched.is_ok() => {
                Ok(diagnostics::End::Departed)
            }
            Err(error) if error.to_string() == CHANGED => Ok(diagnostics::End::Changed),
            other => watched.and(other).map(|()| diagnostics::End::Drained),
        }
        .and_then(|end| diagnostics::check_background(logs, end))
    });
    if let Err(error) = &result {
        let _ = log(logs, "supervision.stderr").and_then(|mut file| writeln!(file, "{error}"));
    }
    result
}

/// Whether there is a picture to show. It returns without one when the
/// session is over.
fn watch(
    orders: &mut Orders,
    guest: &mut diagnostics::GuestLog,
    pid: u32,
    finish: &mut FinishRequest,
    frames: &UnixStream,
    stopped: &UnixStream,
) -> io::Result<bool> {
    const STOPPED: usize = 1;
    const GUEST: usize = 2;
    const FRAMES: usize = 3;
    let queue = fd_events::ReadQueue::new()?;
    queue.change(stopped.as_fd(), Some(STOPPED))?;
    queue.change(guest.file().as_fd(), Some(GUEST))?;
    queue.change(frames.as_fd(), Some(FRAMES))?;
    orders.watch(&queue)?;
    let mut asked = false;
    loop {
        let ready = match queue.wait(4, None) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            other => other?,
        };
        let has = |token| ready.iter().any(|event| event.token == token);
        // Dropping the request of a crashed app ends its session.
        if has(GUEST)
            && let Some(failure) = guest.read()?
        {
            return Err(io::Error::other(failure.to_owned()));
        }
        // The writer stays until the authority has drained.
        if has(STOPPED) {
            return Ok(false);
        }
        if has(Orders::SESSION) && orders.session.request()?.is_some() && !asked {
            asked = true;
            finish.request(pid)?;
        }
        if let Some(event) = ready.iter().find(|event| event.token == FRAMES) {
            if !event.hangup && !event.error && !asked {
                return Ok(true);
            }
            queue.forget(frames.as_fd());
        }
    }
}

/// The window lost an app that it had already shown.
const GONE: &str = "o app saiu com a janela aberta";

// Both supervisors have joined. Preserve both errors when withdrawal
// propagates across their channel; either one alone can hide its cause.
fn supervision_result(
    logs: &Path,
    domain: io::Result<()>,
    window: io::Result<()>,
) -> io::Result<diagnostics::End> {
    // show and a promoted attend use the same text to classify the exit,
    // record both causes and report one to the caller. Display may itself
    // format a nested cause, so render each supervisor's error only once.
    let describe = |error: io::Error| (error.kind(), error.to_string());
    let domain = domain.err().map(describe);
    let window = window.err().map(describe);
    let domain_text = domain.as_ref().map(|(_, text)| text.as_str());
    let window_text = window.as_ref().map(|(_, text)| text.as_str());
    // Android closes the window of a process that ends itself, without a
    // notice. An uncaught exception ends the process the same way, but the
    // window reports it, and `check_direct` still reads the logs. An app that
    // leaves before its first frame has not opened: that stays a failure.
    if domain_text == Some(app_worker::ENDED) && window_text == Some(GONE) {
        eprintln!("supervisor: {}", app_worker::ENDED);
        return Ok(diagnostics::End::Departed);
    }
    // Here the session itself ended the app, at any moment of the opening. The
    // window can only tell that its channels closed.
    let uncaught = window_text.filter(|text| text.starts_with(diagnostics::GuestLog::UNCAUGHT));
    if domain_text == Some(CHANGED) && uncaught.is_none() {
        eprintln!("supervisor: {CHANGED}");
        return Ok(diagnostics::End::Changed);
    }
    // A crash of the app explains the closed channels. The log keeps both.
    let crash =
        uncaught.or_else(|| domain_text.filter(|text| text.starts_with(app_worker::KILLED)));
    let (kind, failure) = match (&domain, &window) {
        (None, None) => return Ok(diagnostics::End::Drained),
        (Some((kind, error)), None) => (*kind, format!("domínio: {error}")),
        (None, Some((kind, error))) => (*kind, format!("apresentador: {error}")),
        (Some((kind, domain)), Some((_, window))) => {
            (*kind, format!("domínio: {domain}; apresentador: {window}"))
        }
    };
    // The full session keeps this file. Compact/no-evidence launches
    // already own a private scratch directory and its retention policy.
    if let Err(error) =
        log(logs, "supervision.stderr").and_then(|mut file| writeln!(file, "{failure}"))
    {
        eprintln!("evidência da supervisão: {error}");
    }
    Err(match crash {
        Some(crash) => io::Error::other(format!("o app encerrou · {crash}")),
        None => io::Error::new(kind, failure),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joined_supervisors_keep_each_failure() -> io::Result<()> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let dest = std::env::temp_dir().join(format!("logs-{:x}", u128::from_ne_bytes(id)));
        let (scratch, _host) = diagnostics::Scratch::new(&dest)?;
        let temp = &scratch.work;
        std::fs::create_dir(temp)?;
        assert!(supervision_result(temp, Ok(()), Ok(())).is_ok());
        let lost = |text: &str| Err(io::Error::new(io::ErrorKind::NotConnected, text));
        assert!(supervision_result(temp, lost(app_worker::ENDED), lost(GONE)).is_ok());
        // A change of its own components ends it before the first frame too.
        assert!(supervision_result(temp, lost(CHANGED), lost("canal fechado")).is_ok());
        assert!(!temp.join("supervision.stderr").exists());
        for (domain, window) in [
            (app_worker::ENDED, "antes do primeiro quadro"),
            ("canal fechado", GONE),
            (app_worker::KILLED, GONE),
        ] {
            assert!(supervision_result(temp, lost(domain), lost(window)).is_err());
        }
        let failed = Err(io::Error::other(diagnostics::GuestLog::UNCAUGHT));
        assert!(supervision_result(temp, lost(app_worker::ENDED), failed).is_err());
        let failed = Err(io::Error::other(diagnostics::GuestLog::UNCAUGHT));
        assert!(supervision_result(temp, lost(CHANGED), failed).is_err());
        std::fs::remove_file(temp.join("supervision.stderr"))?;
        let failure = supervision_result(
            temp,
            Err(io::Error::new(io::ErrorKind::ResourceBusy, "transfer")),
            Err(io::Error::new(io::ErrorKind::NotConnected, "retirada")),
        )
        .unwrap_err();
        assert_eq!(failure.kind(), io::ErrorKind::ResourceBusy);
        let evidence = std::fs::read_to_string(temp.join("supervision.stderr"))?;
        assert!(evidence.contains("domínio: transfer"));
        assert!(evidence.contains("apresentador: retirada"));
        let crash = format!(
            "{} · java.lang.Error em main",
            diagnostics::GuestLog::UNCAUGHT
        );
        let failure = supervision_result(
            temp,
            Err(io::ErrorKind::UnexpectedEof.into()),
            Err(io::Error::other(crash.clone())),
        )
        .unwrap_err();
        assert_eq!(failure.to_string(), format!("o app encerrou · {crash}"));
        // A failure to create a second log must not replace the underlying
        // operation's error or truncate the first record.
        let failure =
            supervision_result(temp, Ok(()), Err(io::ErrorKind::TimedOut.into())).unwrap_err();
        assert_eq!(failure.kind(), io::ErrorKind::TimedOut);
        assert_eq!(
            std::fs::read_to_string(temp.join("supervision.stderr"))?,
            evidence
        );
        Ok(())
    }

    fn packet(action: u8, pid: u32, w: u32, h: u32) -> [u8; 13] {
        let mut p = [0; 13];
        p[0] = action;
        p[1..5].copy_from_slice(&pid.to_be_bytes());
        p[5..9].copy_from_slice(&w.to_be_bytes());
        p[9..].copy_from_slice(&h.to_be_bytes());
        p
    }

    #[test]
    fn only_the_producer_can_resize_what_is_shown_or_close() {
        for (action, w, h) in [(7, 0, 0), (8, 560, 420), (9, 0, 0)] {
            let p = packet(action, 41, w, h);
            assert!(control(&p, 42, true).is_err());
            assert_eq!(control(&p, 41, false).is_ok(), action != 8);
            assert_eq!(control(&p, 41, true).is_ok(), action != 7);
        }
        for bad in [
            packet(0, 41, 1, 1),
            packet(8, 41, 0, 320),
            packet(9, 41, 1, 0),
            packet(9, 0, 0, 0),
        ] {
            assert!(control(&bad, 41, true).is_err() && control(&bad, 41, false).is_err());
        }
    }

    fn orders() -> io::Result<Orders> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let path = std::env::temp_dir().join(format!("orders-{:x}", u128::from_ne_bytes(id)));
        std::fs::create_dir(&path)?;
        let session = SessionControl::open(&File::open(&path)?)?;
        Ok(Orders::new(session, None, None, false)?.0)
    }

    fn guest_log() -> io::Result<(diagnostics::Scratch, File, File, diagnostics::GuestLog)> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let dest = std::env::temp_dir().join(format!("logs-{:x}", u128::from_ne_bytes(id)));
        let (scratch, host) = diagnostics::Scratch::new(&dest)?;
        std::fs::create_dir(&scratch.work)?;
        let output = File::create(scratch.work.join("activity-probe.stderr"))?;
        let guest = diagnostics::GuestLog::open(&scratch.work)?;
        Ok((scratch, host, output, guest))
    }

    #[test]
    fn disconnect_preserves_a_complete_guest_failure_only() -> io::Result<()> {
        for complete in [true, false] {
            let mut child = ViewProc::Std(Running(
                crate::platforms::process::sealed("/bin/sleep")
                    .arg("30")
                    .spawn()?,
            ));
            let (tx, rx) = UnixStream::pair()?;
            let [_read, write] = fd_events::pipe(false).map_err(io::Error::from)?;
            let (_scratch, _host, mut log, guest) = guest_log()?;
            log.write_all(b"Exception in thread \"main\" java.lang.Error")?;
            if complete {
                log.write_all(b"\n")?;
            }
            drop(tx);
            let error = observe(
                &mut child,
                rx,
                41,
                File::from(write),
                0,
                guest,
                &mut orders()?,
            )
            .unwrap_err();
            if complete {
                assert!(
                    error.to_string().ends_with("java.lang.Error em main"),
                    "{error}"
                );
            } else {
                assert_eq!(error.kind(), io::ErrorKind::NotConnected);
            }
        }
        Ok(())
    }

    #[test]
    fn an_uncaught_exception_ends_the_session_before_the_first_frame() -> io::Result<()> {
        let mut child = ViewProc::Std(Running(
            crate::platforms::process::sealed("/bin/sleep")
                .arg("30")
                .spawn()?,
        ));
        let (_tx, rx) = UnixStream::pair()?;
        let [_read, write] = fd_events::pipe(false).map_err(io::Error::from)?;
        let (_scratch, _host, mut log, guest) = guest_log()?;
        let start = Instant::now();
        let writer = std::thread::spawn(move || -> io::Result<()> {
            std::thread::sleep(Duration::from_millis(200));
            log.write_all(b"Exception in thread \"main\" java.lang.Error\n\tat a.B.c(B.java:1)\n")
        });
        let error = observe(
            &mut child,
            rx,
            41,
            File::from(write),
            0,
            guest,
            &mut orders()?,
        )
        .unwrap_err();
        writer.join().unwrap()?;
        assert!(error.to_string().ends_with("java.lang.Error em main"));
        assert!(start.elapsed() < Duration::from_secs(5));
        Ok(())
    }

    #[test]
    fn control_transfers_only_presentation_and_resize_to_stdin() -> io::Result<()> {
        let mut child = ViewProc::Std(Running(
            crate::platforms::process::sealed("/bin/sleep")
                .arg("30")
                .spawn()?,
        ));
        let (mut tx, rx) = UnixStream::pair()?;
        let [read, write] = fd_events::pipe(false).map_err(io::Error::from)?;
        let presented = packet(7, 41, 0, 0);
        let resize = packet(8, 41, 560, 420);
        tx.write_all(&presented)?;
        tx.write_all(&resize)?;
        tx.write_all(&packet(9, 41, 0, 0))?;
        let (_scratch, _host, mut log, guest) = guest_log()?;
        // Ordinary output is consumed without ending the session.
        log.write_all(b"I app: started\n")?;
        observe(
            &mut child,
            rx,
            41,
            File::from(write),
            0,
            guest,
            &mut orders()?,
        )?;
        let mut output = Vec::new();
        File::from(read).read_to_end(&mut output)?;
        assert_eq!(output, [presented, resize].concat());
        Ok(())
    }

    #[test]
    fn every_origin_shows_and_closes_the_window_the_same_way() -> io::Result<()> {
        for origin in [Orders::SESSION, Orders::LAUNCHER] {
            let mut id = [0; 16];
            process::entropy(&mut id)?;
            let path = std::env::temp_dir().join(format!("orders-{:x}", u128::from_ne_bytes(id)));
            std::fs::create_dir(&path)?;
            let directory = File::open(&path)?;
            let [read, write] = fd_events::pipe(false).map_err(io::Error::from)?;
            let mut launcher = Some(File::from(write));
            let (mut orders, window) = Orders::new(
                SessionControl::open(&directory)?,
                Some(File::from(read)),
                None,
                false,
            )?;
            let queue = fd_events::ReadQueue::new()?;
            orders.watch(&queue)?;
            let ask = |request| crate::platforms::session_control::ask(&directory, request);
            if origin == Orders::SESSION {
                assert!(ask(Request::Show)?);
            } else {
                launcher.as_mut().unwrap().write_all(&[1])?;
            }
            let wait = || queue.wait(5, Some(Duration::from_secs(5)));
            assert_eq!(wait()?[0].token, origin);
            assert!(!orders.relay(&queue, origin)?);
            if origin == Orders::SESSION {
                assert!(ask(Request::Close)?);
            } else {
                launcher = None;
            }
            assert_eq!(wait()?[0].token, origin);
            assert!(orders.relay(&queue, origin)?);
            let mut seen = Vec::new();
            (&window).read_to_end(&mut seen)?;
            assert_eq!(seen, [1]);
            drop((orders, launcher));
            std::fs::remove_dir(path)?;
        }
        Ok(())
    }
}
