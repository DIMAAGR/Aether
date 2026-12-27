//! The process of the window. AppKit and the readers only post events to the
//! main queue, and one place there takes them in order. No callback of AppKit
//! finds the state in use, even when a call of ours led to it.
//!
//! It draws nothing yet (AET-211, F2). An image is answered as one that found
//! no drawable, so no receipt ever leaves.
use super::{
    actions::{Dock, dock},
    packet::{self, Packet},
    state::{Action, Content, Event, Modal, Now, Panel, State},
};
use crate::platforms::macos::{process, unix_rights, user_display};
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::{
    MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained, runtime::ProtocolObject,
};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
    NSApplicationTerminateReply, NSBackingStoreType, NSWindow, NSWindowCollectionBehavior,
    NSWindowDelegate, NSWindowOcclusionState, NSWindowStyleMask,
};
use objc2_foundation::{
    NSNotification, NSObject, NSObjectProtocol, NSPoint, NSProcessInfo, NSRect, NSSize, NSString,
};
use std::{
    cell::RefCell,
    ffi::OsString,
    io::{self, Read, Write},
    os::{
        fd::{AsFd, FromRawFd},
        unix::net::UnixStream,
    },
    process::ExitCode,
    time::Duration,
};

/// What the Core wrote in the arguments and the environment.
#[derive(Debug, PartialEq)]
struct Orders {
    frames: i32,
    producer: u32,
    title: String,
    desktop: Option<[i32; 2]>,
    name: Option<String>,
    dock: bool,
}

impl Orders {
    fn read(
        arguments: impl IntoIterator<Item = OsString>,
        variable: impl Fn(&str) -> Option<OsString>,
    ) -> Option<Self> {
        let words: Option<Vec<_>> = (arguments.into_iter())
            .map(|word| word.into_string().ok())
            .collect();
        let [frames, producer, title, hold] = <[String; 4]>::try_from(words?).ok()?;
        hold.parse::<i64>().ok()?;
        let text = |name| variable(name).map(OsString::into_string);
        let desktop = match text("AETHER_DESKTOP_WINDOW") {
            None => None,
            Some(value) => Some(desktop(&value.ok()?)?),
        };
        Some(Self {
            frames: frames.parse().ok().filter(|fd| *fd > 2)?,
            producer: producer.parse().ok().filter(|pid| *pid > 0)?,
            title,
            desktop,
            name: text("AETHER_PRESENTER_NAME").transpose().ok()?,
            dock: variable("AETHER_PRESENTER_DOCK").is_some_and(|value| value == "1"),
        })
    }
}

/// The largest content, in pixels of the app, with its scale after it.
fn desktop(value: &str) -> Option<[i32; 2]> {
    let fields: Option<Vec<i32>> = value.split('x').map(|side| side.parse().ok()).collect();
    let [width, height, scale] = <[i32; 3]>::try_from(fields?).ok()?;
    let fits = |side: i32| (240..=4096).contains(&side) && side % scale == 0;
    ((1..=2).contains(&scale) && fits(width) && fits(height)).then_some([width, height])
}

struct Shell {
    state: State,
    /// The writing end. Its reader has another.
    frames: UnixStream,
    window: Retained<NSWindow>,
    /// AppKit keeps it weakly.
    _delegate: Retained<Delegate>,
    /// The time of the only tick that still counts.
    tick: Option<f64>,
}

thread_local! {
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
}

fn uptime() -> f64 {
    let (seconds, nanos) = process::clock_time(process::Clock::UptimeRaw).unwrap_or_default();
    seconds as f64 + nanos as f64 / 1e9
}

/// From any thread. The main queue keeps the order.
fn post(event: Event) {
    DispatchQueue::main().exec_async(move || turn(event));
}

fn turn(event: Event) {
    SHELL.with_borrow_mut(|shell| {
        if let Some(shell) = shell {
            shell.turn(event);
        }
    });
}

impl Shell {
    fn now(&self) -> Now {
        let window = &self.window;
        let unseen = user_display::unseen();
        let rate = window
            .screen()
            .map_or(60, |screen| screen.maximumFramesPerSecond());
        Now {
            at: uptime(),
            visible: window.isVisible()
                && (window.occlusionState()).contains(NSWindowOcclusionState::Visible),
            asleep: unseen,
            locked: unseen,
            key: window.isKeyWindow(),
            refresh: 1.0 / rate.max(1) as f64,
        }
    }

    fn turn(&mut self, event: Event) {
        let now = self.now();
        for action in self.state.step(event, now) {
            self.act(action);
        }
        let next = self.state.deadline();
        if next.is_some() && next != self.tick {
            self.wake_at(next.unwrap_or_default(), now.at);
        }
        self.tick = next;
        if self.state.refreshes() {
            // Until there is a display link, which comes with the drawing.
            self.wake(now.refresh, || post(Event::Refresh));
        }
    }

