//! AppKit is the consumer of the frame grant. Lifecycle messages only
//! come from the compositor after it has verified the drawable receipt.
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

fn title(app: AdmittedApp) -> String {
    if let Some(fixture) = app.fixture() {
        let mut name = fixture.stem().to_owned();
        name[..1].make_ascii_uppercase();
        name
    } else {
        app.package().to_owned()
    }
}

/// The way to the web pages of an app, only when the device has a WebView.
fn pages(rust: bool) -> io::Result<Option<(crate::android::web::Pages, UnixStream)>> {
    // The window in Rust does not show them yet (AET-211).
    if rust || !super::visual::web_installed() {
        return Ok(None);
    }
    let (own, window) = UnixStream::pair()?;
    Ok(Some((crate::android::web::Pages::new(own), window)))
}

fn in_rust() -> io::Result<bool> {
    Ok(crate::core::app::graphics::presenter_backend()?
        == crate::core::contracts::graphics::PresenterBackend::RustAppKit)
}

/// The window process. The caller hands over the descriptors it names.
fn command(
    frames: BorrowedFd<'_>,
    actions: BorrowedFd<'_>,
    pages: Option<BorrowedFd<'_>>,
    pid: u32,
    app: AdmittedApp,
    hold: Window<'_>,
    desktop: Option<[u32; 3]>,
    (opens, chosen): (Option<[u32; 2]>, Option<BorrowedFd<'_>>),
    #[cfg(feature = "counter-audit")] evidence: Option<&Path>,
) -> io::Result<Command> {
    #[cfg(feature = "counter-audit")]
    let counter = evidence.filter(|logs| {
        logs.is_absolute()
            && counter_request(
                app,
                hold,
                true,
                std::env::var_os("AETHER_COUNTER_CLICKS").as_deref() == Some("1".as_ref()),
            )
    });
    #[cfg(feature = "counter-audit")]
    let script = evidence
        .filter(|_| counter.is_none() && hold.record().is_none())
        .and_then(|logs| std::env::var_os("AETHER_APP_SCRIPT").map(|path| (path, logs)))
        .filter(|(path, logs)| Path::new(path).is_absolute() && logs.is_absolute());
    let rust = in_rust()?;
    #[cfg(feature = "counter-audit")]
    if rust && (counter.is_some() || script.is_some()) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "a janela em Rust ainda não aceita roteiros",
        ));
    }
    #[cfg(feature = "counter-audit")]
    let (binary, expected) = if counter.is_some() {
        counter_asset()
    } else if script.is_some() {
        script_asset()
    } else {
        window_asset()
    };
    #[cfg(not(feature = "counter-audit"))]
    let (binary, expected) = window_asset();
    if !rust && fs::read(binary)? != expected {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut cmd = if rust {
        let mut cmd = crate::platforms::process::sealed(std::env::current_exe()?);
        cmd.arg("__window");
        cmd
    } else {
        crate::platforms::process::sealed(binary)
    };
    cmd.env_clear().env("AETHER_DOCK_CONTROL", "1");
    // A Finder launcher already owns the Dock entry. This hint carries
    // no authority and is never forwarded to the Android worker.
    let launcher = crate::core::app::activity::visual::launcher_name(app);
    if app.fixture().is_none()
        && let Some(name) = launcher.as_deref().and_then(|n| n.strip_suffix(".app"))
    {
        cmd.env("AETHER_PRESENTER_NAME", name);
    }
    if std::env::var("AETHER_LAUNCHER_PACKAGE").as_deref() != Ok(app.package()) {
        cmd.env("AETHER_PRESENTER_DOCK", "1");
        if let Some(icon) = crate::platforms::app_launcher::installed_icon(app.package(), launcher)
        {
            cmd.env("AETHER_PRESENTER_ICON", icon);
        }
    }
    cmd.env("AETHER_WINDOW_ACTIONS_FD", actions.as_raw_fd().to_string());
    if let Some(pages) = pages {
        let (library, expected) = web_asset();
        if fs::read(library)? != expected {
            return Err(io::ErrorKind::InvalidData.into());
        }
        cmd.env("AETHER_WINDOW_PAGES_FD", pages.as_raw_fd().to_string())
            .env("AETHER_WINDOW_PAGES_LIBRARY", library);
    }
    if let Some([width, height, scale]) = desktop {
        cmd.env("AETHER_DESKTOP_WINDOW", format!("{width}x{height}x{scale}"));
    }
    if let Some([width, height]) = opens {
        cmd.env("AETHER_WINDOW_OPENS", format!("{width}x{height}"));
    }
    if let Some(chosen) = chosen {
        cmd.env("AETHER_WINDOW_SIZE_FD", chosen.as_raw_fd().to_string());
    }
    #[cfg(feature = "counter-audit")]
    for name in [
        "AETHER_AUDIT_ACCOUNT",
        "AETHER_AUDIT_LANGUAGE",
        "AETHER_AUDIT_OPEN",
        "AETHER_AUDIT_SAVE",
        "AETHER_AUDIT_PERMISSION",
        "AETHER_AUDIT_SHARE",
        "AETHER_SCRIPT_ASIDE",
    ] {
        if let Some(value) = std::env::var_os(name) {
            cmd.env(name, value);
        }
    }
    cmd.arg(frames.as_raw_fd().to_string())
        .arg(pid.to_string())
        .arg(title(app))
        .arg(hold.argument());
    #[cfg(feature = "counter-audit")]
    if let Some(logs) = counter {
        counter_load(&mut cmd)?;
        let directory = logs.join("clicks");
        fs::DirBuilder::new().mode(0o700).create(&directory)?;
        cmd.arg(directory);
    }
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
        // The compositor also ends a window that nobody could see.
        9 if empty => Ok(Control::Close),
        _ => Err(io::ErrorKind::InvalidData.into()),
    }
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

