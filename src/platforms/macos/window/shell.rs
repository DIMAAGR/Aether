//! The process of the window. AppKit and the readers only post events to the
//! main queue, and one place there takes them in order. No callback of AppKit
//! finds the state in use, even when a call of ours led to it.
//!
//! It draws the images that come in memory (AET-211, F3). One in GPU memory, a
//! dialog or a popup ends the session, and the reason is written.
use super::{
    actions::{Dock, dock},
    geometry::{self, Size, desktop_rect, parse_desktop},
    packet::{self, Packet},
    state::{Action, Event, Now, State},
};
use crate::platforms::macos::{
    metal::{Gpu, Load, Rect, Source, Texture},
    process, unix_rights, user_display,
};
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::{
    MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained,
    runtime::ProtocolObject, sel,
};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
    NSApplicationTerminateReply, NSBackingStoreType, NSWindow, NSWindowCollectionBehavior,
    NSWindowDelegate, NSWindowOcclusionState, NSWindowStyleMask,
};
use objc2_foundation::{
    NSNotification, NSObject, NSObjectProtocol, NSPoint, NSProcessInfo, NSRect, NSRunLoop,
    NSRunLoopCommonModes, NSSize, NSString,
};
use objc2_quartz_core::{
    CADisplayLink, CAMetalLayer, CATransaction, kCAGravityResizeAspect, kCAGravityTopLeft,
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, VecDeque},
    ffi::OsString,
    fs::File,
    io::{self, Read, Write},
    os::{
        fd::{AsFd, FromRawFd},
        unix::net::UnixStream,
    },
    process::ExitCode,
    time::Duration,
};

/// What the images may take: four of the largest size.
const MEMORY: u64 = 4 * 4096 * 4096 * 4;

/// What the Core wrote in the arguments and the environment.
#[derive(Debug, PartialEq)]
struct Orders {
    frames: i32,
    producer: u32,
    title: String,
    /// The largest content in pixels of the app, and those of each point.
    desktop: Option<([i64; 2], i64)>,
    /// The first size of the content, in points.
    opens: [i64; 2],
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
            Some(value) => Some(parse_desktop(&value.ok()?)?),
        };
        let opens = match text("AETHER_WINDOW_OPENS") {
            None => [300, 667],
            Some(value) => geometry::parse_opening(&value.ok()?)?,
        };
        Some(Self {
            frames: frames.parse().ok().filter(|fd| *fd > 2)?,
            producer: producer.parse().ok().filter(|pid| *pid > 0)?,
            title,
            desktop,
            opens,
            name: text("AETHER_PRESENTER_NAME").transpose().ok()?,
            dock: variable("AETHER_PRESENTER_DOCK").is_some_and(|value| value == "1"),
        })
    }
}

struct Shell {
    state: State,
    /// The writing end. Its reader has another.
    frames: UnixStream,
    window: Retained<NSWindow>,
    /// AppKit keeps it weakly.
    delegate: Retained<Delegate>,
    desktop: Option<([i64; 2], i64)>,
    gpu: Gpu,
    layer: Retained<CAMetalLayer>,
    /// The images that came, by their numbers.
    images: BTreeMap<i64, Texture>,
    /// The one on the screen.
    shown: Option<Texture>,
    /// Runs while the state wants the refreshes.
    link: Option<Retained<CADisplayLink>>,
    /// The time of the only tick that still counts.
    tick: Option<f64>,
}

thread_local! {
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
}

/// A test may leave the keyboard with the person who works on this Mac. The
/// product never does.
fn aside() -> bool {
    cfg!(feature = "counter-audit")
        && std::env::var_os("AETHER_SCRIPT_ASIDE").is_some_and(|value| value == "1")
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
    with(|shell| shell.turn(event));
}