    fn wake_at(&self, at: f64, now: f64) {
        self.wake(at - now, move || {
            let current = SHELL
                .with_borrow(|shell| (shell.as_ref()).is_some_and(|shell| shell.tick == Some(at)));
            if current {
                turn(Event::Tick);
            }
        });
    }

    fn wake(&self, seconds: f64, work: impl FnOnce() + Send + 'static) {
        let wait = Duration::from_secs_f64(seconds.clamp(0.0, 3600.0));
        let when = DispatchTime::try_from(wait);
        if when.is_err() || when.is_ok_and(|when| DispatchQueue::main().after(when, work).is_err())
        {
            self.end(false);
        }
    }

    fn act(&self, action: Action) {
        match action {
            Action::Open => self.open(),
            Action::Size(_) | Action::DrawAgain | Action::StopInput => {}
            Action::Draw(number) => post(Event::Drawn {
                number,
                done: false,
            }),
            Action::Send(message) => {
                if (&self.frames).write_all(&message.to_le_bytes()).is_err() {
                    post(Event::Broken);
                }
            }
            Action::Shown { number, at } => println!("presented={number} time={at}"),
            Action::End { well } => self.end(well),
        }
    }

    fn open(&self) {
        self.window.makeKeyAndOrderFront(None);
        self.window.orderFrontRegardless();
        println!("window={}", self.window.windowNumber());
    }

    /// The supervisor reads the reason and then the end of the channel.
    fn end(&self, well: bool) -> ! {
        self.window.orderOut(None);
        if !well && user_display::unseen() {
            println!("screen_locked=1");
        }
        println!(
            "{}",
            if well {
                "revoked"
            } else {
                "presentation failed"
            }
        );
        let _ = io::stdout().flush();
        std::process::exit(i32::from(!well))
    }

    fn restore(&self) {
        let window = &self.window;
        if window.isMiniaturized() {
            window.deminiaturize(None);
        }
        if window.isVisible() {
            window.makeKeyAndOrderFront(None);
        }
    }
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements. Delegate has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    struct Delegate;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: every signature below matches its declaration in AppKit.
    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationShouldTerminate:))]
        fn should_terminate(&self, _: &NSApplication) -> NSApplicationTerminateReply {
            post(Event::Close);
            NSApplicationTerminateReply::TerminateCancel
        }
    }

    // SAFETY: every signature below matches its declaration in AppKit.
    unsafe impl NSWindowDelegate for Delegate {
        /// The Core closes it, after the app stopped.
        #[unsafe(method(windowShouldClose:))]
        fn should_close(&self, _: &NSWindow) -> bool {
            post(Event::Close);
            false
        }

        #[unsafe(method(windowDidChangeOcclusionState:))]
        fn changed_sight(&self, _: &NSNotification) {
            post(Event::Sight);
        }
    }
);

impl Delegate {
    fn new(main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(());
        // SAFETY: `init` of NSObject takes no argument and returns the object.
        unsafe { msg_send![super(this), init] }
    }
}

/// Reads the packets until the Core closes the channel or breaks a rule.
fn read_frames(channel: &UnixStream, producer: u32) {
    loop {
        let event = match packet::read(channel, producer) {
            Ok(Some(Packet::Frame {
                number,
                size,
                source,
            })) => Event::Image {
                number: number.into(),
                size,
                shared: !matches!(source, packet::Source::Memory(_)),
            },
            Ok(Some(Packet::Panel(panel))) => Event::Panel(Panel {
                number: panel.number,
                modal: panel.modal.as_ref().map(|modal| Modal {
                    base_frame: modal.base_frame.into(),
                    base: modal.base.is_some(),
                }),
                content: match (&panel.image, panel.size) {
                    (Some(_), _) => Content::Image,
                    (None, [0, 0]) => Content::Gone,
                    (None, _) => Content::Pose,
                },
            }),
            // Both only say what the drawing should get ready.
            Ok(Some(Packet::Video(_) | Packet::Prepare)) => continue,
            Ok(None) => return post(Event::Ended),
            Err(error) => {
                eprintln!("packet refused: {error}");
                return post(Event::Broken);
            }
        };
        post(event);
    }
}

fn read_dock(mut orders: impl Read) {
    let mut bytes = [0; 64];
    loop {
        match orders.read(&mut bytes) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Ok(size) if dock(&bytes[..size]) == Dock::Show => {
                DispatchQueue::main().exec_async(|| {
                    SHELL.with_borrow(|shell| shell.as_ref().map(Shell::restore));
                });
            }
            _ => return post(Event::Close),
        }
    }
}