impl Orders {
    const SESSION: usize = 8;
    const LAUNCHER: usize = 9;

    fn new(
        session: SessionControl,
        launcher: Option<File>,
        notices: Option<UnixDatagram>,
        announce: bool,
    ) -> io::Result<(Self, File)> {
        let [read, write] = fd_events::pipe(true).map_err(io::Error::from)?;
        fd_events::set_nonblocking(read.as_fd(), false)?;
        let orders = Self {
            session,
            launcher,
            partial: Vec::new(),
            notices,
            window: Some(write.into()),
            announce,
            presented: false,
            closing: false,
        };
        Ok((orders, read.into()))
    }

    fn watch(&self, queue: &fd_events::ReadQueue) -> io::Result<()> {
        queue.change(self.session.as_fd(), Some(Self::SESSION))?;
        match &self.launcher {
            Some(launcher) => queue.change(launcher.as_fd(), Some(Self::LAUNCHER)),
            None => Ok(()),
        }
    }

    /// Whether the window was asked to close.
    fn relay(&mut self, queue: &fd_events::ReadQueue, token: usize) -> io::Result<bool> {
        let request = if token == Self::SESSION {
            self.session.request()?
        } else if let Some(launcher) = &mut self.launcher {
            let mut bytes = [0; 64];
            let shows = match launcher.read(&mut bytes) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => return Ok(false),
                Ok(count) if count > 0 => {
                    self.partial.extend_from_slice(&bytes[..count]);
                    answers(&mut self.partial, self.notices.as_ref())
                }
                _ => None,
            };
            match shows {
                Some(show) => show.then_some(Request::Show),
                None => {
                    queue.forget(launcher.as_fd());
                    self.launcher = None;
                    Some(Request::Close)
                }
            }
        } else {
            None
        };
        match request {
            Some(Request::Close) => {
                self.window = None;
                return Ok(true);
            }
            Some(Request::Show) => {
                if let Some(window) = &mut self.window {
                    // A full pipe already holds this request, and a window
                    // that has left is reported by its own channel.
                    let _ = window.write(&[1]);
                }
            }
            None => (),
        }
        Ok(false)
    }
}