fn with(work: impl FnOnce(&mut Shell)) {
    SHELL.with_borrow_mut(|shell| shell.as_mut().map(work));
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

    /// An action may lead to another event at once, which goes before those
    /// that wait in the queue.
    fn turn(&mut self, event: Event) {
        // Keep the FIFO head inline. Most actions return no event, or just
        // one Drawn, so only simultaneous pending events need storage.
        let mut pending = Some(event);
        let mut events = VecDeque::new();
        while let Some(event) = pending {
            pending = events.pop_front();
            let now = self.now();
            for action in self.state.step(event, now) {
                let Some(next) = self.act(action) else {
                    continue;
                };
                if pending.is_none() {
                    pending = Some(next);
                } else {
                    events.push_back(next);
                }
            }
        }
        let next = self.state.deadline();
        if let Some(next) = next.filter(|_| next != self.tick) {
            self.wake_at(next, uptime());
        }
        self.tick = next;
        self.follow(self.state.refreshes());
    }

    /// Hears of the refreshes of the display, or not.
    fn follow(&mut self, wanted: bool) {
        if wanted == self.link.is_some() {
            return;
        }
        if let Some(link) = self.link.take() {
            link.invalidate();
            return;
        }
        let Some(view) = self.window.contentView() else {
            self.end(false);
        };
        // SAFETY: the delegate has this method, with the link as its argument,
        // and the link is added on the main thread.
        self.link = Some(unsafe {
            let link = view.displayLinkWithTarget_selector(&self.delegate, sel!(refresh:));
            link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
            link
        });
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

    fn act(&mut self, action: Action) -> Option<Event> {
        match action {
            Action::Open => self.open(),
            Action::Size(size) => self.place(size),
            Action::Draw(number) => return self.draw(number),
            Action::DrawAgain => return self.draw_again(),
            // Nothing is pressed yet.
            Action::StopInput => {}
            Action::Send(message) => {
                if (&self.frames).write_all(&message.to_le_bytes()).is_err() {
                    return Some(Event::Broken);
                }
            }
            Action::Shown { number, at } => {
                let after = self.images.split_off(&(number + 1));
                let shown = std::mem::replace(&mut self.images, after).pop_last();
                self.shown = shown.map(|(_, image)| image).or(self.shown.take());
                println!("presented={number} time={at}");
            }
            Action::End { well } => self.end(well),
        }
        None
    }

    fn draw(&mut self, number: i64) -> Option<Event> {
        let image = self.images.get(&number)?.clone();
        let done = self.present(
            &image,
            move |success| post(Event::Gpu { number, success }),
            move |at| post(Event::Display { number, at }),
        );
        Some(match done {
            Ok(done) => Event::Drawn { number, done },
            Err(_) => Event::Broken,
        })
    }

    fn draw_again(&mut self) -> Option<Event> {
        let image = self.shown.clone()?;
        match self.present(&image, |_| {}, |at| post(Event::Again { at })) {
            Ok(true) => None,
            Ok(false) => Some(Event::Again { at: 0.0 }),
            Err(_) => Some(Event::Broken),
        }
    }

    /// Whether the image went to the GPU.
    fn present(
        &mut self,
        image: &Texture,
        ended: impl Fn(bool) + Send + 'static,
        shown: impl Fn(f64) + Send + 'static,
    ) -> io::Result<bool> {
        let [width, height] = image.size().map(|side| side as f32);
        let whole = [0.0, 0.0, width, height];
        let rect = Rect {
            frame: whole,
            clip: whole,
            alpha: 1.0,
            source: Source::Texture {
                texture: image,
                crop: whole,
                opaque: true,
            },
        };
        self.gpu.collect();
        let gone = (self.gpu).present(&self.layer, Load::Discard, &[rect], ended, shown);
        match gone {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(false),
            Err(error) => {
                eprintln!("frame refused: {error}");
                Err(error)
            }
        }
    }

    /// Where the image goes in the window, from this size on.
    fn place(&self, [width, height]: [i32; 2]) {
        let pixels = NSSize::new(width.into(), height.into());
        self.layer.setDrawableSize(pixels);
        let Some(bounds) = self.window.contentView().map(|view| view.bounds()) else {
            return;
        };
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        if let Some((_, scale)) = self.desktop {
            let bounds = geometry::Rect {
                x: bounds.origin.x,
                y: bounds.origin.y,
                size: Size {
                    width: bounds.size.width,
                    height: bounds.size.height,
                },
            };
            let pixels = Size {
                width: width.into(),
                height: height.into(),
            };
            let place = desktop_rect(bounds, pixels, scale as f64);
            self.layer.setContentsScale(scale as f64);
            self.layer.setFrame(NSRect::new(
                NSPoint::new(place.x, place.y),
                NSSize::new(place.size.width, place.size.height),
            ));
        } else {
            self.layer.setFrame(bounds);
        }
        CATransaction::commit();
    }

    fn arrive(&mut self, number: i64, size: [i32; 2], image: &File) {
        let event = match self
            .gpu
            .view(image, size.map(|side| side.unsigned_abs() as usize))
        {
            Ok(texture) => {
                self.images.insert(number, texture);
                Event::Image {
                    number,
                    size,
                    shared: false,
                }
            }
            Err(error) => {
                eprintln!("image refused: {error}");
                Event::Broken
            }
        };
        self.turn(event);
    }

    fn open(&self) {
        if !aside() {
            self.window.makeKeyAndOrderFront(None);
        }
        self.window.orderFrontRegardless();
        if !aside() {
            NSApplication::sharedApplication(self.window.mtm()).activate();
        }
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

    impl Delegate {
        #[unsafe(method(refresh:))]
        fn refresh(&self, _: &CADisplayLink) {
            post(Event::Refresh);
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
    let end = loop {
        match packet::read(channel, producer) {
            Ok(Some(Packet::Frame {
                number,
                size,
                source: packet::Source::Memory(image),
            })) => DispatchQueue::main()
                .exec_async(move || with(|shell| shell.arrive(number.into(), size, &image))),
            // Both only say what the drawing should get ready.
            Ok(Some(Packet::Video(_) | Packet::Prepare)) => {}
            Ok(Some(Packet::Frame { .. } | Packet::Panel(_))) => {
                eprintln!("the Rust window does not draw this yet");
                break Event::Broken;
            }
            Ok(None) => break Event::Ended,
            Err(error) => {
                eprintln!("packet refused: {error}");
                break Event::Broken;
            }
        }
    };
    post(end);
}

fn read_dock(mut orders: impl Read) {
    let mut bytes = [0; 64];
    loop {
        match orders.read(&mut bytes) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Ok(size) if dock(&bytes[..size]) == Dock::Show => {
                DispatchQueue::main().exec_async(|| {
                    with(|shell| shell.restore());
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
    let place = NSRect::new(NSPoint::ZERO, {
        let [width, height] = orders.opens;
        NSSize::new(width as f64, height as f64)
    });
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
    if let Some(([width, height], _)) = orders.desktop {
        window.setContentMaxSize(NSSize::new(width as f64, height as f64));
    }
    window.setCollectionBehavior(
        window.collectionBehavior() | NSWindowCollectionBehavior::FullScreenPrimary,
    );
    window.setDelegate(Some(ProtocolObject::from_ref(delegate)));
    window.center();
    if aside()
        && let Some(screen) = window.screen()
    {
        window.setFrameOrigin(screen.visibleFrame().origin);
    }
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
    let gpu = match Gpu::open(MEMORY) {
        Ok(gpu) => gpu,
        Err(error) => {
            eprintln!("window: no graphics: {error}");
            return ExitCode::FAILURE;
        }
    };
    let window = window(&orders, &delegate, main);
    let layer = gpu.screen();
    // A window is composed whole, so its images need not wait for the display
    // as well (AET-152).
    layer.setDisplaySyncEnabled(false);
    // SAFETY: both are constants of QuartzCore.
    layer.setContentsGravity(unsafe {
        match orders.desktop {
            Some(_) => kCAGravityTopLeft,
            None => kCAGravityResizeAspect,
        }
    });
    let backing = window.contentView().and_then(|view| {
        view.setWantsLayer(true);
        view.layer()
    });
    let Some(backing) = backing else {
        return ExitCode::FAILURE;
    };
    backing.setMasksToBounds(true);
    backing.addSublayer(&layer);
    println!(
        "window backend=rust hidden_ms={}",
        (uptime() - started) * 1e3
    );
    let limit = orders
        .desktop
        .map(|(limit, _)| limit.map(|side| side as i32));
    SHELL.set(Some(Shell {
        state: State::new(limit, false, uptime()),
        frames,
        window,
        delegate,
        desktop: orders.desktop,
        gpu,
        layer,
        images: BTreeMap::new(),
        shown: None,
        link: None,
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
        assert_eq!(read.desktop, Some(([1512, 900], 2)));
        assert_eq!(orders(&good, &[]).unwrap().desktop, None);
        assert_eq!(orders(&good, &[]).unwrap().opens, [300, 667]);
        let opens = |value| orders(&good, &[("AETHER_WINDOW_OPENS", value)]).map(|read| read.opens);
        assert_eq!(opens("980x551"), Some([980, 551]));
        for bad in ["", "980", "980x239", "980x5000", "980x551x2", "ax551"] {
            assert_eq!(opens(bad), None, "{bad}");
        }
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