fn window(orders: &Orders, delegate: &Delegate, main: MainThreadMarker) -> Retained<NSWindow> {
    let style = NSWindowStyleMask::Titled
        | NSWindowStyleMask::Closable
        | NSWindowStyleMask::Resizable
        | NSWindowStyleMask::Miniaturizable;
    let place = NSRect::new(NSPoint::ZERO, NSSize::new(300.0, 667.0));
    // SAFETY: the style and the backing are ones that AppKit defines.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(main),
            place,
            style,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    // SAFETY: the window is kept by `Shell`, and closing must not free it.
    unsafe { window.setReleasedWhenClosed(false) };
    let name = orders.name.as_ref().unwrap_or(&orders.title);
    window.setTitle(&NSString::from_str(&format!("Aether · {name} (APK)")));
    window.setContentMinSize(match orders.desktop {
        Some(_) => NSSize::new(240.0, 240.0),
        None => NSSize::new(220.0, 180.0),
    });
    if let Some([width, height]) = orders.desktop {
        window.setContentMaxSize(NSSize::new(width.into(), height.into()));
    }
    window.setCollectionBehavior(
        window.collectionBehavior() | NSWindowCollectionBehavior::FullScreenPrimary,
    );
    window.setDelegate(Some(ProtocolObject::from_ref(delegate)));
    window.center();
    window
}

/// The whole life of the process. The arguments are those of the Swift window.
pub(crate) fn run(arguments: impl IntoIterator<Item = OsString>) -> ExitCode {
    let started = uptime();
    let main = MainThreadMarker::new();
    let orders = Orders::read(arguments, |name| std::env::var_os(name));
    let (Some(main), Some(orders)) = (main, orders) else {
        eprintln!("window: refused arguments");
        return ExitCode::from(2);
    };
    // SAFETY: the Core hands this descriptor to this process alone, and
    // nothing here used it before.
    let frames = unsafe { UnixStream::from_raw_fd(orders.frames) };
    let ends = || {
        unix_rights::close_on_exec(frames.as_fd())?;
        frames.peer_addr()?;
        frames.try_clone()
    };
    let reader = match ends() {
        Ok(reader) => reader,
        Err(error) => {
            eprintln!("window: refused channel: {error}");
            return ExitCode::from(2);
        }
    };
    let app = NSApplication::sharedApplication(main);
    let delegate = Delegate::new(main);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    if orders.dock {
        let name = orders.name.as_ref().unwrap_or(&orders.title);
        NSProcessInfo::processInfo().setProcessName(&NSString::from_str(name));
    }
    app.setActivationPolicy(if orders.dock {
        NSApplicationActivationPolicy::Regular
    } else {
        NSApplicationActivationPolicy::Accessory
    });
    app.finishLaunching();
    let window = window(&orders, &delegate, main);
    println!(
        "window backend=rust hidden_ms={}",
        (uptime() - started) * 1e3
    );
    SHELL.set(Some(Shell {
        state: State::new(orders.desktop, false, uptime()),
        frames,
        window,
        _delegate: delegate,
        tick: None,
    }));
    // Arms the first deadline.
    turn(Event::Sight);
    let producer = orders.producer;
    std::thread::spawn(move || read_frames(&reader, producer));
    if std::env::var_os("AETHER_DOCK_CONTROL").is_some_and(|value| value == "1") {
        std::thread::spawn(|| read_dock(io::stdin()));
    }
    app.run();
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn orders(words: &[&str], variables: &[(&str, &str)]) -> Option<Orders> {
        Orders::read(words.iter().map(OsString::from), |name| {
            let found = variables.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| value.into())
        })
    }

    #[test]
    fn only_the_orders_of_the_core_open_a_window() {
        let good = ["5", "42", "App", "-1"];
        let read = orders(&good, &[("AETHER_DESKTOP_WINDOW", "1512x900x2")]).unwrap();
        assert_eq!((read.frames, read.producer), (5, 42));
        assert_eq!(read.desktop, Some([1512, 900]));
        assert_eq!(orders(&good, &[]).unwrap().desktop, None);
        for bad in [
            &["5", "42", "App"][..],
            &["5", "42", "App", "-1", "more"],
            &["2", "42", "App", "-1"],
            &["-5", "42", "App", "-1"],
            &["5", "0", "App", "-1"],
            &["5", "42", "App", "x"],
        ] {
            assert_eq!(orders(bad, &[]), None, "{bad:?}");
        }
        for bad in [
            "",
            "1512x900",
            "1512x900x0",
            "1512x900x3",
            "1513x900x2",
            "239x900x1",
            "1x2x1x1",
        ] {
            assert_eq!(
                orders(&good, &[("AETHER_DESKTOP_WINDOW", bad)]),
                None,
                "{bad}"
            );
        }
    }
}