/// Take the whole requests of the launcher out of `bytes`: 1 asks for the
/// window, 2 comes before the answer to a notification. Tells whether the
/// window was asked for, or `None` for anything else.
fn answers(bytes: &mut Vec<u8>, notices: Option<&UnixDatagram>) -> Option<bool> {
    use crate::platforms::window_actions::Reply;
    let (mut show, mut at) = (false, 0);
    while let Some(kind) = bytes.get(at) {
        at += match kind {
            1 => {
                show = true;
                1
            }
            2 => {
                let Some(answer) = bytes.get(at + 1..at + 1 + Reply::SIZE) else {
                    break;
                };
                Reply::decode(answer)?;
                // The activity may be leaving. Nothing waits for this.
                if let Some(notices) = notices {
                    let _ = notices.send(answer);
                }
                1 + Reply::SIZE
            }
            _ => return None,
        };
    }
    bytes.drain(..at);
    Some(show)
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

enum ViewProc {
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

fn watch_view_pid(queue: &fd_events::ReadQueue, pid: u32) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    let change = libc::kevent {
        ident: pid as _,
        filter: libc::EVFILT_PROC,
        flags: libc::EV_ADD | libc::EV_ONESHOT,
        fflags: libc::NOTE_EXIT,
        data: 0,
        udata: std::ptr::null_mut(),
    };
    let rc = unsafe {
        libc::kevent(
            queue.as_fd().as_raw_fd(),
            &change,
            1,
            std::ptr::null_mut(),
            0,
            std::ptr::null(),
        )
    };
    if rc < 0 {
        let err = io::Error::last_os_error();
        if err.raw_os_error() != Some(libc::ESRCH) {
            return Err(err);
        }
    }
    Ok(())
}

fn observe(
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
    match view {
        ViewProc::Std(r) => {
            if process::watch_child(&queue, &mut r.0, start, startup)?.is_some() {
                return Err(io::Error::new(
                    io::ErrorKind::NotConnected,
                    "a janela encerrou antes de receber o app",
                ));
            }
        }
        ViewProc::Posix(p) => {
            if p.try_wait()?.is_some() {
                return Err(io::Error::new(
                    io::ErrorKind::NotConnected,
                    "a janela encerrou antes de receber o app",
                ));
            }
            watch_view_pid(&queue, p.id())?;
            if p.try_wait()?.is_some() {
                return Err(io::Error::new(
                    io::ErrorKind::NotConnected,
                    "a janela encerrou antes de receber o app",
                ));
            }
        }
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

impl WindowSide<'_> {
    /// Open the window and stay until it leaves.
    fn present(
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
                ViewProc::Posix(
                    crate::platforms::iosurface_hub::spawn_sealed_with_port(
                        &cmd,
                        [&self.orders, &output, &errors].map(|file| file.as_raw_fd()),
                        &fds,
                        port,
                    )?,
                )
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
            eprintln!("{} · tamanho da janela não guardado: {error}", self.app.package());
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

fn keep_size(app: AdmittedApp, chosen: &File) -> io::Result<()> {
    use std::os::unix::fs::FileExt;
    let mut bytes = [0; 8];
    match chosen.read_exact_at(&mut bytes, 0) {
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(()),
        Err(e) => Err(e),
        Ok(()) => super::visual::keep_window_size(app, bytes),
    }
}

/// The file has no name: only the window and this process hold it.
fn chosen_size(logs: &Path) -> io::Result<File> {
    let path = logs.join("window.size");
    let file = File::options()
        .create_new(true)
        .read(true)
        .write(true)
        .mode(0o600)
        .open(&path)?;
    fs::remove_file(path)?;
    Ok(file)
}

/// The channels of a session to its window, and the pictures they share.
type Preview = (UnixStream, Option<UnixStream>);
type Pictures = Option<std::sync::Arc<crate::platforms::iosurface_hub::IosurfaceHub>>;

fn pictures() -> io::Result<Pictures> {
    Ok((crate::core::app::graphics::configured_engine()
        == crate::core::contracts::graphics::GraphicsEngine::Zephyr)
        .then(crate::platforms::iosurface_hub::IosurfaceHub::new)
        .transpose()?
        .map(std::sync::Arc::new))
}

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
    let launcher = std::env::var("AETHER_LAUNCHER_PACKAGE").as_deref() == Ok(app.package());
    let notices = launcher.then(|| actions.launched()).transpose()?;
    launch.actions = Some(actions);
    let (pages, window_pages) = pages(in_rust()?)?.unzip();
    launch.pages = pages;
    // Only the launcher of this app hands over its private pipe.
    let pipe = (launcher && std::env::var("AETHER_LAUNCHER_CONTROL").as_deref() == Ok("1"))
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
                presenter =
                    Some(scope.spawn(move || side.present(pid, finish, worker, guest, orders)));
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
                watcher = Some(scope.spawn(move || {
                    let opens = watch(orders, &mut guest, pid, &mut finish, &side.frames, &stopped)?;
                    if opens {
                        // The authority may ask the window from here on.
                        opened.store(true, std::sync::atomic::Ordering::SeqCst);
                        *shown = true;
                        finish = side.present(pid, finish, worker, guest, orders)?;
                    }
                    // Whoever joins keeps the writer until the authority drains.
                    Ok(finish)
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
    // Android closes the window of a process that ends itself, without a
    // notice. An uncaught exception ends the process the same way, but the
    // window reports it, and `check_direct` still reads the logs. An app that
    // leaves before its first frame has not opened: that stays a failure.
    if let (Err(domain), Err(window)) = (&domain, &window)
        && domain.to_string() == app_worker::ENDED
        && window.to_string() == GONE
    {
        eprintln!("supervisor: {}", app_worker::ENDED);
        return Ok(diagnostics::End::Departed);
    }
    // Here the session itself ended the app, at any moment of the opening. The
    // window can only tell that its channels closed.
    if let Err(domain) = &domain
        && domain.to_string() == CHANGED
        && !(window.as_ref()).is_err_and(|e| {
            e.to_string().starts_with(diagnostics::GuestLog::UNCAUGHT)
        })
    {
        eprintln!("supervisor: {CHANGED}");
        return Ok(diagnostics::End::Changed);
    }
    // A crash of the app explains the closed channels. The log keeps both.
    let crash = window
        .as_ref()
        .err()
        .map(ToString::to_string)
        .filter(|text| text.starts_with(diagnostics::GuestLog::UNCAUGHT))
        .or_else(|| {
            let text = domain.as_ref().err()?.to_string();
            text.starts_with(app_worker::KILLED).then_some(text)
        });
    let failure = match (domain, window) {
        (Ok(()), Ok(())) => return Ok(diagnostics::End::Drained),
        (Err(error), Ok(())) => io::Error::new(error.kind(), format!("domínio: {error}")),
        (Ok(()), Err(error)) => io::Error::new(error.kind(), format!("apresentador: {error}")),
        (Err(domain), Err(window)) => io::Error::new(
            domain.kind(),
            format!("domínio: {domain}; apresentador: {window}"),
        ),
    };
    // The full session keeps this file. Compact/no-evidence launches
    // already own a private scratch directory and its retention policy.
    if let Err(error) =
        log(logs, "supervision.stderr").and_then(|mut file| writeln!(file, "{failure}"))
    {
        eprintln!("evidência da supervisão: {error}");
    }
    Err(crash.map_or(failure, |crash| {
        io::Error::other(format!("o app encerrou · {crash}"))
    }))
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
