use super::*;
use crate::subsystems::android::activity::tests::{CAPTURES, field, hex};
use std::{cell::RefCell, os::unix::net::UnixStream};

const UID: u32 = 10009;
const PID: u32 = 4242;
const SESSION_NODE: u64 = 0x100;
/// The app's `IWindow`, as a handle of the host service.
const WINDOW: u32 = 9;
/// The activity token: a node of the activity authority.
const ACTIVITY_TOKEN: u64 = 4;
const TYPE_BINDER: u32 = 0x7362_2a85;
const TYPE_HANDLE: u32 = 0x7368_2a85;
/// The compositor's first free node in these tests.
const FIRST_NODE: u64 = 5;

#[derive(Default)]
struct Recorder {
    watched: RefCell<Vec<u32>>,
    forgotten: RefCell<Vec<(u32, bool)>>,
}

impl App for Recorder {
    fn watch(&self, handle: u32) -> io::Result<()> {
        self.watched.borrow_mut().push(handle);
        Ok(())
    }

    fn forget(&self, handle: u32, died: bool) -> io::Result<()> {
        self.forgotten.borrow_mut().push((handle, died));
        Ok(())
    }

    fn send(&self, _handle: u32, _code: u32, _parcel: Parcel) -> io::Result<()> {
        unreachable!("the window session sends nothing")
    }
}

pub(in crate::subsystems::android::display) fn display() -> DisplayConfiguration {
    DisplayConfiguration::new(1080, 2400, 420).unwrap()
}

fn line(id: &str, dir: &str) -> (Vec<u8>, Vec<u64>) {
    capture(CAPTURES, id, dir)
}

fn capture(log: &str, id: &str, dir: &str) -> (Vec<u8>, Vec<u64>) {
    let line = log
        .lines()
        .find(|l| field(l, "id") == Some(id) && field(l, "dir") == Some(dir))
        .unwrap();
    let objects = match field(line, "objects").unwrap() {
        "-" => Vec::new(),
        list => list.split(',').map(|o| o.parse().unwrap()).collect(),
    };
    (hex(field(line, "hex").unwrap()), objects)
}

/// The request as the broker hands it over: the app's binders become
/// handles, and its handle to the activity token becomes the node.
pub(in crate::subsystems::android::display) fn received(id: &str) -> (Vec<u8>, Vec<u64>) {
    translated(id, None)
}

pub(in crate::subsystems::android::display) fn translated(
    id: &str,
    remote: Option<u32>,
) -> (Vec<u8>, Vec<u64>) {
    translate(line(id, "request"), remote, |_| WINDOW)
}

fn translate(
    (mut bytes, objects): (Vec<u8>, Vec<u64>),
    remote: Option<u32>,
    client: impl Fn(&[u8]) -> u32,
) -> (Vec<u8>, Vec<u64>) {
    for &offset in &objects {
        let at = offset as usize;
        let kind = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let mut object = Writer::default();
        match kind {
            TYPE_BINDER => object
                .i32(TYPE_HANDLE as i32)
                .i32(0)
                .i32(client(&bytes[at..at + 24]) as i32)
                .i32(0)
                .i64(0),
            TYPE_HANDLE if remote.is_some() => object
                .i32(TYPE_HANDLE as i32)
                .i32(0)
                .i32(remote.unwrap() as i32)
                .i32(0)
                .i64(0),
            TYPE_HANDLE => object
                .i32(TYPE_BINDER as i32)
                .i32(0)
                .i64(ACTIVITY_TOKEN as i64)
                .i64(ACTIVITY_TOKEN as i64),
            other => panic!("object type {other:#x}"),
        };
        bytes[at..at + 24].copy_from_slice(&object.bytes);
    }
    (bytes, objects)
}

/// Counter's non-display inputs and sequences from the r1 session.
/// The expected relayout remains the unmodified reply to message 61.
pub(in crate::subsystems::android::display) fn counter() -> Process {
    use crate::android::activity::configuration::Configuration;
    let base = Configuration {
        font_scale: 1.0,
        locales: "en-US".into(),
        touchscreen: 1,
        keyboard: 1,
        keyboard_hidden: 2,
        hard_keyboard_hidden: 2,
        navigation: 1,
        navigation_hidden: 2,
        screen_layout: 0x40,
        color_mode: 5,
        ui_mode: 17,
        seq: 6,
        ..Default::default()
    };
    Process {
        uid: UID,
        pid: PID,
        activity_token: Binder::Local(ACTIVITY_TOKEN),
        factor: 0.9,
        layout: display().fullscreen(base, 2).unwrap(),
        told: None,
        opened: false,
        see_through: false,
    }
}

struct Bench<'r> {
    presented: bool,
    sessions: WindowSessions<'r, Recorder>,
    windows: WindowAuthority<'static>,
    next_node: u64,
}

impl<'r> Bench<'r> {
    fn new(app: &'r Recorder) -> Self {
        let mut sessions = WindowSessions::new(app);
        sessions.admit(counter()).unwrap();
        Self {
            presented: false,
            sessions,
            windows: WindowAuthority::default(),
            next_node: FIRST_NODE,
        }
    }

    fn call_as(
        &mut self,
        uid: u32,
        pid: u32,
        code: u32,
        (bytes, objects): &(Vec<u8>, Vec<u64>),
    ) -> Answer {
        let call = Call {
            node: SESSION_NODE,
            pid,
            security_context: b"",
            code,
            uid,
            parcel: bytes,
            objects,
        };
        let mut compositor = Compositor {
            presented_base: self
                .presented
                .then_some(self.windows.scene().latched)
                .flatten(),
            windows: &mut self.windows,
            display: display(),
            next_node: &mut self.next_node,
        };
        self.sessions.answer((UID, PID), &call, &mut compositor)
    }

    fn call(&mut self, code: u32, request: &(Vec<u8>, Vec<u64>)) -> Answer {
        let pid = match code {
            FINISH_DRAWING | SET_ON_BACK_INVOKED_CALLBACK_INFO | RELAYOUT_ASYNC => 0,
            _ => PID,
        };
        self.call_as(UID, pid, code, request)
    }
}

fn exception(answer: &Answer) -> i32 {
    i32::from_le_bytes(answer.parcel.bytes[..4].try_into().unwrap())
}

/// The bytes after the input channel, where the reply names no object.
fn after_channel(bytes: &[u8]) -> &[u8] {
    let size = i32::from_le_bytes(bytes[16..20].try_into().unwrap()) as usize;
    &bytes[16 + size..]
}

/// The bytes after the surface's layer id and name.
fn after_surface_name<'b>(bytes: &'b [u8], offsets: &[u64]) -> &'b [u8] {
    let at = offsets[1] as usize + 28;
    let mut reader = Reader::new(&bytes[at..]);
    reader.i32().unwrap();
    reader.string().unwrap();
    &bytes[bytes.len() - reader.remaining()..]
}

#[test]
fn the_counter_adds_lays_out_draws_and_removes_its_window() {
    let app = Recorder::default();
    let mut bench = Bench::new(&app);

    // addToDisplayAsUser: the window, its channel and the captured insets.
    let added = bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    assert_eq!(exception(&added), 0, "{:?}", added.parcel.bytes);
    let (expected, expected_objects) = line("54", "reply");
    assert_eq!(added.parcel.bytes[..16], expected[..16], "result 3");
    assert_eq!(
        after_channel(&added.parcel.bytes),
        after_channel(&expected),
        "insets, controls, attached frame and size compat scale"
    );
    assert_eq!(added.parcel.offsets.len(), expected_objects.len());
    assert!(added.parcel.input_channel && added.parcel.window_channel().unwrap());
    assert!(added.drawn.is_none());
    assert_eq!(*app.watched.borrow(), [WINDOW]);
    let window = &bench.sessions.windows[0];
    let (app_window, token, composer) = (window.app, window.token, window.composer);
    assert_eq!((token, composer), (FIRST_NODE, FIRST_NODE + 1));
    assert!(
        bench.windows.owns(composer, PID, UID),
        "the app's composer client"
    );
    assert!(
        bench.windows.scene().windows.is_empty(),
        "hidden until drawn"
    );

    // The channel's other end reaches the app.
    let socket = added.parcel.file.as_ref().unwrap().try_clone().unwrap();
    let client = PacketStream::new(UnixStream::from(std::os::fd::OwnedFd::from(socket))).unwrap();
    let mut buffer = [0; 64];
    assert_eq!(
        client.receive(&mut buffer, false).err().unwrap().kind(),
        io::ErrorKind::WouldBlock
    );

    // The back callback, then the first relayout, with a new surface.
    assert!(
        bench
            .call(SET_ON_BACK_INVOKED_CALLBACK_INFO, &received("59"))
            .parcel
            .bytes
            .is_empty()
    );
    assert_eq!(
        bench.sessions.windows[0].back.map(|back| back.callback),
        Some(Binder::Handle(WINDOW))
    );
    let first = bench.call(RELAYOUT, &received("61"));
    let mut reply = Reader::with_objects(&first.parcel.bytes, &first.parcel.offsets);
    let words: Vec<i32> = (0..7).map(|_| reply.i32().unwrap()).collect();
    assert_eq!(
        words,
        [0, 3, 1, 0, 0, 1200, 2667],
        "first time, new surface, the app's frame"
    );
    let (expected, expected_objects) = line("61", "reply");
    assert_eq!(first.parcel.offsets.len(), expected_objects.len());
    // The surface names the window's layer, created hidden for this app.
    let layer_at = first.parcel.offsets[1] as usize;
    let layer = u64::from_le_bytes(
        first.parcel.bytes[layer_at + 8..layer_at + 16]
            .try_into()
            .unwrap(),
    );
    assert_eq!(layer, app_window.surface.binder());
    let client_at = first.parcel.offsets[0] as usize;
    let client_node = u64::from_le_bytes(
        first.parcel.bytes[client_at + 8..client_at + 16]
            .try_into()
            .unwrap(),
    );
    assert_eq!(client_node, composer);
    // Past the layer's name, the reply is the capture's: transform hint,
    // size, format, insets, controls, sync and the activity window.
    assert_eq!(
        after_surface_name(&first.parcel.bytes, &first.parcel.offsets),
        after_surface_name(&expected, &expected_objects),
    );
    let second = bench.call(RELAYOUT, &received("70"));
    assert_eq!(second.parcel.bytes[4..8], 0i32.to_le_bytes(), "nothing new");

    // finishDrawing shows the window once and reports the first frame.
    let drawn = bench.call(FINISH_DRAWING, &received("64"));
    assert_eq!(drawn.drawn, Some(PID));
    let scene = bench.windows.scene();
    assert_eq!(scene.windows.len(), 1);
    assert_eq!(scene.windows[0].layer, app_window.surface);
    assert_eq!(scene.windows[0].inverse_scale, 1. / 0.9);
    assert_eq!(scene.windows[0].sink.pid, PID);
    assert!(bench.windows.permits_input(&scene.windows[0]));
    let mut stale = scene.windows[0].clone();
    assert!(bench.sessions.target_connection(&stale).is_ok());
    stale.sink.pid += 1;
    assert!(bench.sessions.target_connection(&stale).is_err());
    stale.sink.pid = PID;
    stale.layer = app_window.container;
    assert!(bench.sessions.target_connection(&stale).is_err());
    let packet = client.receive(&mut buffer, false).unwrap().unwrap();
    assert_eq!(packet.count, 16);
    let event_id = i32::from_le_bytes(buffer[8..12].try_into().unwrap());
    assert_eq!(event_id >> 30, 1);
    let focus = crate::android::display::input_message::Outgoing::Focus {
        event_id,
        has_focus: true,
    };
    assert_eq!(&buffer[..16], focus.encode(1).unwrap());
    assert_eq!(bench.call(FINISH_DRAWING, &received("64")).drawn, None);

    assert_eq!(bench.sessions.windows[0].connection.waiting(), 1);
    // The back callback is cleared, then the window removed.
    bench.call(SET_ON_BACK_INVOKED_CALLBACK_INFO, &received("79"));
    assert_eq!(bench.sessions.windows[0].back, None);
    let removed = bench.call(REMOVE, &received("80"));
    assert_eq!(*app.forgotten.borrow(), [(WINDOW, false)]);
    assert_eq!(removed.parcel.bytes, 0i32.to_le_bytes());
    assert!(bench.sessions.windows.is_empty());
    assert!(bench.windows.scene().windows.is_empty());
    assert!(!bench.windows.owns(composer, PID, UID));
    assert_eq!(bench.windows.scene().owner(app_window.surface), None);
    // The app sees its channel close.
    crate::shared::testing::eventually(|| match client.receive(&mut buffer, false) {
        Ok(None) => true,
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => false,
        other => panic!("{other:?}"),
    });
    // Removing an unknown window is not an error, as in r1.
    assert_eq!(
        bench.call(REMOVE, &received("80")).parcel.bytes,
        0i32.to_le_bytes()
    );
}

#[test]
fn only_the_activity_of_a_started_process_adds_one_window() {
    let app = Recorder::default();
    let mut bench = Bench::new(&app);
    // Another uid on the session.
    assert_eq!(
        exception(&bench.call_as(UID + 1, PID, ADD_TO_DISPLAY_AS_USER, &received("54"))),
        EX_SECURITY
    );
    // A token that is not the activity's.
    let mut process = counter();
    process.activity_token = Binder::Local(ACTIVITY_TOKEN + 1);
    bench.sessions.processes.clear();
    bench.sessions.admit(process).unwrap();
    assert_eq!(
        exception(&bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"))),
        EX_ILLEGAL_ARGUMENT
    );
    let mut stale = counter();
    stale.layout = DisplayConfiguration::new(800, 600, 240)
        .unwrap()
        .fullscreen(stale.layout.global, 3)
        .unwrap();
    bench.sessions.processes.clear();
    bench.sessions.admit(stale).unwrap();
    assert_eq!(
        exception(&bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"))),
        EX_ILLEGAL_STATE
    );
    // A process the composition did not start.
    bench.sessions.processes.clear();
    assert_eq!(
        exception(&bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"))),
        EX_ILLEGAL_STATE
    );
    assert!(bench.windows.scene().windows.is_empty());
    assert_eq!(bench.next_node, FIRST_NODE, "no node spent on a refusal");

    bench.sessions.admit(counter()).unwrap();
    assert_eq!(
        exception(&bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"))),
        0
    );
    assert_eq!(
        exception(&bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"))),
        EX_ILLEGAL_STATE,
        "duplicate"
    );
    assert_eq!(bench.sessions.windows.len(), 1);
}

#[test]
fn drawing_waits_for_the_surface_and_a_hidden_window_gets_none() {
    let app = Recorder::default();
    let mut bench = Bench::new(&app);
    assert_eq!(
        exception(&bench.call(RELAYOUT, &received("61"))),
        EX_ILLEGAL_ARGUMENT,
        "no window yet"
    );
    let _channel = bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    let drawn = bench.call(FINISH_DRAWING, &received("64"));
    assert_eq!((exception(&drawn), drawn.drawn), (EX_ILLEGAL_STATE, None));
    for missing in 1..=6 {
        let (mut bytes, objects) = received("61");
        bytes.truncate(bytes.len() - 4 * missing);
        assert_eq!(
            exception(&bench.call(RELAYOUT, &(bytes, objects))),
            EX_BAD_PARCELABLE
        );
        assert!(bench.sessions.windows[0].layout.is_none());
    }
    let hidden = |visibility: i32| {
        let (mut bytes, objects) = received("61");
        let at = bytes.len() - 4 * 4;
        bytes[at..at + 4].copy_from_slice(&visibility.to_le_bytes());
        (bytes, objects)
    };
    for visibility in [4, 8] {
        let answer = bench.call(RELAYOUT, &hidden(visibility));
        assert_eq!(exception(&answer), 0);
        assert!(answer.parcel.offsets.is_empty());
        assert!(bench.sessions.windows[0].layout.is_none());
    }
    assert_eq!(
        exception(&bench.call(RELAYOUT, &hidden(3))),
        EX_ILLEGAL_ARGUMENT
    );
    // It still opens as usual.
    let shown = bench.call(RELAYOUT, &received("61"));
    assert_eq!((exception(&shown), shown.parcel.offsets.len()), (0, 2));
    let drawn = bench.call(FINISH_DRAWING, &received("64"));
    assert_eq!(drawn.drawn, Some(PID));
    // The base on screen is what the host shows: not modelled yet.
    assert_eq!(
        exception(&bench.call(RELAYOUT, &hidden(8))),
        EX_UNSUPPORTED_OPERATION
    );
    assert!(bench.sessions.windows[0].shown);
}

/// `Dialog.hide()` and then `show()`.
#[test]
fn a_hidden_dialog_gives_the_focus_back_and_returns_with_another_surface() {
    let app = Recorder::default();
    let mut bench = Bench::new(&app);
    bench.sessions.processes[0].factor = 1.;
    let _base = bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    bench.call(RELAYOUT, &received("61"));
    bench.call(FINISH_DRAWING, &received("64"));
    let base = bench.sessions.windows[0].app.surface;
    bench.windows.latch(base, display()).unwrap();
    bench.presented = true;
    let _add = bench.call(ADD_TO_DISPLAY_AS_USER, &modal_request("54"));
    let focused = |bench: &Bench<'_>| -> Vec<_> {
        (bench.windows.scene().windows.iter())
            .filter(|w| bench.windows.permits_input(w))
            .map(|w| w.layer)
            .collect()
    };
    let (mut gone, objects) = modal_request("61");
    let at = gone.len() - 16;
    gone[at..at + 4].copy_from_slice(&8i32.to_le_bytes());
    let gone = (gone, objects);
    let mut last = base;
    for _ in 0..2 {
        let shown = bench.call(RELAYOUT, &modal_request("61"));
        assert_eq!((exception(&shown), shown.parcel.offsets.len()), (0, 2));
        bench.call(FINISH_DRAWING, &modal_request("64"));
        let dialog = bench.sessions.windows[1].app.surface;
        assert_ne!(dialog, last);
        assert_eq!(focused(&bench), [dialog]);
        last = dialog;
        // Asked twice, as r1 allows.
        for _ in 0..2 {
            let hidden = bench.call(RELAYOUT, &gone);
            assert_eq!(exception(&hidden), 0);
            assert!(hidden.parcel.offsets.is_empty());
            assert_eq!(focused(&bench), [base]);
        }
        let late = bench.call(FINISH_DRAWING, &modal_request("64"));
        // One-way in r1: no answer, and no refusal either.
        assert_eq!((late.parcel.bytes.len(), late.drawn), (0, None));
        assert_eq!(focused(&bench), [base]);
    }
    assert_eq!(bench.sessions.windows.len(), 2);
}

#[test]
fn the_window_goes_with_its_client_or_its_session() {
    let app = Recorder::default();
    let mut bench = Bench::new(&app);
    let _channel = bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    bench.call(RELAYOUT, &received("61"));
    bench.call(FINISH_DRAWING, &received("64"));
    assert_eq!(bench.windows.scene().windows.len(), 1);
    bench.sessions.died(u64::from(WINDOW), &mut bench.windows);
    assert!(bench.sessions.windows.is_empty());
    assert!(bench.windows.scene().windows.is_empty());

    let mut bench = Bench::new(&app);
    bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    bench
        .sessions
        .released(SESSION_NODE + 1, &mut bench.windows);
    assert_eq!(bench.sessions.windows.len(), 1, "another session");
    bench.sessions.released(SESSION_NODE, &mut bench.windows);
    bench.sessions.released(SESSION_NODE, &mut bench.windows);
    assert_eq!(*app.forgotten.borrow(), [(WINDOW, true), (WINDOW, false)]);
    assert!(bench.sessions.windows.is_empty());
}

#[test]
fn delivery_mode_and_session_owner_are_checked_before_mutation() {
    let app = Recorder::default();
    let mut bench = Bench::new(&app);
    for pid in [0, PID + 1] {
        assert_eq!(
            exception(&bench.call_as(UID, pid, ADD_TO_DISPLAY_AS_USER, &received("54"))),
            EX_SECURITY
        );
    }
    assert!(bench.sessions.windows.is_empty());
    assert_eq!(bench.next_node, FIRST_NODE);
    let _channel = bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    for (code, id, pid) in [
        (RELAYOUT, "61", PID + 1),
        (REMOVE, "80", PID + 1),
        (REMOVE, "80", 0),
        (FINISH_DRAWING, "64", PID),
        (SET_ON_BACK_INVOKED_CALLBACK_INFO, "59", PID),
    ] {
        assert_eq!(
            exception(&bench.call_as(UID, pid, code, &received(id))),
            EX_SECURITY
        );
    }
    assert_eq!(
        exception(&bench.call_as(UID + 1, 0, FINISH_DRAWING, &received("64"))),
        EX_SECURITY
    );
    assert_eq!(bench.sessions.windows.len(), 1);
    assert!(bench.sessions.windows[0].layout.is_none());
    bench.call(RELAYOUT, &received("61"));
    assert_eq!(bench.call(FINISH_DRAWING, &received("64")).drawn, Some(PID));
    bench.call(REMOVE, &received("80"));
    assert!(bench.sessions.windows.is_empty());
}

#[test]
fn a_remote_activity_token_is_not_the_same_numbered_local_node() {
    let app = Recorder::default();
    let mut bench = Bench::new(&app);
    bench.sessions.processes.clear();
    let handle = ACTIVITY_TOKEN as u32;
    for invalid in [Binder::Handle(0), Binder::Null, Binder::Local(0)] {
        let mut process = counter();
        process.activity_token = invalid;
        assert!(bench.sessions.admit(process).is_err());
    }
    let mut remote = counter();
    remote.activity_token = Binder::Handle(handle);
    bench.sessions.admit(remote).unwrap();
    assert!(bench.sessions.admit(counter()).is_err());
    assert_eq!(
        exception(&bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"))),
        EX_ILLEGAL_ARGUMENT
    );
    assert_eq!(
        exception(&bench.call(ADD_TO_DISPLAY_AS_USER, &translated("54", Some(handle)))),
        0
    );
    assert_eq!(
        exception(&bench.call(RELAYOUT, &received("61"))),
        EX_ILLEGAL_ARGUMENT
    );
    assert_eq!(
        exception(&bench.call(RELAYOUT, &translated("61", Some(handle)))),
        0
    );
    assert_eq!(*app.watched.borrow(), [handle, WINDOW]);
    bench.sessions.died(handle.into(), &mut bench.windows);
    assert!(bench.sessions.processes.is_empty() && bench.sessions.windows.is_empty());
    assert_eq!(*app.forgotten.borrow(), [(handle, true), (WINDOW, false)]);
}

#[test]
fn desktop_window_starts_inside_its_display_and_rejects_unrelated_bounds() {
    let mut start = crate::android::activity::authority::captured_start();
    let screen = DisplayConfiguration::desktop(Some([1470, 956]), 100, [300, 667]).unwrap();
    let layout = screen.initial_layout(start.bind.config.clone(), 1).unwrap();
    start.launch.window = layout.window_info();
    start.bind.config = layout.global.clone();
    start.launch.config = layout.global;
    start.launch.override_config = layout.activity;
    let process = Process::from_start(&start, screen).unwrap();
    assert_eq!(process.extent(screen), Some([600, 1334]));
    start.launch.window.task_bounds.right += 1;
    assert!(Process::from_start(&start, screen).is_err());
}

/// r1 `WindowConfiguration.diff(reported, false) == 0`, with which
/// `ViewRootImpl.relayoutWindow` computes the frame inside `own.bounds` and
/// only tells the result to the window manager.
fn lays_out_alone(
    own: &crate::android::activity::configuration::WindowConfiguration,
    reported: &crate::android::activity::configuration::WindowConfiguration,
) -> bool {
    let same = |own: i32, reported: i32, undefined: i32| reported == undefined || own == reported;
    own.bounds == reported.bounds
        && (reported.app_bounds.is_none() || own.app_bounds == reported.app_bounds)
        && own.max_bounds == reported.max_bounds
        && same(own.windowing_mode, reported.windowing_mode, 0)
        && same(own.activity_type, reported.activity_type, 0)
        && same(own.always_on_top, reported.always_on_top, 0)
        && same(own.rotation, reported.rotation, -1)
        && same(own.display_rotation, reported.display_rotation, -1)
}

/// AET-197: the size is asked of the window first, and the Activity has it in
/// its configuration only once it is on screen.
#[test]
fn a_shrunk_window_asks_again_before_it_grows() {
    use crate::android::activity::configuration::Configuration;
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes.clear();
    let mut process = counter();
    process.activity_token = Binder::Handle(17);
    process.factor = 1.;
    b.sessions.admit(process).unwrap();
    let main = |id| translated(id, Some(17));
    let sized = |height: i32| {
        let (mut bytes, objects) = main("61");
        let attrs = objects[0] as usize + 28 + 4;
        let requested = bytes.len() - 24;
        for (at, value) in [
            (attrs, 1080),
            (attrs + 4, height),
            (attrs + 36, 0x33),
            (requested, 1080),
            (requested + 4, height),
        ] {
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        (bytes, objects)
    };
    let reported = |answer: &Answer| {
        assert_eq!(exception(answer), 0);
        let mut r = Reader::new(&answer.parcel.bytes[12..]);
        let frame = Rect::read(&mut r).unwrap();
        for _ in 0..2 {
            Rect::read(&mut r).unwrap();
        }
        for _ in 0..3 {
            r.i32().unwrap(); // no attached frame, cutout, compat scale
        }
        let global = Configuration::read(&mut r).unwrap();
        (frame, global, Configuration::read(&mut r).unwrap())
    };
    let channel = b.call(ADD_TO_DISPLAY_AS_USER, &main("54"));
    assert_eq!(exception(&channel), 0);

    // One that fills its display cannot grow and keeps the original answer.
    let (frame, global, activity) = reported(&b.call(RELAYOUT, &main("61")));
    assert_eq!(frame, whole([1080, 2400]));
    assert_eq!(global, b.sessions.processes[0].layout.global);
    assert!(lays_out_alone(&activity.window, &global.window));
    assert_eq!(b.call(FINISH_DRAWING, &main("64")).drawn, Some(PID));

    let sequence = activity.seq + 1;
    b.sessions
        .change_size(17, [1080, 1640], sequence, false)
        .unwrap();
    let (frame, global, activity) = reported(&b.call(RELAYOUT, &sized(1640)));
    assert_eq!(frame, whole([1080, 1640]));
    assert_eq!(activity, b.sessions.processes[0].layout.activity);
    assert_eq!(activity.window.bounds, whole([1080, 1640]));
    // Alone, the client would clamp the next size to 1640.
    assert!(!lays_out_alone(&activity.window, &global.window));
    // 0.23.11+169: nor may it fill the display when the app gave its Activity
    // the configuration of the Application.
    let application = &b.sessions.processes[0].layout.global;
    assert!(!lays_out_alone(&application.window, &global.window));

    // The Activity still has 1640 when the window gets 2000.
    let (frame, _, activity) = reported(&b.call(RELAYOUT, &sized(2000)));
    assert_eq!(frame, whole([1080, 2000]));
    assert_eq!(activity.window.bounds, whole([1080, 1640]));
    let layout = b.sessions.windows[0].layout.unwrap();
    assert_eq!(layout.extent, [1080, 2000]);

    b.sessions
        .change_size(17, [1080, 2400], sequence + 1, false)
        .unwrap();
    let (frame, global, activity) = reported(&b.call(RELAYOUT, &sized(2400)));
    assert_eq!(frame, whole([1080, 2400]));
    assert!(lays_out_alone(&activity.window, &global.window));
    b.sessions.revoke_all(&mut b.windows);
}

#[test]
fn relayout_reports_task_bounds_as_merged_global_config() {
    let mut start = crate::android::activity::authority::captured_start();
    let screen = DisplayConfiguration::desktop(Some([1470, 956]), 100, [300, 667]).unwrap();
    let layout = screen.initial_layout(start.bind.config.clone(), 1).unwrap();
    start.launch.window = layout.window_info();
    start.bind.config = layout.global.clone();
    start.bind.compat.application_scale = 1.0;
    start.bind.compat.application_inverted_scale = 1.0;
    start.bind.compat.application_density_scale = 1.0;
    start.bind.compat.application_density_inverted_scale = 1.0;
    start.launch.config = layout.global.clone();
    start.launch.override_config = layout.activity.clone();
    let mut process = Process::from_start(&start, screen).unwrap();
    let (uid, pid) = (process.uid, process.pid);
    process.activity_token = Binder::Local(ACTIVITY_TOKEN);
    let app = Recorder::default();
    let mut sessions = WindowSessions::new(&app);
    sessions.admit(process).unwrap();
    let mut windows = WindowAuthority::default();
    let mut next_node = FIRST_NODE;
    for (code, (bytes, objects)) in [
        (ADD_TO_DISPLAY_AS_USER, received("54")),
        (RELAYOUT, received("61")),
    ] {
        let call = Call {
            node: SESSION_NODE,
            pid,
            security_context: b"",
            code,
            uid,
            parcel: &bytes,
            objects: &objects,
        };
        let mut compositor = Compositor {
            presented_base: None,
            windows: &mut windows,
            display: screen,
            next_node: &mut next_node,
        };
        let answer = sessions.answer((uid, pid), &call, &mut compositor);
        assert_eq!(exception(&answer), 0);
        if code == RELAYOUT {
            let mut r = Reader::new(&answer.parcel.bytes);
            assert_eq!((r.i32().unwrap(), r.i32().unwrap(), r.i32().unwrap()), (0, 3, 1));
            for _ in 0..3 {
                Rect::read(&mut r).unwrap();
            }
            assert_eq!(r.i32().unwrap(), 0); // no attached frame
            assert_eq!(r.i32().unwrap(), 0); // no display cutout / compat flags
            r.i32().unwrap(); // compat_scale
            let global_reply = crate::android::activity::configuration::Configuration::read(&mut r).unwrap();
            let override_reply = crate::android::activity::configuration::Configuration::read(&mut r).unwrap();
            assert_eq!(global_reply.window.bounds, layout.activity.window.bounds);
            assert_eq!(global_reply.window.max_bounds, layout.global.window.bounds);
            assert_eq!(global_reply.window.activity_type, layout.global.window.activity_type);
            assert_eq!(global_reply.seq, layout.global.seq);
            assert_eq!(override_reply, layout.activity);
            // Neither an Activity as it is nor one that copied the
            // configuration of its Application may lay out by itself.
            for own in [&layout.activity, &layout.global] {
                assert!(!lays_out_alone(&own.window, &global_reply.window));
            }
            assert_eq!(sessions.processes[0].layout.global.window.bounds, Rect { left: 0, top: 0, right: 4096, bottom: 4096 });
        }
    }
}

#[test]
fn remote_window_uses_the_same_target_geometry_and_scale_as_launch() {
    let mut start = crate::android::activity::authority::captured_start();
    let admit =
        |plan: &crate::android::activity::authority::Start| Process::from_start(plan, display());
    let process = admit(&start).unwrap();
    assert_eq!((process.uid, process.pid), (UID, PID));
    assert_eq!(process.activity_token, Binder::Null);
    assert_eq!(process.factor, counter().factor);
    assert_eq!(process.layout.global, start.bind.config);
    assert!(
        Process::from_start(&start, DisplayConfiguration::new(800, 600, 160).unwrap()).is_err()
    );
    start.uid += 1;
    assert!(admit(&start).is_err());
    start.uid -= 1;
    start.launch.window.embedded = true;
    assert!(admit(&start).is_err());
    start.launch.window.embedded = false;
    start.bind.compat.application_inverted_scale = 1.;
    assert!(admit(&start).is_err());
}

#[test]
fn a_dead_channel_cannot_grant_focus_or_report_first_draw() {
    let app = Recorder::default();
    let mut bench = Bench::new(&app);
    let added = bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    let socket = UnixStream::from(std::os::fd::OwnedFd::from(
        added.parcel.file.as_ref().unwrap().try_clone().unwrap(),
    ));
    socket.shutdown(std::net::Shutdown::Both).unwrap();
    bench.call(RELAYOUT, &received("61"));
    let drawn = bench.call(FINISH_DRAWING, &received("64"));
    assert_eq!(drawn.drawn, None);
    assert!(bench.sessions.windows.is_empty());
    assert!(bench.windows.scene().windows.is_empty());
    assert_eq!(*app.forgotten.borrow(), [(WINDOW, false)]);
}

#[test]
fn a_non_focusable_window_draws_without_input_authority() {
    let app = Recorder::default();
    let mut bench = Bench::new(&app);
    let _channel = bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    bench.call(RELAYOUT, &received("61"));
    bench.sessions.windows[0].flags |= 8;
    assert_eq!(bench.call(FINISH_DRAWING, &received("64")).drawn, Some(PID));
    assert!(
        !bench
            .windows
            .permits_input(&bench.windows.scene().windows[0])
    );
    assert_eq!(bench.sessions.windows[0].connection.waiting(), 0);
}

#[test]
fn only_focus_can_change_the_display_mode_and_the_next_add_inherits_it() {
    let app = Recorder::default();
    let mut bench = Bench::new(&app);
    let added = bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    let socket = added.parcel.file.as_ref().unwrap().try_clone().unwrap();
    let client = PacketStream::new(UnixStream::from(std::os::fd::OwnedFd::from(socket))).unwrap();
    let mut buffer = [0; 64];
    bench
        .sessions
        .set_touch_mode(&bench.windows, UID, PID, false)
        .unwrap();
    assert!(bench.sessions.in_touch_mode());
    bench.call(RELAYOUT, &received("61"));
    bench.call(FINISH_DRAWING, &received("64"));
    client.receive(&mut buffer, false).unwrap().unwrap();
    for (uid, pid) in [(UID + 1, PID), (UID, PID + 1)] {
        bench
            .sessions
            .set_touch_mode(&bench.windows, uid, pid, false)
            .unwrap();
        assert!(bench.sessions.in_touch_mode());
    }
    for _ in 0..2 {
        bench
            .sessions
            .set_touch_mode(&bench.windows, UID, PID, false)
            .unwrap();
        assert!(!bench.sessions.in_touch_mode());
    }
    let packet = client.receive(&mut buffer, false).unwrap().unwrap();
    let event_id = i32::from_le_bytes(buffer[8..12].try_into().unwrap());
    assert_eq!(event_id >> 30, 1);
    let mode = crate::android::display::input_message::Outgoing::TouchMode {
        event_id,
        in_touch_mode: false,
    };
    assert_eq!(&buffer[..packet.count], mode.encode(2).unwrap());
    assert_eq!(bench.sessions.windows[0].connection.waiting(), 2);
    drop(added);
    drop(client);
    let connection = &mut bench.sessions.windows[0].connection;
    crate::shared::testing::eventually(|| match connection.receive(std::time::Instant::now()) {
        Ok(None) => true,
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => false,
        other => panic!("{:?}", other.map(|_| ())),
    });
    assert!(
        bench
            .sessions
            .set_touch_mode(&bench.windows, UID, PID, true)
            .is_err()
    );
    assert!(!bench.sessions.in_touch_mode());
    bench.call(REMOVE, &received("80"));
    let added = bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    assert_eq!(exception(&added), 0);
    assert_eq!(added.parcel.bytes[4..8], ADD_FLAG_APP_VISIBLE.to_le_bytes());
}

#[test]
fn async_and_sync_layout_share_the_window_but_not_the_display_bounds() {
    // Derive synthetic resize requests from the captured base window. The
    // reference for the original layout and all its bytes remains unmodified.
    let resize = |width: i32, height: i32, seq: i32| {
        let (mut bytes, objects) = received("70");
        let attrs = objects[0] as usize + 28 + 4;
        let tail = bytes.len() - 24;
        for (at, value) in [
            (attrs, width),
            (attrs + 4, height),
            (attrs + 36, 0x33),
            (tail, width),
            (tail + 4, height),
            (tail + 16, seq),
        ] {
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        (bytes, objects)
    };
    let app = Recorder::default();
    let mut bench = Bench::new(&app);
    let _channel = bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    let square = resize(1200, 1200, 3);
    assert_eq!(
        exception(&bench.call(RELAYOUT_ASYNC, &square)),
        EX_ILLEGAL_STATE
    );
    let first = bench.call(RELAYOUT, &received("61"));
    assert_eq!(exception(&first), 0);
    assert_eq!(bench.call(FINISH_DRAWING, &received("64")).drawn, Some(PID));
    let surface = bench.sessions.windows[0].app.surface;
    bench.windows.latch(surface, display()).unwrap();
    let original = bench.windows.scene().windows[0].clone();
    assert_eq!(original.region, [0, 0, 1080, 2400]);
    for (uid, pid) in [(UID, PID), (UID + 1, 0)] {
        assert_eq!(
            exception(&bench.call_as(uid, pid, RELAYOUT_ASYNC, &square)),
            EX_SECURITY
        );
    }
    assert!(bench.call(RELAYOUT_ASYNC, &square).parcel.bytes.is_empty());
    for denied in [
        resize(0, 1200, 4),
        resize(1201, 1200, 4),
        resize(1200, 2668, 4),
    ] {
        assert_eq!(
            exception(&bench.call(RELAYOUT_ASYNC, &denied)),
            EX_UNSUPPORTED_OPERATION
        );
    }
    assert!(
        bench
            .call(RELAYOUT_ASYNC, &received("70"))
            .parcel
            .bytes
            .is_empty()
    );
    let current = &bench.windows.scene().windows[0];
    assert_eq!(current.region, [0, 0, 1080, 1080]);
    assert_eq!(current.layer, surface);
    assert!(bench.windows.permits_input(current));
    assert!(bench.sessions.target_connection(current).is_ok());
    assert!(bench.sessions.target_connection(&original).is_err());
    let landscape = bench.call(RELAYOUT, &resize(1200, 750, 4));
    let mut r = Reader::new(&landscape.parcel.bytes);
    let words: Vec<_> = (0..11).map(|_| r.i32().unwrap()).collect();
    assert_eq!(words, [0, 0, 1, 0, 0, 1200, 750, 0, 0, 1200, 2667]);
    assert_eq!(bench.windows.scene().windows[0].region, [0, 0, 1080, 675]);
    assert!(
        bench
            .call(RELAYOUT_ASYNC, &resize(1200, 2667, 5))
            .parcel
            .bytes
            .is_empty()
    );
    assert_eq!(bench.windows.scene().windows[0], original);
    assert_eq!(bench.sessions.windows[0].connection.waiting(), 1);
}

#[test]
fn secondary_window_policy_follows_token_validation_and_acquires_nothing() {
    let app = Recorder::default();
    let mut bench = Bench::new(&app);
    let mut add = received("54");
    let mut r = Reader::with_objects(&add.0, &add.1);
    r.interface(SESSION).unwrap();
    r.handle().unwrap();
    assert_eq!(r.i32().unwrap(), 1);
    // LayoutParams r1 starts with width, height, x, y and type.
    let at = r.position() as usize + 16;
    let params = LayoutParams::read(&mut r).unwrap();
    assert_eq!(params.kind, TYPE_BASE_APPLICATION);
    add.0[at..at + 4].copy_from_slice(&2i32.to_le_bytes());
    let result = bench.call(ADD_TO_DISPLAY_AS_USER, &add);
    let mut reply = Reader::new(&result.parcel.bytes);
    assert_eq!(reply.i32().unwrap(), EX_UNSUPPORTED_OPERATION);
    let reason = reply.string().unwrap();
    assert!(reason.starts_with("window type=2 size="));
    assert!(!reason.contains("Counter") && !reason.contains("dev.aether"));
    bench.sessions.processes[0].activity_token = Binder::Local(ACTIVITY_TOKEN + 1);
    assert_eq!(
        exception(&bench.call(ADD_TO_DISPLAY_AS_USER, &add)),
        EX_ILLEGAL_ARGUMENT
    );
    assert!(app.watched.borrow().is_empty());
    assert!(bench.sessions.windows.is_empty());
    assert_eq!(bench.next_node, FIRST_NODE);
}

fn centered_dialog() -> LayoutParams {
    let (data, objects) = received("54");
    let mut r = Reader::with_objects(&data, &objects);
    r.interface(SESSION).unwrap();
    r.handle().unwrap();
    assert_eq!(r.i32().unwrap(), 1);
    let mut attrs = LayoutParams::read(&mut r).unwrap();
    attrs.kind = 2;
    attrs.gravity = 0x11;
    attrs.flags = 2;
    attrs.width = -2;
    attrs.height = -2;
    attrs.dim_amount = 0.375;
    attrs.surface_insets = Rect {
        left: 7,
        top: 4,
        right: 3,
        bottom: 2,
    };
    attrs
}

#[test]
fn dialog_keeps_client_buffer_and_display_coordinates_separate() {
    let mut attrs = centered_dialog();
    let screen = DisplayConfiguration::new(801, 603, 240).unwrap();
    let first = dialog::geometry(&attrs, screen, 1., None, None).unwrap();
    assert_eq!(first.frame, whole([801, 603]));
    assert_eq!(first.surface_origin, [-7, -4]);
    assert_eq!(first.buffer_size, [811, 609]);
    let g = dialog::geometry(&attrs, screen, 0.75, None, Some([402, 201])).unwrap();
    assert_eq!(
        g.frame,
        Rect {
            left: 249,
            top: 226,
            right: 551,
            bottom: 377
        }
    );
    assert_eq!(
        g.client_frame,
        Rect {
            left: 332,
            top: 301,
            right: 735,
            bottom: 503
        }
    );
    assert_eq!(g.surface_origin, [244, 223]);
    assert_eq!(g.buffer_size, [413, 208]);
    assert_eq!(g.dim, 0.375);
    attrs.width = -1;
    attrs.y = -500;
    attrs.flags = 0;
    let g = dialog::geometry(&attrs, screen, 1., None, Some([90, 101])).unwrap();
    assert_eq!(g.frame, whole([801, 101]));
    assert_eq!(g.dim, 0.);
}

#[test]
fn dialog_rejects_invalid_geometry_without_acquiring_a_surface() {
    let mut attrs = centered_dialog();
    let valid =
        |a: &LayoutParams| dialog::geometry(a, display(), 1., None, Some([200, 301])).is_some();
    assert!(valid(&attrs));
    assert!(dialog::geometry(&attrs, display(), f32::NAN, None, None).is_none());
    assert!(dialog::geometry(&attrs, display(), 1., None, Some([0, 40])).is_none());
    attrs.dim_amount = f32::NAN;
    assert!(!valid(&attrs));
    attrs.dim_amount = 1.1;
    assert!(!valid(&attrs));
    attrs.dim_amount = 1.;
    attrs.surface_insets.left = i32::MAX;
    assert!(!valid(&attrs));
    attrs.surface_insets.left = -1;
    assert!(!valid(&attrs));
    attrs.surface_insets.left = 0;
    attrs.horizontal_margin = f32::INFINITY;
    assert!(!valid(&attrs));
    attrs.horizontal_margin = 0.;
    attrs.flags |= 0x4000;
    assert!(!valid(&attrs));
}

fn modal_request(id: &str) -> (Vec<u8>, Vec<u64>) {
    let (mut bytes, offsets) = received(id);
    let handle = offsets[0] as usize + 8;
    bytes[handle..handle + 4].copy_from_slice(&(WINDOW + 100).to_le_bytes());
    if matches!(id, "54" | "61") {
        let mut r = Reader::with_objects(&bytes, &offsets);
        r.interface(SESSION).unwrap();
        assert_eq!(r.handle().unwrap(), WINDOW + 100);
        assert_eq!(r.i32().unwrap(), 1);
        let at = r.position() as usize;
        for (delta, value) in [
            (0, -2i32),
            (4, -2),
            (16, 2),
            (20, 2),
            (36, 0x11),
            (48, TRANSLUCENT),
            (56, 1f32.to_bits() as i32),
            (60, 0.5f32.to_bits() as i32),
        ] {
            bytes[at + delta..at + delta + 4].copy_from_slice(&value.to_le_bytes());
        }
        if id == "61" {
            let at = bytes.len() - 24;
            bytes[at..at + 4].copy_from_slice(&480i32.to_le_bytes());
            bytes[at + 4..at + 8].copy_from_slice(&320i32.to_le_bytes());
        }
    }
    (bytes, offsets)
}

// G12.4am, reference 7a8b03b9 requests 37/38. Reuse the owned
// IWindow requests with translated handles and numeric layout fields.
fn dropdown(id: &str, parent: u32) -> (Vec<u8>, Vec<u64>) {
    let (mut bytes, offsets) = translated(id, Some(parent));
    let client = offsets[0] as usize + 8;
    bytes[client..client + 4].copy_from_slice(&(WINDOW + 100).to_le_bytes());
    let start = offsets[1] as usize - 76;
    let height = if id == "54" { 0 } else { 294 };
    for (delta, value) in [
        (0, 515i32),
        (4, height),
        (8, 539),
        (12, 125),
        (16, 1002),
        (20, 0x41860200),
        (36, 0x10800033),
        (48, TRANSLUCENT),
    ] {
        bytes[start + delta..start + delta + 4].copy_from_slice(&value.to_le_bytes());
    }
    if id == "61" {
        let end = bytes.len() - 24;
        bytes[end..end + 4].copy_from_slice(&515i32.to_le_bytes());
        bytes[end + 4..end + 8].copy_from_slice(&height.to_le_bytes());
    }
    (bytes, offsets)
}

#[test]
fn attached_dropdown_uses_its_parent_window_not_the_activity_token() {
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes[0].factor = 1.;
    let _base = b.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    b.call(RELAYOUT, &received("61"));
    b.call(FINISH_DRAWING, &received("64"));
    let base = b.sessions.windows[0].app.surface;
    let add = dropdown("54", WINDOW);
    assert_ne!(exception(&b.call(ADD_TO_DISPLAY_AS_USER, &add)), 0);
    b.windows.latch(base, display()).unwrap();
    b.presented = true;
    assert_ne!(
        exception(&b.call(ADD_TO_DISPLAY_AS_USER, &dropdown("54", WINDOW + 1))),
        0
    );
    let menu = b.call(ADD_TO_DISPLAY_AS_USER, &add);
    assert_eq!(exception(&menu), 0, "{:?}", menu.parcel.bytes);
    let bytes = &menu.parcel.bytes;
    assert_eq!(
        bytes[bytes.len() - 24..bytes.len() - 8],
        [0i32, 0, 1080, 2400].map(i32::to_le_bytes).concat()
    );
    assert_ne!(exception(&b.call(RELAYOUT, &dropdown("61", WINDOW + 1))), 0);
    assert_ne!(exception(&b.call(RELAYOUT, &modal_request("61"))), 0);
    let layout = b.call(RELAYOUT, &dropdown("61", WINDOW));
    assert_eq!(exception(&layout), 0);
    assert_eq!(
        layout.parcel.bytes[12..80],
        [
            539i32, 125, 1054, 419, -100000, -100000, 100000, 100000, 0, 0, 0, 0, 1, 0, 0, 1080,
            2400
        ]
        .map(i32::to_le_bytes)
        .concat()
    );
    b.call(FINISH_DRAWING, &modal_request("64"));
    assert!(b.windows.permits_input(&b.windows.scene().windows[0]));
    assert!(!b.windows.permits_input(&b.windows.scene().windows[1]));
    assert_eq!(exception(&b.call(REMOVE, &modal_request("80"))), 0);
    assert!(b.windows.permits_input(&b.windows.scene().windows[0]));
}

/// `PopupWindow` with focus is a panel (1000) unless a menu says otherwise.
#[test]
fn a_panel_that_takes_the_focus_is_placed_like_a_menu() {
    for kind in [1000i32, 1002, 1005] {
        let app = Recorder::default();
        let mut b = Bench::new(&app);
        b.sessions.processes[0].factor = 1.;
        let _base = b.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
        b.call(RELAYOUT, &received("61"));
        b.call(FINISH_DRAWING, &received("64"));
        let base = b.sessions.windows[0].app.surface;
        b.windows.latch(base, display()).unwrap();
        b.presented = true;
        let popup = |id, parent| {
            let (mut bytes, offsets) = dropdown(id, parent);
            let at = offsets[1] as usize - 60;
            assert_eq!(bytes[at..at + 4], 1002i32.to_le_bytes());
            bytes[at..at + 4].copy_from_slice(&kind.to_le_bytes());
            (bytes, offsets)
        };
        // It names a window, never the Activity nor a stranger.
        assert_ne!(exception(&b.call(ADD_TO_DISPLAY_AS_USER, &popup("54", WINDOW + 1))), 0);
        let added = b.call(ADD_TO_DISPLAY_AS_USER, &popup("54", WINDOW));
        assert_eq!(exception(&added), 0, "{kind}");
        let layout = b.call(RELAYOUT, &popup("61", WINDOW));
        assert_eq!(exception(&layout), 0);
        assert_eq!(
            layout.parcel.bytes[12..28],
            [539i32, 125, 1054, 419].map(i32::to_le_bytes).concat()
        );
        b.call(FINISH_DRAWING, &modal_request("64"));
        let scene = b.windows.scene();
        assert!(b.windows.permits_input(&scene.windows[0]));
        assert!(!b.windows.permits_input(&scene.windows[1]));
        assert_eq!(exception(&b.call(REMOVE, &modal_request("80"))), 0);
        assert!(b.windows.permits_input(&b.windows.scene().windows[0]));
    }
}

#[test]
fn a_popup_follows_each_half_of_its_gravity() {
    let mut a = centered_dialog();
    a.kind = 1000;
    a.flags = 0;
    [a.width, a.height, a.x, a.y] = [200, 100, 10, 20];
    let mut at = |gravity| {
        a.gravity = gravity;
        let asked = Some([200, 100]);
        dialog::geometry(&a, display(), 1., Some(whole([1000, 800])), asked).map(|g| [g.frame.left, g.frame.top])
    };
    assert_eq!(at(0x33), Some([10, 20]));
    assert_eq!(at(0x11), Some([410, 370]));
    assert_eq!(at(0x51), Some([410, 680]));
    assert_eq!(at(0x0080_0015), Some([790, 370]));
    // One that fills is asked by the size, and gravity never says it here.
    assert_eq!(at(0x77), None);
    assert_eq!(at(0), None);
}

/// The overflow button of an app may sit past the edge before the menu has a
/// size. r1 moves it inside, `Gravity.applyDisplay`.
#[test]
fn an_anchor_past_the_edge_moves_inside_before_and_after_the_measure() {
    let mut a = centered_dialog();
    a.kind = 1000;
    a.flags = 0;
    a.gravity = 0x33;
    [a.width, a.height, a.x, a.y] = [-2, -2, 602, 12];
    let at = |a: &LayoutParams, size| {
        dialog::geometry(a, display(), 1., Some(whole([600, 800])), size).map(|g| g.frame)
    };
    let frame = |left, top, right, bottom| Rect {
        left,
        top,
        right,
        bottom,
    };
    assert_eq!(at(&a, None), Some(frame(600, 12, 600, 12)));
    assert_eq!(at(&a, Some([300, 200])), Some(frame(300, 12, 600, 212)));
    [a.x, a.y] = [-5, 900];
    assert_eq!(at(&a, None), Some(frame(0, 800, 0, 800)));
    // Without limits it would stay outside, which is not composed yet.
    a.flags = 0x200;
    assert_eq!(at(&a, None), None);
}

#[test]
fn attached_dropdown_uses_the_resized_base_frame() {
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes[0].factor = 1.;
    let base_channel = b.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    assert_eq!(exception(&base_channel), 0);
    assert_eq!(exception(&b.call(RELAYOUT, &received("61"))), 0);
    assert_eq!(b.call(FINISH_DRAWING, &received("64")).drawn, Some(PID));
    let base = b.sessions.windows[0].app.surface;
    b.windows.latch(base, display()).unwrap();
    b.presented = true;
    let (mut bytes, objects) = received("70");
    let attrs = objects[0] as usize + 28 + 4;
    let tail = bytes.len() - 24;
    for (at, value) in [
        (attrs, 1080i32),
        (attrs + 4, 1640),
        (attrs + 36, 0x33),
        (tail, 1080),
        (tail + 4, 1640),
        (tail + 16, 3),
    ] {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    assert!(
        b.call(RELAYOUT_ASYNC, &(bytes, objects))
            .parcel
            .bytes
            .is_empty()
    );
    assert_eq!(
        b.sessions.windows[0].layout.unwrap().frame,
        whole([1080, 1640])
    );
    assert_eq!(b.windows.scene().windows[0].region, [0, 0, 1080, 1640]);

    let (mut outside, objects) = dropdown("54", WINDOW);
    let start = objects[1] as usize - 76;
    outside[start + 12..start + 16].copy_from_slice(&1700i32.to_le_bytes());
    let next = b.next_node;
    assert_eq!(
        exception(&b.call(ADD_TO_DISPLAY_AS_USER, &(outside, objects))),
        EX_UNSUPPORTED_OPERATION
    );
    assert_eq!(b.next_node, next);
    assert_ne!(
        exception(&b.call(ADD_TO_DISPLAY_AS_USER, &dropdown("54", WINDOW + 1))),
        0
    );

    let added = b.call(ADD_TO_DISPLAY_AS_USER, &dropdown("54", WINDOW));
    assert_eq!(exception(&added), 0);
    let bytes = &added.parcel.bytes;
    assert_eq!(
        bytes[bytes.len() - 24..bytes.len() - 8],
        [0i32, 0, 1080, 1640].map(i32::to_le_bytes).concat()
    );
    // Anchor completely below the resized parent is still refused.
    let (mut outside, objects) = dropdown("61", WINDOW);
    let start = objects[1] as usize - 76;
    outside[start + 12..start + 16].copy_from_slice(&1700i32.to_le_bytes());
    assert_eq!(
        exception(&b.call(RELAYOUT, &(outside, objects))),
        EX_UNSUPPORTED_OPERATION
    );
    // Anchor inside the parent whose tail overflows is clipped to the parent
    // edge by DISPLAY_CLIP_VERTICAL (r1 Gravity.applyDisplay).
    let (mut clipped, objects) = dropdown("61", WINDOW);
    let start = objects[1] as usize - 76;
    clipped[start + 12..start + 16].copy_from_slice(&1500i32.to_le_bytes());
    let clipped_reply = b.call(RELAYOUT, &(clipped, objects));
    assert_eq!(exception(&clipped_reply), 0);
    assert_eq!(
        clipped_reply.parcel.bytes[12..28],
        [539i32, 1500, 1054, 1640].map(i32::to_le_bytes).concat()
    );
    assert_eq!(b.sessions.windows[1].layout.unwrap().extent, [515, 140]);

    // Without FLAG_LAYOUT_NO_LIMITS its displayFrame is the area of the task.
    let (mut limited, objects) = dropdown("61", WINDOW);
    let start = objects[1] as usize - 76;
    limited[start + 20..start + 24].copy_from_slice(&0x41860000i32.to_le_bytes());
    let limited = b.call(RELAYOUT, &(limited, objects));
    assert_eq!(exception(&limited), 0);
    assert_eq!(
        limited.parcel.bytes[28..44],
        [0i32, 0, 1080, 2400].map(i32::to_le_bytes).concat()
    );

    let layout = b.call(RELAYOUT, &dropdown("61", WINDOW));
    assert_eq!(exception(&layout), 0);
    assert_eq!(
        layout.parcel.bytes[28..44],
        [-100_000i32, -100_000, 100_000, 100_000]
            .map(i32::to_le_bytes)
            .concat()
    );
    assert_eq!(
        layout.parcel.bytes[64..80],
        [0i32, 0, 1080, 1640].map(i32::to_le_bytes).concat()
    );
    assert_eq!(b.sessions.windows[1].layout.unwrap().extent, [515, 294]);
    b.call(FINISH_DRAWING, &modal_request("64"));
    let scene = b.windows.scene();
    let (top, _) = scene.dialog(&scene.windows[1]).unwrap();
    assert!(b.windows.permits_input(top));
    assert_eq!(exception(&b.call(REMOVE, &modal_request("80"))), 0);
    assert!(b.windows.permits_input(&b.windows.scene().windows[0]));
}

#[test]
fn a_resized_activity_returns_with_its_size() {
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes.clear();
    let mut process = counter();
    process.activity_token = Binder::Handle(17);
    process.factor = 1.;
    b.sessions.admit(process).unwrap();
    let main = |id| translated(id, Some(17));
    let sized = |id, height: i32| {
        let (mut bytes, objects) = main(id);
        let attrs = objects[0] as usize + 28 + 4;
        let requested = bytes.len() - 24;
        for (at, value) in [
            (attrs, 1080),
            (attrs + 4, height),
            (attrs + 36, 0x33),
            (requested, 1080),
            (requested + 4, height),
        ] {
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        if id == "70" {
            let seq = bytes.len() - 8;
            bytes[seq..seq + 4].copy_from_slice(&3i32.to_le_bytes());
        }
        (bytes, objects)
    };
    let switch = |b: &mut Bench<'_>, from, to, returning| {
        b.sessions.switch_activity(
            from,
            to,
            turn(returning),
            &mut Compositor {
                presented_base: b.windows.scene().latched,
                windows: &mut b.windows,
                display: display(),
                next_node: &mut b.next_node,
            },
        )
    };
    let base_channel = b.call(ADD_TO_DISPLAY_AS_USER, &main("54"));
    assert_eq!(exception(&base_channel), 0);
    // A first layout cannot choose its size.
    assert_eq!(
        exception(&b.call(RELAYOUT, &sized("61", 1640))),
        EX_UNSUPPORTED_OPERATION
    );
    assert_eq!(exception(&b.call(RELAYOUT, &main("61"))), 0);
    assert_eq!(b.call(FINISH_DRAWING, &main("64")).drawn, Some(PID));
    let base = b.sessions.windows[0].app.surface;
    b.windows.latch(base, display()).unwrap();
    b.presented = true;
    switch(&mut b, 17, 18, false).unwrap();
    // The size was asked for before the pause and arrives after it.
    b.call(RELAYOUT_ASYNC, &sized("70", 1640));
    let covered = b.sessions.windows[0].layout.unwrap();
    assert_eq!(covered.extent, [1080, 2400]);

    let child = |id| translate(line(id, "request"), Some(18), |_| WINDOW + 1);
    let child_channel = b.call(ADD_TO_DISPLAY_AS_USER, &child("54"));
    assert_eq!(exception(&child_channel), 0);
    assert_eq!(exception(&b.call(RELAYOUT, &child("61"))), 0);
    assert_eq!(b.call(FINISH_DRAWING, &child("64")).drawn, Some(PID));
    let top = b.sessions.windows[1].app.surface;
    b.windows.latch(top, display()).unwrap();
    switch(&mut b, 18, 17, true).unwrap();
    assert_eq!(
        exception(&b.call(RELAYOUT, &sized("61", 2410))),
        EX_UNSUPPORTED_OPERATION
    );
    assert_eq!(exception(&b.call(RELAYOUT, &sized("61", 1640))), 0);
    let layout = b.sessions.windows[0].layout.unwrap();
    assert_eq!(layout.extent, [1080, 1640]);
    assert_eq!(layout.frame, whole([1080, 1640]));
    assert_eq!(b.call(FINISH_DRAWING, &main("64")).drawn, Some(PID));
    b.sessions.revoke_all(&mut b.windows);
}

/// `Activity.recreate` in a resized window. The next window fills the area of
/// the Activity from its first layout, not the display.
#[test]
fn a_recreated_window_starts_with_the_size_of_its_activity() {
    let main = |id| translated(id, Some(17));
    for size in [None, Some([1080, 1640])] {
        let app = Recorder::default();
        let mut b = Bench::new(&app);
        b.sessions.processes.clear();
        let mut process = counter();
        process.activity_token = Binder::Handle(17);
        process.factor = 1.;
        b.sessions.admit(process).unwrap();
        let sequence = b.sessions.processes[0].layout.activity.seq + 1;
        if let Some(size) = size {
            b.sessions.change_size(17, size, sequence, false).unwrap();
        }
        let expected = size.unwrap_or([1080, 2400]);
        let channel = b.call(ADD_TO_DISPLAY_AS_USER, &main("54"));
        assert_eq!(exception(&channel), 0);
        let reply = b.call(RELAYOUT, &main("61"));
        assert_eq!(exception(&reply), 0);
        // displayFrame, by which the app measures its menus.
        let bounds = [0, 0, expected[0], expected[1]];
        assert_eq!(
            reply.parcel.bytes[28..44],
            bounds.map(i32::to_le_bytes).concat()
        );
        let layout = b.sessions.windows[0].layout.unwrap();
        assert_eq!(layout.extent, expected);
        assert_eq!(layout.frame, whole(expected));
        assert_eq!(b.call(FINISH_DRAWING, &main("64")).drawn, Some(PID));

        // Back to the whole display.
        b.sessions
            .change_size(17, [1080, 2400], sequence + 1, false)
            .unwrap();
        assert_eq!(exception(&b.call(RELAYOUT, &main("61"))), 0);
        assert_eq!(b.sessions.windows[0].layout.unwrap().extent, [1080, 2400]);
        b.sessions.revoke_all(&mut b.windows);
    }
}

/// One that finishes in `onCreate` has no window to hide or to wait for.
#[test]
fn an_activity_without_a_window_gives_its_place() {
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes.clear();
    let mut process = counter();
    process.activity_token = Binder::Handle(17);
    process.factor = 1.;
    b.sessions.admit(process).unwrap();
    let main = |id| translated(id, Some(17));
    let switch = |b: &mut Bench<'_>, from, to, returning| {
        b.sessions.switch_activity(
            from,
            to,
            turn(returning),
            &mut Compositor {
                presented_base: b.windows.scene().latched,
                windows: &mut b.windows,
                display: display(),
                next_node: &mut b.next_node,
            },
        )
    };
    let base_channel = b.call(ADD_TO_DISPLAY_AS_USER, &main("54"));
    assert_eq!(exception(&base_channel), 0);
    assert_eq!(exception(&b.call(RELAYOUT, &main("61"))), 0);
    assert_eq!(b.call(FINISH_DRAWING, &main("64")).drawn, Some(PID));
    let base = b.sessions.windows[0].app.surface;
    b.windows.latch(base, display()).unwrap();
    b.presented = true;
    // Another that never draws takes the place of the first one.
    switch(&mut b, 17, 18, false).unwrap();
    switch(&mut b, 18, 19, false).unwrap();
    assert!(b.sessions.owns_handle(19) && !b.sessions.owns_handle(18));
    // Only the one that is below can come back.
    assert_eq!(
        switch(&mut b, 19, 18, true).unwrap_err().kind(),
        io::ErrorKind::PermissionDenied
    );
    switch(&mut b, 19, 17, true).unwrap();
    assert_eq!(b.sessions.processes[0].activity_token, Binder::Handle(17));
    assert!(!b.sessions.owns_handle(19));
    assert_eq!(exception(&b.call(RELAYOUT, &main("61"))), 0);
    assert_eq!(b.call(FINISH_DRAWING, &main("64")).drawn, Some(PID));
    // Its window went away while it lives: that is not one that never had it.
    b.sessions.windows[0].background = Some(17);
    assert_eq!(
        switch(&mut b, 17, 18, false).unwrap_err().kind(),
        io::ErrorKind::ResourceBusy
    );
    b.sessions.revoke_all(&mut b.windows);
}

/// `onActivityResult` that opens another one: r1 never shows the caller again.
#[test]
fn an_activity_that_stays_hidden_can_be_covered_and_a_late_one_cannot() {
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes.clear();
    let mut process = counter();
    process.activity_token = Binder::Handle(17);
    process.factor = 1.;
    b.sessions.admit(process).unwrap();
    let msg = |id, token, client| translate(line(id, "request"), Some(token), |_| client);
    fn compositor<'a, 'b>(
        b: &'a mut Bench<'b>,
    ) -> (&'a mut WindowSessions<'b, Recorder>, Compositor<'a, 'static>) {
        (
            &mut b.sessions,
            Compositor {
                presented_base: b.windows.scene().latched,
                windows: &mut b.windows,
                display: display(),
                next_node: &mut b.next_node,
            },
        )
    }
    let switch = |b: &mut Bench<'_>, from, to, back: bool| {
        let (sessions, mut compositor) = compositor(b);
        sessions.switch_activity(from, to, turn(back), &mut compositor)
    };
    let announce = |b: &mut Bench<'_>| {
        let (sessions, compositor) = compositor(b);
        sessions.announce(&compositor)
    };
    let mut channels = Vec::new();
    for (token, client) in [(17, WINDOW), (18, WINDOW + 1)] {
        if token == 18 {
            switch(&mut b, 17, 18, false).unwrap();
        }
        for (code, id) in [(ADD_TO_DISPLAY_AS_USER, "54"), (RELAYOUT, "61")] {
            channels.push(b.call(code, &msg(id, token, client)));
        }
        b.call(FINISH_DRAWING, &msg("64", token, client));
        let layer = b.sessions.windows.last().unwrap().app.surface;
        b.windows.latch(layer, display()).unwrap();
        assert_eq!(announce(&mut b), Some((token, PID)));
    }
    switch(&mut b, 18, 17, true).unwrap();
    // It may still draw.
    assert_eq!(announce(&mut b), None);
    assert_eq!(
        switch(&mut b, 17, 19, false).unwrap_err().kind(),
        io::ErrorKind::ResourceBusy
    );
    let (mut gone, objects) = msg("61", 17, WINDOW);
    let at = gone.len() - 16;
    gone[at..at + 4].copy_from_slice(&4i32.to_le_bytes());
    let hidden = b.call(RELAYOUT, &(gone, objects));
    assert_eq!(exception(&hidden), 0);
    assert!(hidden.parcel.offsets.is_empty());
    assert!(b.sessions.unannounced());
    assert_eq!(announce(&mut b), Some((17, PID)));
    assert_eq!(announce(&mut b), None);
    b.sessions.windows.remove(1);
    switch(&mut b, 17, 19, false).unwrap();
    assert!(b.sessions.owns_handle(19) && b.sessions.owns_handle(17));
    // The next one opens, leaves, and the first one draws at last.
    switch(&mut b, 19, 17, true).unwrap();
    let shown = b.call(RELAYOUT, &msg("61", 17, WINDOW));
    assert_eq!((exception(&shown), shown.parcel.offsets.len()), (0, 2));
    let drawn = b.call(FINISH_DRAWING, &msg("64", 17, WINDOW));
    assert_eq!(drawn.drawn, Some(PID));
}

/// One that opens another before its first frame. r1 `completePause` resumes the
/// next one, and a late frame of the first must not come up over it.
#[test]
fn an_activity_that_drew_nothing_can_be_covered_and_its_late_frame_stays_hidden() {
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes.clear();
    let mut process = counter();
    process.activity_token = Binder::Handle(17);
    process.factor = 1.;
    b.sessions.admit(process).unwrap();
    let msg = |id, token, client| translate(line(id, "request"), Some(token), |_| client);
    let switch = |b: &mut Bench<'_>, from, to, back: bool| {
        b.sessions.switch_activity(
            from,
            to,
            turn(back),
            &mut Compositor {
                presented_base: b.windows.scene().latched,
                windows: &mut b.windows,
                display: display(),
                next_node: &mut b.next_node,
            },
        )
    };
    let open = |b: &mut Bench<'_>, token, client| {
        [(ADD_TO_DISPLAY_AS_USER, "54"), (RELAYOUT, "61")].map(|(code, id)| {
            let answer = b.call(code, &msg(id, token, client));
            assert_eq!(exception(&answer), 0);
            answer
        })
    };
    let first = open(&mut b, 17, WINDOW);
    // There is one, so nothing takes its place, and a stranger covers nothing.
    assert!(b.sessions.replace_activity(17, 18).is_err());
    assert!(switch(&mut b, 16, 18, false).is_err());
    switch(&mut b, 17, 18, false).unwrap();
    assert_eq!(b.sessions.processes[0].activity_token, Binder::Handle(18));
    let base = b.sessions.windows[0].app.surface;
    assert_eq!(b.call(FINISH_DRAWING, &msg("64", 17, WINDOW)).drawn, None);
    assert!(!b.sessions.windows[0].shown);
    assert!(!b.windows.scene().windows.iter().any(|w| w.layer == base && b.windows.permits_input(w)));
    let second = open(&mut b, 18, WINDOW + 1);
    let drawn = b.call(FINISH_DRAWING, &msg("64", 18, WINDOW + 1));
    assert_eq!(drawn.drawn, Some(PID));
    let top = b.sessions.windows[1].app.surface;
    b.windows.latch(top, display()).unwrap();
    switch(&mut b, 18, 17, true).unwrap();
    let again = b.call(RELAYOUT, &msg("61", 17, WINDOW));
    assert_eq!((exception(&again), again.parcel.offsets.len()), (0, 2));
    let drawn = b.call(FINISH_DRAWING, &msg("64", 17, WINDOW));
    assert_eq!(drawn.drawn, Some(PID));
    assert!(b.sessions.windows[0].shown);
    drop((first, second));
}

#[test]
fn a_covered_activity_hides_its_menu_and_recovers_it() {
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes.clear();
    let mut process = counter();
    process.activity_token = Binder::Handle(17);
    process.factor = 1.;
    b.sessions.admit(process).unwrap();
    let main = |id| translated(id, Some(17));
    let switch = |b: &mut Bench<'_>, from, to, returning| {
        b.sessions.switch_activity(
            from,
            to,
            turn(returning),
            &mut Compositor {
                presented_base: b.windows.scene().latched,
                windows: &mut b.windows,
                display: display(),
                next_node: &mut b.next_node,
            },
        )
    };
    let base_channel = b.call(ADD_TO_DISPLAY_AS_USER, &main("54"));
    assert_eq!(exception(&base_channel), 0);
    assert_eq!(exception(&b.call(RELAYOUT, &main("61"))), 0);
    assert_eq!(b.call(FINISH_DRAWING, &main("64")).drawn, Some(PID));
    let base = b.sessions.windows[0].app.surface;
    let channel = b.sessions.windows[0].token;
    b.windows.latch(base, display()).unwrap();
    b.presented = true;
    let popup = b.call(ADD_TO_DISPLAY_AS_USER, &dropdown("54", WINDOW));
    assert_eq!(exception(&popup), 0);
    assert_eq!(exception(&b.call(RELAYOUT, &dropdown("61", WINDOW))), 0);
    let layer = b.sessions.windows[1].app.surface;
    b.call(FINISH_DRAWING, &modal_request("64"));
    assert!(b.windows.scene().may_submit(layer, UID, PID));
    // The presenter still shows the menu: it is hidden first, and the
    // caller asks again.
    let blocked = b.sessions.switch_activity(
        17,
        18,
        OVER,
        &mut Compositor {
            presented_base: None,
            windows: &mut b.windows,
            display: display(),
            next_node: &mut b.next_node,
        },
    );
    assert_eq!(blocked.unwrap_err().kind(), io::ErrorKind::ResourceBusy);
    assert_eq!(b.sessions.processes[0].activity_token, Binder::Handle(17));
    assert!(b.sessions.covered_dialog(layer));
    let scene = b.windows.scene();
    let main_window = scene.windows.iter().find(|w| w.layer == base).unwrap();
    assert!(scene.dialogs(main_window).is_empty());
    assert!(b.windows.permits_input(main_window));
    switch(&mut b, 17, 18, false).unwrap();
    assert!(
        b.windows
            .scene()
            .windows
            .iter()
            .all(|w| !b.windows.permits_input(w))
    );

    let child = |id| translate(line(id, "request"), Some(18), |_| WINDOW + 1);
    let child_channel = b.call(ADD_TO_DISPLAY_AS_USER, &child("54"));
    assert_eq!(exception(&child_channel), 0);
    assert_eq!(exception(&b.call(RELAYOUT, &child("61"))), 0);
    assert_eq!(b.call(FINISH_DRAWING, &child("64")).drawn, Some(PID));
    let top = b.sessions.windows[2].app.surface;
    b.windows.latch(top, display()).unwrap();
    switch(&mut b, 18, 17, true).unwrap();
    assert_eq!(exception(&b.call(RELAYOUT, &main("61"))), 0);
    assert_eq!(b.call(FINISH_DRAWING, &main("64")).drawn, Some(PID));
    assert_eq!(b.sessions.windows[0].token, channel);
    assert_eq!(b.sessions.windows[0].client, WINDOW);
    assert_ne!(b.sessions.windows[0].app.surface, base);
    assert_eq!(b.sessions.processes[0].activity_token, Binder::Handle(17));
    assert_eq!(exception(&b.call(REMOVE, &child("80"))), 0);
    // The menu comes back over the renewed base, with the focus.
    let base = b.sessions.windows[0].app.surface;
    b.windows.latch(base, display()).unwrap();
    assert_eq!(b.sessions.windows.len(), 2);
    assert!(!b.sessions.covered_dialog(layer));
    assert_eq!(b.sessions.windows[1].dialog.unwrap().base, base);
    assert_eq!(exception(&b.call(RELAYOUT, &dropdown("61", WINDOW))), 0);
    b.call(FINISH_DRAWING, &modal_request("64"));
    let permitted = |b: &Bench<'_>| -> Vec<_> {
        (b.windows.scene().windows.iter())
            .filter(|w| b.windows.permits_input(w))
            .map(|w| w.layer)
            .collect()
    };
    assert_eq!(permitted(&b), [b.sessions.windows[1].app.surface]);
    assert_eq!(exception(&b.call(REMOVE, &modal_request("80"))), 0);
    assert_eq!(permitted(&b), [base]);
    b.sessions.revoke_all(&mut b.windows);
}

#[test]
fn calculator_menu_uses_the_base_client_as_its_attachment() {
    let log = include_str!("../../../../../tests/fixtures/quickcore/scene/calculator-menu.txt");
    let object = |id| {
        let (bytes, offsets) = capture(log, id, "request");
        let at = offsets[0] as usize;
        bytes[at..at + 24].to_vec()
    };
    let base = object("28");
    let menu = object("37");
    assert_ne!(base, menu);
    let request = |id| {
        translate(capture(log, id, "request"), None, |obj| {
            if obj == base {
                WINDOW
            } else {
                assert!(obj == menu);
                WINDOW + 100
            }
        })
    };
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes[0].factor = 1.;
    let first = b.call(ADD_TO_DISPLAY_AS_USER, &request("28"));
    assert_eq!(exception(&first), 0);
    assert_eq!(exception(&b.call(RELAYOUT, &request("30"))), 0);
    assert_eq!(b.call(FINISH_DRAWING, &request("31")).drawn, Some(PID));
    let layer = b.sessions.windows[0].app.surface;
    b.windows.latch(layer, display()).unwrap();
    b.presented = true;
    assert_eq!(exception(&b.call(RELAYOUT, &request("36"))), 0);
    let popup = b.call(ADD_TO_DISPLAY_AS_USER, &request("37"));
    assert_eq!(exception(&popup), 0);
    fn tail(bytes: &[u8]) -> &[u8] {
        &bytes[bytes.len() - 28..]
    }
    assert_eq!(
        tail(&popup.parcel.bytes),
        tail(&capture(log, "37", "reply").0)
    );
    let layout = b.call(RELAYOUT, &request("38"));
    assert_eq!(exception(&layout), 0);
    assert_eq!(
        layout.parcel.bytes[..88],
        capture(log, "38", "reply").0[..88]
    );
    assert_eq!(b.sessions.windows[1].layout.unwrap().extent, [557, 336]);
    for id in ["40", "41"] {
        assert!(
            b.call(FINISH_DRAWING, &request(id)).parcel.bytes.is_empty(),
            "finishDrawing {id}"
        );
    }
    let scene = b.windows.scene();
    let (top, dialog) = scene.dialog(&scene.windows[1]).unwrap();
    assert!(b.windows.permits_input(top));
    assert_eq!(dialog.origin, [518, 104]);
}

#[test]
fn anchored_geometry_limits_the_frame_and_offsets_the_shadow() {
    let mut a = centered_dialog();
    a.kind = 1002;
    a.gravity = 0x10800033;
    a.width = 515;
    a.height = 294;
    a.x = 539;
    a.y = 125;
    a.flags = 0x41860200;
    a.surface_insets = Rect {
        left: 21,
        top: 21,
        right: 21,
        bottom: 21,
    };
    let geometry = |a: &LayoutParams| dialog::geometry(a, display(), 1., None, Some([515, 294]));
    let g = geometry(&a).unwrap();
    assert_eq!(g.buffer_size, [557, 336]);
    assert_eq!(g.surface_origin, [518, 104]);
    assert_eq!(g.dim, 0.);
    // Without focus it is an overlay, which has its own geometry.
    a.flags |= 0x8;
    assert!(dialog::is_overlay(&a) && dialog::supported(&a));
    a.flags &= !0x8;
    for flag in [0x10, 0x20, 0x2000, 0x4000] {
        a.flags |= flag;
        assert!(!dialog::supported(&a));
        a.flags &= !flag;
    }
    a.x = i32::MAX;
    assert!(geometry(&a).is_none());
    a.x = -1;
    assert!(geometry(&a).is_none());
}

#[test]
fn a_dialog_only_borrows_focus_from_its_latched_activity() {
    for end in ["dismiss", "remove_base", "death", "broken"] {
        let app = Recorder::default();
        let mut bench = Bench::new(&app);
        let _base = bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
        bench.call(RELAYOUT, &received("61"));
        assert_eq!(bench.call(FINISH_DRAWING, &received("64")).drawn, Some(PID));
        let add = modal_request("54");
        let base = bench.sessions.windows[0].app.surface;
        // Drawn, then latched, but not on screen: a dialog waits.
        for latched in [false, true] {
            if latched {
                bench.windows.latch(base, display()).unwrap();
            }
            let early = bench.call(ADD_TO_DISPLAY_AS_USER, &add);
            assert_eq!(exception(&early), 0);
            assert_eq!(exception(&bench.call(RELAYOUT, &modal_request("61"))), 0);
            bench.call(FINISH_DRAWING, &modal_request("64"));
            assert!(bench.sessions.waits() && !bench.reveal());
            assert_eq!(bench.windows.scene().windows.len(), 1);
            assert!(!bench.sessions.windows[1].shown);
            assert_eq!(exception(&bench.call(REMOVE, &modal_request("80"))), 0);
        }
        bench.presented = true;
        let mut modal = bench.call(ADD_TO_DISPLAY_AS_USER, &add);
        assert_eq!(exception(&modal), 0, "{:?}", modal.parcel.bytes);
        assert_ne!(exception(&bench.call(ADD_TO_DISPLAY_AS_USER, &add)), 0);
        let layout = bench.call(RELAYOUT, &modal_request("61"));
        assert_eq!(exception(&layout), 0, "{:?}", layout.parcel.bytes);
        let panel = bench.sessions.windows[1].app.surface;
        assert_eq!(bench.sessions.opacity(base, UID, PID), Some(true));
        assert_eq!(bench.sessions.opacity(panel, UID, PID), Some(false));
        assert_eq!(bench.sessions.opacity(panel, UID + 1, PID), None);
        assert_eq!(bench.sessions.opacity(panel, UID, PID + 1), None);
        let frame = bench.sessions.windows[1].layout.unwrap().frame;
        assert!(frame.left > 0 && frame.top > 0);
        assert_eq!(
            [frame.right - frame.left, frame.bottom - frame.top],
            [480, 320]
        );
        if end == "broken" {
            drop(modal.parcel.file.take());
        }
        assert_eq!(bench.call(FINISH_DRAWING, &modal_request("64")).drawn, None);
        if end != "broken" {
            let scene = bench.windows.scene();
            assert_eq!(scene.windows.len(), 2);
            assert!(scene.dialog(&scene.windows[1]).is_some());
            assert!(bench.windows.permits_input(&scene.windows[0]));
            assert!(!bench.windows.permits_input(&scene.windows[1]));
            // The base under the dialog hears of the mode as well.
            let waiting = |bench: &Bench<'_>| {
                let windows = bench.sessions.windows.iter();
                windows.map(|w| w.connection.waiting()).collect::<Vec<_>>()
            };
            let before = waiting(&bench);
            let sessions = &mut bench.sessions;
            (sessions.set_touch_mode(&bench.windows, UID, PID, false)).unwrap();
            let told: Vec<_> = before.iter().map(|count| count + 1).collect();
            assert_eq!(waiting(&bench), told);
            // One that another Activity covers has no surface to hear with.
            bench.sessions.windows[0].background = Some(1);
            let sessions = &mut bench.sessions;
            (sessions.set_touch_mode(&bench.windows, UID, PID, true)).unwrap();
            assert_eq!(waiting(&bench)[0], told[0]);
            bench.sessions.windows[0].background = None;
        }
        match end {
            "dismiss" => assert_eq!(exception(&bench.call(REMOVE, &modal_request("80"))), 0),
            "remove_base" => {
                bench.call(REMOVE, &received("80"));
            }
            "death" => bench
                .sessions
                .died(u64::from(WINDOW + 100), &mut bench.windows),
            _ => {}
        }
        if matches!(end, "dismiss" | "broken") {
            assert_eq!(bench.sessions.windows.len(), 1);
            assert!(
                bench
                    .windows
                    .permits_input(&bench.windows.scene().windows[0])
            );
        } else {
            assert!(bench.sessions.windows.is_empty());
            assert!(bench.windows.scene().windows.is_empty());
        }
    }
}

impl Bench<'_> {
    fn reveal(&mut self) -> bool {
        let presented_base = self
            .presented
            .then_some(self.windows.scene().latched)
            .flatten();
        self.sessions.reveal_waiting(&mut Compositor {
            presented_base,
            windows: &mut self.windows,
            display: display(),
            next_node: &mut self.next_node,
        })
    }
}

#[test]
fn a_dialog_that_precedes_its_base_appears_only_above_it() {
    // Shown from onCreate (no base yet) or before the first frame.
    for base_first in [false, true] {
        let app = Recorder::default();
        let mut bench = Bench::new(&app);
        let mut channels = Vec::new();
        let requests = [received("54"), modal_request("54")];
        for at in if base_first { [0, 1] } else { [1, 0] } {
            let add = bench.call(ADD_TO_DISPLAY_AS_USER, &requests[at]);
            assert_eq!(exception(&add), 0, "{:?}", add.parcel.bytes);
            channels.push(add);
        }
        // Neither a second dialog nor a second base.
        for request in &requests {
            assert_ne!(exception(&bench.call(ADD_TO_DISPLAY_AS_USER, request)), 0);
        }
        let [base, dialog] = [0, 1].map(|i| bench.sessions.windows[i].app.surface);
        assert_eq!(bench.sessions.windows[1].dialog.unwrap().base, base);
        assert_eq!(exception(&bench.call(RELAYOUT, &modal_request("61"))), 0);
        assert_eq!(bench.call(FINISH_DRAWING, &modal_request("64")).drawn, None);
        assert!(bench.sessions.waits() && !bench.reveal());
        assert!(bench.windows.scene().windows.is_empty());
        bench.call(RELAYOUT, &received("61"));
        assert_eq!(bench.call(FINISH_DRAWING, &received("64")).drawn, Some(PID));
        // Drawn is not on screen yet.
        assert!(!bench.reveal());
        bench.windows.latch(base, display()).unwrap();
        assert!(!bench.reveal());
        bench.presented = true;
        assert!(bench.reveal() && !bench.sessions.waits() && !bench.reveal());
        let scene = bench.windows.scene();
        assert_eq!(scene.windows.len(), 2);
        assert!(scene.windows.iter().any(|w| w.layer == dialog));
        assert!(scene.dialog(&scene.windows[1]).is_some());
        bench.call(REMOVE, &received("80"));
        assert!(bench.sessions.windows.is_empty());
    }
}

#[test]
fn a_dialog_opened_by_a_menu_goes_above_it() {
    let app = Recorder::default();
    let mut bench = Bench::new(&app);
    bench.sessions.processes[0].factor = 1.;
    let _base = bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    bench.call(RELAYOUT, &received("61"));
    bench.call(FINISH_DRAWING, &received("64"));
    let base = bench.sessions.windows[0].app.surface;
    bench.windows.latch(base, display()).unwrap();
    bench.presented = true;
    let menu = |(mut bytes, offsets): (Vec<u8>, Vec<u64>)| {
        let at = offsets[0] as usize + 8;
        bytes[at..at + 4].copy_from_slice(&(WINDOW + 200).to_le_bytes());
        (bytes, offsets)
    };
    let popup = bench.call(ADD_TO_DISPLAY_AS_USER, &menu(dropdown("54", WINDOW)));
    assert_eq!(exception(&popup), 0, "{:?}", popup.parcel.bytes);
    let dialog = bench.call(ADD_TO_DISPLAY_AS_USER, &modal_request("54"));
    assert_eq!(exception(&dialog), 0, "{:?}", dialog.parcel.bytes);
    // The same window cannot be added twice.
    assert_ne!(
        exception(&bench.call(ADD_TO_DISPLAY_AS_USER, &modal_request("54"))),
        0
    );
    assert!(bench.sessions.windows[1].is_popup());
    let layout = bench.call(RELAYOUT, &menu(dropdown("61", WINDOW)));
    assert_eq!(exception(&layout), 0);
    bench.call(FINISH_DRAWING, &menu(modal_request("64")));
    assert_eq!(exception(&bench.call(RELAYOUT, &modal_request("61"))), 0);
    bench.call(FINISH_DRAWING, &modal_request("64"));
    assert!(!bench.sessions.waits());
    let top = |bench: &Bench<'_>| {
        let scene = bench.windows.scene();
        let base = scene.windows.last().unwrap();
        let stack = scene.dialogs(base);
        let (top, _) = stack[0];
        assert!(bench.windows.permits_input(top));
        for (below, _) in &stack[1..] {
            assert!(!bench.windows.permits_input(below));
        }
        assert!(!bench.windows.permits_input(base));
        (top.layer, stack.len())
    };
    let [popup, dialog] = [1, 2].map(|at| bench.sessions.windows[at].app.surface);
    assert_eq!(top(&bench), (dialog, 2));
    // The menu leaves from below and the dialog keeps the focus.
    let removed = bench.call(REMOVE, &menu(modal_request("80")));
    assert_eq!(exception(&removed), 0);
    assert!(!bench.windows.scene().may_submit(popup, UID, PID));
    assert_eq!(top(&bench), (dialog, 1));
    // The base goes with everything above it.
    bench.call(REMOVE, &received("80"));
    assert!(bench.sessions.windows.is_empty());
    assert!(bench.windows.scene().windows.is_empty());
}

/// A context menu: a centered dialog that names a window, not the Activity.
fn context_menu(id: &str, client: u32, parent: u32) -> (Vec<u8>, Vec<u64>) {
    let (mut bytes, offsets) = dropdown(id, parent);
    let at = offsets[0] as usize + 8;
    bytes[at..at + 4].copy_from_slice(&client.to_le_bytes());
    let start = offsets[1] as usize - 76;
    for (delta, value) in [
        (0, -2i32),
        (4, -2),
        (8, 0),
        (12, 0),
        (16, 1003),
        (20, 0x2_0002),
        (36, 0x11),
        (60, 0.5f32.to_bits() as i32),
    ] {
        bytes[start + delta..start + delta + 4].copy_from_slice(&value.to_le_bytes());
    }
    (bytes, offsets)
}

#[test]
fn a_context_menu_is_a_dialog_of_the_window_it_names() {
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes[0].factor = 1.;
    let _base = b.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    b.call(RELAYOUT, &received("61"));
    let menu = |id, parent| context_menu(id, WINDOW + 100, parent);
    // Its parent has to be shown, and be a window of this process.
    assert_ne!(
        exception(&b.call(ADD_TO_DISPLAY_AS_USER, &menu("54", WINDOW))),
        0
    );
    b.call(FINISH_DRAWING, &received("64"));
    let base = b.sessions.windows[0].app.surface;
    b.windows.latch(base, display()).unwrap();
    b.presented = true;
    assert_ne!(
        exception(&b.call(ADD_TO_DISPLAY_AS_USER, &menu("54", WINDOW + 1))),
        0
    );
    let added = b.call(ADD_TO_DISPLAY_AS_USER, &menu("54", WINDOW));
    assert_eq!(exception(&added), 0, "{:?}", added.parcel.bytes);
    assert!(!b.sessions.windows[1].is_popup());
    // The token stays, and an Activity token does not replace it.
    assert_ne!(exception(&b.call(RELAYOUT, &menu("61", WINDOW + 1))), 0);
    assert_ne!(exception(&b.call(RELAYOUT, &modal_request("61"))), 0);
    let laid = b.call(RELAYOUT, &menu("61", WINDOW));
    assert_eq!(exception(&laid), 0, "{:?}", laid.parcel.bytes);
    // Centered on the Activity, not placed from the corner of its parent.
    let layout = b.sessions.windows[1].layout.unwrap();
    assert_eq!(layout.frame.left, (1080 - 515) / 2);
    b.call(FINISH_DRAWING, &modal_request("64"));
    let (window, _) = b
        .windows
        .scene()
        .dialogs(b.windows.scene().windows.last().unwrap())[0];
    assert!(b.windows.permits_input(window));
    // A sub-window is not a parent.
    let nested = b.call(
        ADD_TO_DISPLAY_AS_USER,
        &context_menu("54", WINDOW + 101, WINDOW + 100),
    );
    assert_ne!(exception(&nested), 0);
    assert_eq!(exception(&b.call(REMOVE, &modal_request("80"))), 0);
    assert_eq!(b.sessions.windows.len(), 1);
}

#[test]
fn only_the_presented_base_can_yield_and_recover_its_own_channel() {
    for dead in [None, Some(17), Some(18)] {
        let app = Recorder::default();
        let mut bench = Bench::new(&app);
        bench.sessions.processes.clear();
        let mut process = counter();
        process.activity_token = Binder::Handle(17);
        bench.sessions.admit(process).unwrap();
        let mut channels = Vec::new();
        let switch = |b: &mut Bench<'_>, from, to, back: bool| {
            b.sessions.switch_activity(
                from,
                to,
                turn(back),
                &mut Compositor {
                    presented_base: b.presented.then_some(b.windows.scene().latched).flatten(),
                    windows: &mut b.windows,
                    display: display(),
                    next_node: &mut b.next_node,
                },
            )
        };
        for (activity, client) in [(17, WINDOW), (18, WINDOW + 1)] {
            let msg = |id| translate(line(id, "request"), Some(activity), |_| client);
            let add = bench.call(ADD_TO_DISPLAY_AS_USER, &msg("54"));
            assert_eq!(exception(&add), 0);
            channels.push(add);
            assert_eq!(exception(&bench.call(RELAYOUT, &msg("61"))), 0);
            assert_eq!(bench.call(FINISH_DRAWING, &msg("64")).drawn, Some(PID));
            let layer = bench.sessions.windows.last().unwrap().app.surface;
            bench.windows.latch(layer, display()).unwrap();
            if activity == 17 {
                assert!(switch(&mut bench, 17, 18, false).is_err());
                bench.presented = true;
                assert!(switch(&mut bench, 17, WINDOW, false).is_err());
                switch(&mut bench, 17, 18, false).unwrap();
                assert!(
                    bench
                        .windows
                        .presentation_target("dev.aether.probes.counter", |_| true)
                        .is_none()
                );
                assert!(
                    bench
                        .windows
                        .scene()
                        .windows
                        .iter()
                        .all(|w| !bench.windows.permits_input(w))
                );
                assert!(bench.sessions.owns_handle(17));
                let (mut body, objects) = msg("61");
                let nodes = bench.next_node;
                let last = bench.call(RELAYOUT, &msg("61"));
                assert_eq!(exception(&last), 0);
                assert_eq!(last.parcel.offsets.len(), 2);
                assert_eq!(bench.next_node, nodes);
                assert!(
                    bench
                        .windows
                        .scene()
                        .windows
                        .iter()
                        .all(|w| w.hidden && !bench.windows.permits_input(w))
                );
                assert_ne!(
                    exception(&bench.call(RELAYOUT, &translated("61", Some(18)))),
                    0
                );
                let visibility = body.len() - 16;
                body[visibility..visibility + 4].copy_from_slice(&4i32.to_le_bytes());
                let hidden = bench.call(RELAYOUT, &(body, objects));
                assert_eq!(exception(&hidden), 0);
                assert!(hidden.parcel.offsets.is_empty());
                let late = bench.call(RELAYOUT, &msg("61"));
                assert_eq!(exception(&late), 0);
                assert!(late.parcel.offsets.is_empty());
                assert_ne!(
                    exception(&bench.call(ADD_TO_DISPLAY_AS_USER, &msg("54"))),
                    0
                );
            }
        }
        let original = bench.sessions.windows[0].app.surface;
        assert!(switch(&mut bench, 18, 19, true).is_err());
        assert!(switch(&mut bench, 18, 17, false).is_err());
        if let Some(handle) = dead {
            bench.sessions.died(handle, &mut bench.windows);
            assert!(bench.sessions.windows.is_empty());
            assert!(bench.sessions.processes.is_empty());
            assert!(app.forgotten.borrow().contains(&(handle as u32, true)));
        } else {
            bench.windows.released_reference(original);
            let channel = bench.sessions.windows[0].token;
            switch(&mut bench, 18, 17, true).unwrap();
            assert!(
                bench
                    .windows
                    .scene()
                    .windows
                    .iter()
                    .all(|w| !bench.windows.permits_input(w))
            );
            assert_eq!(
                exception(&bench.call(RELAYOUT, &translated("61", Some(17)))),
                0
            );
            assert_eq!(
                bench
                    .call(FINISH_DRAWING, &translated("64", Some(17)))
                    .drawn,
                Some(PID)
            );
            assert_eq!(bench.sessions.windows[0].token, channel);
            assert!(switch(&mut bench, 17, 18, true).is_err());
            let active: Vec<_> = bench
                .windows
                .scene()
                .windows
                .iter()
                .filter(|w| bench.windows.permits_input(w))
                .map(|w| w.layer)
                .collect();
            assert_eq!(active, [bench.sessions.windows[0].app.surface]);
            assert_ne!(active[0], original);
            assert!(bench.windows.scene().owner(original).is_none());
            assert_eq!(bench.sessions.windows[0].client, WINDOW);
            bench.sessions.revoke_all(&mut bench.windows);
        }
        assert_eq!(app.forgotten.borrow().len(), 4);
        assert_eq!(app.watched.borrow().len(), 4);
    }
}

#[test]
fn dialog_cannot_override_display_or_input_policy() {
    let mut params = centered_dialog();
    params.format = TRANSLUCENT;
    assert!(dialog::supported(&params));
    for flag in [4, 8, 16, 32, 0x2000, 0x40000] {
        params.flags = flag | 2;
        assert!(!dialog::supported(&params));
    }
    params.flags = 2;
    params.input_features = 1;
    assert!(!dialog::supported(&params));
    params.input_features = 0;
    params.alpha = 0.5;
    assert!(!dialog::supported(&params));
}

#[test]
fn calculator_paused_base_releases_keep_screen_on_without_regaining_focus() {
    let log = include_str!("../../../../../tests/fixtures/quickcore/scene/calculator-picker.txt");
    let request = |id| translate(capture(log, id, "request"), Some(17), |_| WINDOW);
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes.clear();
    let mut process = counter();
    process.activity_token = Binder::Handle(17);
    process.factor = 1.;
    b.sessions.admit(process).unwrap();
    let first = b.call(ADD_TO_DISPLAY_AS_USER, &request("28"));
    assert_eq!(exception(&first), 0);
    assert_eq!(exception(&b.call(RELAYOUT, &request("30"))), 0);
    assert_eq!(b.call(FINISH_DRAWING, &request("31")).drawn, Some(PID));
    let layer = b.sessions.windows[0].app.surface;
    b.windows.latch(layer, display()).unwrap();
    for id in ["35", "39"] {
        assert_eq!(exception(&b.call(RELAYOUT, &request(id))), 0);
    }
    b.sessions
        .switch_activity(
            17,
            18,
            OVER,
            &mut Compositor {
                presented_base: Some(layer),
                windows: &mut b.windows,
                display: display(),
                next_node: &mut b.next_node,
            },
        )
        .unwrap();
    let (mut bytes, objects) = request("44");
    let result = b.call(RELAYOUT, &(bytes.clone(), objects.clone()));
    assert_eq!(exception(&result), 0);
    assert_eq!(result.parcel.offsets.len(), 2);
    // ARM64 IWindow with stability, typed-object marker and five layout fields.
    let flags = objects[0] as usize + 28 + 4 + 5 * 4;
    bytes[flags] ^= 8;
    // r1 only keeps the new flags. Neither focus nor touch comes with them.
    assert_eq!(exception(&b.call(RELAYOUT, &(bytes, objects))), 0);
    assert!(
        b.windows
            .scene()
            .windows
            .iter()
            .all(|w| w.hidden && !b.windows.permits_input(w))
    );
}

#[test]
fn three_presented_bases_return_only_to_the_immediate_caller() {
    let app = Recorder::default();
    let mut bench = Bench::new(&app);
    bench.sessions.processes.clear();
    let mut process = counter();
    process.activity_token = Binder::Handle(17);
    bench.sessions.admit(process).unwrap();
    let switch = |b: &mut Bench<'_>, from, to, back: bool| {
        b.sessions.switch_activity(
            from,
            to,
            turn(back),
            &mut Compositor {
                presented_base: b.windows.scene().latched,
                windows: &mut b.windows,
                display: display(),
                next_node: &mut b.next_node,
            },
        )
    };
    let mut channels = Vec::new();
    for (handle, client) in [(17, WINDOW), (18, WINDOW + 1), (19, WINDOW + 2)] {
        let msg = |id| translate(line(id, "request"), Some(handle), |_| client);
        let add = bench.call(ADD_TO_DISPLAY_AS_USER, &msg("54"));
        assert_eq!(exception(&add), 0);
        channels.push(add);
        assert_eq!(exception(&bench.call(RELAYOUT, &msg("61"))), 0);
        assert_eq!(bench.call(FINISH_DRAWING, &msg("64")).drawn, Some(PID));
        let layer = bench.sessions.windows.last().unwrap().app.surface;
        bench.windows.latch(layer, display()).unwrap();
        if handle < 19 {
            switch(&mut bench, handle, handle + 1, false).unwrap();
        }
    }
    assert!(switch(&mut bench, 19, 17, true).is_err());
    assert!(switch(&mut bench, 19, 18, false).is_err());
    switch(&mut bench, 19, 18, true).unwrap();
    assert_eq!(
        bench.sessions.processes[0].activity_token,
        Binder::Handle(18)
    );
    assert_eq!(bench.sessions.windows[0].background, Some(17));
    assert_eq!(bench.sessions.windows[1].background, None);
    assert_eq!(bench.sessions.windows[2].background, Some(19));
    bench.sessions.revoke_all(&mut bench.windows);
    assert_eq!(app.forgotten.borrow().len(), 6);
}

/// The insertion handle of a text field (activity-f2af0e13).
fn handle(id: &str, client: u32, parent: u32, [x, y]: [i32; 2]) -> (Vec<u8>, Vec<u64>) {
    let (mut bytes, offsets) = dropdown(id, parent);
    let at = offsets[0] as usize + 8;
    bytes[at..at + 4].copy_from_slice(&client.to_le_bytes());
    let start = offsets[1] as usize - 76;
    for (delta, value) in [
        (0, -2i32),
        (4, -2),
        (8, x),
        (12, y),
        (20, 0x41800208),
        (36, 0x0080_0033),
    ] {
        bytes[start + delta..start + delta + 4].copy_from_slice(&value.to_le_bytes());
    }
    if id == "61" {
        let end = bytes.len() - 24;
        bytes[end..end + 4].copy_from_slice(&132i32.to_le_bytes());
        bytes[end + 4..end + 8].copy_from_slice(&132i32.to_le_bytes());
    }
    (bytes, offsets)
}

#[test]
fn cursor_handles_follow_the_text_without_taking_the_focus() {
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes[0].factor = 1.;
    // Each reply owns the client end of an input channel.
    let _base = b.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    let mut channels = Vec::new();
    b.call(RELAYOUT, &received("61"));
    // Its parent has to be a window of this session.
    let orphan = b.call(
        ADD_TO_DISPLAY_AS_USER,
        &handle("54", WINDOW + 100, WINDOW + 50, [0, 0]),
    );
    assert_ne!(exception(&orphan), 0);
    b.call(FINISH_DRAWING, &received("64"));
    let base = b.sessions.windows[0].app.surface;
    b.windows.latch(base, display()).unwrap();
    b.presented = true;
    let foreign = b.call(
        ADD_TO_DISPLAY_AS_USER,
        &handle("54", WINDOW + 100, WINDOW + 7, [0, 0]),
    );
    assert_ne!(exception(&foreign), 0);
    for client in [WINDOW + 100, WINDOW + 101] {
        let added = b.call(
            ADD_TO_DISPLAY_AS_USER,
            &handle("54", client, WINDOW, [40, 260]),
        );
        assert_eq!(exception(&added), 0);
        channels.push(added);
        let laid = b.call(RELAYOUT, &handle("61", client, WINDOW, [40, 260]));
        assert_eq!(exception(&laid), 0);
        let (mut drawn, offsets) = modal_request("64");
        let at = offsets[0] as usize + 8;
        drawn[at..at + 4].copy_from_slice(&client.to_le_bytes());
        assert_eq!(b.call(FINISH_DRAWING, &(drawn, offsets)).drawn, None);
    }
    let main = |b: &Bench<'_>| {
        let windows = &b.windows.scene().windows;
        windows.iter().find(|w| w.layer == base).unwrap().clone()
    };
    let window = main(&b);
    assert!(b.windows.permits_input(&window));
    assert!(b.windows.scene().dialog(&window).is_none());
    assert_eq!(b.windows.scene().overlays(&window).count(), 2);
    // Dragged past the left edge of the display.
    let moved = b.call(RELAYOUT, &handle("61", WINDOW + 100, WINDOW, [-50, 300]));
    assert_eq!(exception(&moved), 0);
    let layer = b.sessions.windows[1].app.surface;
    let scene = b.windows.scene();
    let (overlay, dialog) = scene
        .overlays(&window)
        .find(|(w, _)| w.layer == layer)
        .unwrap();
    assert_eq!(dialog.frame_origin, [-50, 300]);
    assert_eq!(dialog.overlay, Some([132, 132]));
    assert!(!b.windows.permits_input(overlay));
    let overlay = overlay.clone();
    assert!(b.sessions.target_connection(&overlay).is_ok());
    assert_eq!(exception(&b.call(REMOVE, &modal_request("80"))), 0);
    let window = main(&b);
    assert!(b.windows.permits_input(&window));
    assert_eq!(b.windows.scene().overlays(&window).count(), 1);
    assert_eq!(exception(&b.call(REMOVE, &received("80"))), 0);
    assert!(b.sessions.windows.is_empty());
}

/// A popup opened before it has any content (Play Store, activity-1860ca0b).
#[test]
fn an_empty_popup_has_the_smallest_surface_and_no_area() {
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes[0].factor = 1.;
    let _base = b.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    b.call(RELAYOUT, &received("61"));
    b.call(FINISH_DRAWING, &received("64"));
    let base = b.sessions.windows[0].app.surface;
    b.windows.latch(base, display()).unwrap();
    b.presented = true;
    let popup = |id: &str, size: i32| {
        let (mut bytes, offsets) = handle(id, WINDOW + 100, WINDOW, [127, 78]);
        let start = offsets[1] as usize - 76;
        bytes[start..start + 8].copy_from_slice(&[size.to_le_bytes(); 2].concat());
        if id == "61" {
            let end = bytes.len() - 24;
            bytes[end..end + 8].copy_from_slice(&[size.to_le_bytes(); 2].concat());
        }
        (bytes, offsets)
    };
    let added = b.call(ADD_TO_DISPLAY_AS_USER, &popup("54", 0));
    assert_eq!(exception(&added), 0);
    for size in [0, 90, 0] {
        assert_eq!(exception(&b.call(RELAYOUT, &popup("61", size))), 0);
        let window = &b.sessions.windows[1];
        assert_eq!(window.dialog.unwrap().overlay, Some([size, size]));
        assert_eq!(window.layout.unwrap().extent, [size.max(1); 2]);
    }
    assert_ne!(exception(&b.call(RELAYOUT, &popup("61", -5))), 0);
}

#[test]
fn a_popup_of_a_window_that_has_not_drawn_waits_for_it() {
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes[0].factor = 1.;
    let _base = b.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    b.call(RELAYOUT, &received("61"));
    let popup = |id: &str| handle(id, WINDOW + 100, WINDOW, [127, 78]);
    assert_eq!(exception(&b.call(ADD_TO_DISPLAY_AS_USER, &popup("54"))), 0);
    assert_eq!(exception(&b.call(RELAYOUT, &popup("61"))), 0);
    let (mut drawn, offsets) = modal_request("64");
    let at = offsets[0] as usize + 8;
    drawn[at..at + 4].copy_from_slice(&(WINDOW + 100).to_le_bytes());
    assert_eq!(b.call(FINISH_DRAWING, &(drawn, offsets)).drawn, None);
    let shown = |b: &Bench<'_>| b.sessions.windows.iter().map(|w| w.shown).collect::<Vec<_>>();
    assert_eq!(shown(&b), [false, false]);
    assert!(b.sessions.waits());

    b.call(FINISH_DRAWING, &received("64"));
    let base = b.sessions.windows[0].app.surface;
    b.windows.latch(base, display()).unwrap();
    b.presented = true;
    assert!(b.reveal());
    assert_eq!(shown(&b), [true, true]);
    assert!(!b.sessions.waits());
}

#[test]
fn a_dialog_that_changes_size_stays_centered_and_keeps_the_focus() {
    let app = Recorder::default();
    let mut bench = Bench::new(&app);
    bench.sessions.processes[0].factor = 1.;
    let _base = bench.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    bench.call(RELAYOUT, &received("61"));
    bench.call(FINISH_DRAWING, &received("64"));
    let base = bench.sessions.windows[0].app.surface;
    bench.windows.latch(base, display()).unwrap();
    bench.presented = true;
    let add = bench.call(ADD_TO_DISPLAY_AS_USER, &modal_request("54"));
    assert_eq!(exception(&add), 0, "{:?}", add.parcel.bytes);
    let layout = |bench: &mut Bench<'_>, height: i32| {
        let (mut bytes, offsets) = modal_request("61");
        let at = bytes.len() - 20;
        bytes[at..at + 4].copy_from_slice(&height.to_le_bytes());
        assert_eq!(exception(&bench.call(RELAYOUT, &(bytes, offsets))), 0);
        bench.call(FINISH_DRAWING, &modal_request("64"));
        let scene = bench.windows.scene();
        let stack = scene.dialogs(scene.windows.last().unwrap());
        assert_eq!(stack.len(), 1);
        assert!(bench.windows.permits_input(stack[0].0));
        (stack[0].0.layer, stack[0].1.frame_origin)
    };
    let (layer, small) = layout(&mut bench, 320);
    for height in [640, 100, 320] {
        let (same, origin) = layout(&mut bench, height);
        // One window all along, centered by its new height.
        assert_eq!(same, layer);
        assert_eq!(origin, [small[0], small[1] + (320 - height) / 2]);
    }
}

/// `Activity.recreate()` of a covered Activity, as when the theme changes.
#[test]
fn a_covered_activity_replaces_its_window_and_shows_it_when_it_returns() {
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes.clear();
    let mut process = counter();
    process.activity_token = Binder::Handle(17);
    b.sessions.admit(process).unwrap();
    let msg = |id, token, client| translate(line(id, "request"), Some(token), |_| client);
    let remove = |client| {
        let mut request = Writer::default();
        let mut objects = Vec::new();
        request.interface("android.view.IWindowSession");
        request.handle(&mut objects, client);
        (request.bytes, objects)
    };
    let switch = |b: &mut Bench<'_>, from, to, back: bool| {
        b.sessions.switch_activity(
            from,
            to,
            turn(back),
            &mut Compositor {
                presented_base: b.windows.scene().latched,
                windows: &mut b.windows,
                display: display(),
                next_node: &mut b.next_node,
            },
        )
    };
    // The app keeps its end of every input channel.
    let mut channels = Vec::new();
    let mut open = |b: &mut Bench<'_>, token, client| {
        for (code, id) in [(ADD_TO_DISPLAY_AS_USER, "54"), (RELAYOUT, "61")] {
            let answer = b.call(code, &msg(id, token, client));
            assert_eq!(exception(&answer), 0);
            channels.push(answer);
        }
        let drawn = b.call(FINISH_DRAWING, &msg("64", token, client));
        assert_eq!(drawn.drawn, Some(PID));
        let base = b.sessions.windows.iter().find(|w| w.client == client);
        let layer = base.unwrap().app.surface;
        b.windows.latch(layer, display()).unwrap();
        layer
    };
    open(&mut b, 17, WINDOW);
    switch(&mut b, 17, 18, false).unwrap();
    let top = open(&mut b, 18, WINDOW + 1);
    let again = msg("54", 17, WINDOW + 2);
    // Only an Activity that removed its window can add another one.
    assert_ne!(exception(&b.call(ADD_TO_DISPLAY_AS_USER, &again)), 0);
    assert_eq!(exception(&b.call(REMOVE, &remove(WINDOW))), 0);
    assert!(b.sessions.owns_handle(17));
    let stranger = msg("54", 9999, WINDOW + 2);
    assert_ne!(exception(&b.call(ADD_TO_DISPLAY_AS_USER, &stranger)), 0);
    let added = b.call(ADD_TO_DISPLAY_AS_USER, &again);
    assert_eq!(exception(&added), 0);
    let twice = msg("54", 17, WINDOW + 3);
    assert_ne!(exception(&b.call(ADD_TO_DISPLAY_AS_USER, &twice)), 0);
    let (mut gone, objects) = msg("61", 17, WINDOW + 2);
    let visibility = gone.len() - 16;
    gone[visibility..visibility + 4].copy_from_slice(&8i32.to_le_bytes());
    for request in [(gone, objects), msg("61", 17, WINDOW + 2)] {
        let answer = b.call(RELAYOUT, &request);
        assert_eq!(exception(&answer), 0);
        assert!(answer.parcel.offsets.is_empty());
    }
    let drawn = b.call(FINISH_DRAWING, &msg("64", 17, WINDOW + 2));
    assert_eq!(drawn.drawn, None);
    let focused = |b: &Bench<'_>| -> Vec<_> {
        (b.windows.scene().windows.iter())
            .filter(|w| b.windows.permits_input(w))
            .map(|w| w.layer)
            .collect()
    };
    assert_eq!(focused(&b), [top]);
    switch(&mut b, 18, 17, true).unwrap();
    assert_eq!(exception(&b.call(REMOVE, &remove(WINDOW + 1))), 0);
    let shown = b.call(RELAYOUT, &msg("61", 17, WINDOW + 2));
    assert_eq!(exception(&shown), 0);
    assert_eq!(shown.parcel.offsets.len(), 2);
    let drawn = b.call(FINISH_DRAWING, &msg("64", 17, WINDOW + 2));
    assert_eq!(drawn.drawn, Some(PID));
    assert_eq!(focused(&b), [b.sessions.windows[0].app.surface]);

    // A place that is not taken goes with the window that covered it.
    let layer = b.sessions.windows[0].app.surface;
    b.windows.latch(layer, display()).unwrap();
    switch(&mut b, 17, 19, false).unwrap();
    open(&mut b, 19, WINDOW + 4);
    assert_eq!(exception(&b.call(REMOVE, &remove(WINDOW + 2))), 0);
    assert_eq!(exception(&b.call(REMOVE, &remove(WINDOW + 4))), 0);
    assert!(!b.sessions.owns_handle(17));
    let watched = app.watched.borrow().len();
    b.sessions.revoke_all(&mut b.windows);
    assert_eq!(app.forgotten.borrow().len(), watched);
}

fn floating_activity_request(
    id: &str,
    token: u32,
    client: u32,
    size: [i32; 2],
    at: [i32; 2],
    gravity: i32,
    flags: i32,
    dim: f32,
    requested: [i32; 2],
) -> (Vec<u8>, Vec<u64>) {
    let (mut bytes, offsets) = translate(line(id, "request"), Some(token), |_| client);
    let client_at = offsets[0] as usize + 8;
    bytes[client_at..client_at + 4].copy_from_slice(&client.to_le_bytes());
    let mut r = Reader::with_objects(&bytes, &offsets);
    r.interface(SESSION).unwrap();
    assert_eq!(r.handle().unwrap(), client);
    assert_eq!(r.i32().unwrap(), 1);
    let pos = r.position() as usize;
    for (delta, value) in [
        (0, size[0]),
        (4, size[1]),
        (8, at[0]),
        (12, at[1]),
        (16, TYPE_BASE_APPLICATION),
        (20, flags),
        (36, gravity),
        (48, TRANSLUCENT),
        (56, 1f32.to_bits() as i32),
        (60, dim.to_bits() as i32),
    ] {
        bytes[pos + delta..pos + delta + 4].copy_from_slice(&value.to_le_bytes());
    }
    if id == "61" {
        let req = bytes.len() - 24;
        bytes[req..req + 4].copy_from_slice(&requested[0].to_le_bytes());
        bytes[req + 4..req + 8].copy_from_slice(&requested[1].to_le_bytes());
    }
    (bytes, offsets)
}

#[test]
fn dialog_activity_geometry_follows_android_gravity_and_bounds() {
    let mut attrs = centered_dialog();
    attrs.kind = TYPE_BASE_APPLICATION;
    attrs.surface_insets = Rect::default();
    let screen = DisplayConfiguration::new(1080, 2400, 420).unwrap();

    // CENTER + WRAP_CONTENT
    let g = dialog::activity_geometry(&attrs, screen, 1., None, Some([800, 500])).unwrap();
    assert_eq!(
        g.frame,
        Rect {
            left: 140,
            top: 950,
            right: 940,
            bottom: 1450
        }
    );
    assert_eq!(g.buffer_size, [800, 500]);
    assert_eq!(g.dim, 0.375);

    // NO_GRAVITY centers identically to Gravity.CENTER.
    attrs.gravity = 0;
    let no_gravity = dialog::activity_geometry(&attrs, screen, 1., None, Some([800, 500])).unwrap();
    assert_eq!(no_gravity.frame, g.frame);

    // BOTTOM | CENTER_HORIZONTAL with vertical offset.
    attrs.gravity = 0x51;
    attrs.y = 40;
    attrs.flags = 0;
    let bottom = dialog::activity_geometry(&attrs, screen, 1., None, Some([600, 300])).unwrap();
    assert_eq!(
        bottom.frame,
        Rect {
            left: 240,
            top: 2060,
            right: 840,
            bottom: 2360
        }
    );
    assert_eq!(bottom.dim, 0.);

    // START | TOP with RELATIVE_LAYOUT_DIRECTION maps to LEFT | TOP in LTR.
    attrs.gravity = 0x0080_0033;
    attrs.x = 24;
    attrs.y = 32;
    let start_top = dialog::activity_geometry(&attrs, screen, 1., None, Some([400, 200])).unwrap();
    assert_eq!(
        start_top.frame,
        Rect {
            left: 24,
            top: 32,
            right: 424,
            bottom: 232
        }
    );

    // Clamps oversized measured dialog to parent when FLAG_LAYOUT_NO_LIMITS is absent.
    attrs.gravity = 0x11;
    attrs.x = 0;
    attrs.y = 0;
    let clamped = dialog::activity_geometry(&attrs, screen, 1., None, Some([1500, 3000])).unwrap();
    assert_eq!(clamped.frame, whole([1080, 2400]));

    // Compat scale 0.75 keeps physical frame and client frame distinct.
    let scaled_geom =
        dialog::activity_geometry(&attrs, screen, 0.75, None, Some([800, 400])).unwrap();
    assert_eq!(
        scaled_geom.frame,
        Rect {
            left: 240,
            top: 1050,
            right: 840,
            bottom: 1350
        }
    );
    assert_eq!(
        scaled_geom.client_frame,
        Rect {
            left: 320,
            top: 1400,
            right: 1120,
            bottom: 1800
        }
    );

    // Negative controls.
    assert!(dialog::activity_geometry(&attrs, screen, 1., None, Some([0, 200])).is_none());
    attrs.flags = 0x4000; // FLAG_SCALED
    assert!(dialog::activity_geometry(&attrs, screen, 1., None, Some([400, 200])).is_none());
    attrs.flags = 2;
    attrs.dim_amount = 1.5;
    assert!(dialog::activity_geometry(&attrs, screen, 1., None, Some([400, 200])).is_none());
    attrs.dim_amount = 0.5;
    attrs.alpha = 0.5;
    assert!(dialog::activity_geometry(&attrs, screen, 1., None, Some([400, 200])).is_none());
    attrs.alpha = 1.;
    attrs.horizontal_margin = f32::NAN;
    assert!(dialog::activity_geometry(&attrs, screen, 1., None, Some([400, 200])).is_none());

    // Plain top-left resize is NOT a dialog Activity.
    attrs.horizontal_margin = 0.;
    attrs.gravity = 0x33;
    attrs.width = 900;
    attrs.height = 1200;
    attrs.flags = 0;
    assert!(!dialog::is_dialog_activity(&attrs));
    // WRAP_CONTENT or CENTER or FLAG_DIM_BEHIND IS a dialog Activity.
    attrs.width = -2;
    assert!(dialog::is_dialog_activity(&attrs));
    attrs.width = 900;
    attrs.gravity = 0x11;
    assert!(dialog::is_dialog_activity(&attrs));
}

#[test]
fn standalone_dialog_activity_centers_and_resizes_without_changing_activity_config() {
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes.clear();
    let mut process = counter();
    process.activity_token = Binder::Handle(17);
    process.factor = 1.;
    b.sessions.admit(process).unwrap();

    let add = floating_activity_request("54", 17, WINDOW, [-2, -2], [0, 0], 0x11, 2, 0.5, [0, 0]);
    let added = b.call(ADD_TO_DISPLAY_AS_USER, &add);
    assert_eq!(exception(&added), 0);
    let _channel = added.parcel.file.clone();

    let first =
        floating_activity_request("61", 17, WINDOW, [-2, -2], [0, 0], 0x11, 2, 0.5, [700, 400]);
    let reply = b.call(RELAYOUT, &first);
    assert_eq!(exception(&reply), 0);
    let mut r = Reader::with_objects(&reply.parcel.bytes, &reply.parcel.offsets);
    let words: Vec<i32> = (0..7).map(|_| r.i32().unwrap()).collect();
    assert_eq!(words, [0, 3, 1, 190, 1000, 890, 1400]);
    let drawn = b.call(
        FINISH_DRAWING,
        &translate(line("64", "request"), Some(17), |_| WINDOW),
    );
    assert_eq!(drawn.drawn, Some(PID));
    let layer = b.sessions.windows[0].app.surface;
    assert!(b.sessions.windows[0].floating);
    // Must NOT tell ActivityAuthority that the Activity display shrank to the dialog size.
    assert_eq!(b.sessions.sized(layer, [700, 400], false), None);

    // Content change re-centers and updates the window extent.
    let second =
        floating_activity_request("61", 17, WINDOW, [-2, -2], [0, 0], 0x11, 2, 0.5, [900, 600]);
    let reply = b.call(RELAYOUT, &second);
    assert_eq!(exception(&reply), 0);
    let mut r = Reader::with_objects(&reply.parcel.bytes, &reply.parcel.offsets);
    let words: Vec<i32> = (0..7).map(|_| r.i32().unwrap()).collect();
    assert_eq!(&words[3..7], &[90, 900, 990, 1500]);
    assert_eq!(b.sessions.windows[0].layout.unwrap().extent, [900, 600]);
}

const OVER: Switch = Switch::Over { see_through: false };

fn turn(back: bool) -> Switch {
    if back { Switch::Back { stayed: false } } else { OVER }
}

/// A opens B, whose theme leaves A on screen, and B opens C.
#[test]
fn a_see_through_activity_shows_the_one_below_and_can_be_covered() {
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes.clear();
    let mut process = counter();
    process.activity_token = Binder::Handle(17);
    process.factor = 1.;
    b.sessions.admit(process).unwrap();
    let msg = |id, token, client| translate(line(id, "request"), Some(token), |_| client);
    let switch = |b: &mut Bench<'_>, from, to, change| {
        b.sessions.switch_activity(
            from,
            to,
            change,
            &mut Compositor {
                presented_base: b.windows.scene().latched,
                windows: &mut b.windows,
                display: display(),
                next_node: &mut b.next_node,
            },
        )
    };
    let hidden = |b: &Bench<'_>, layer| {
        let scene = b.windows.scene();
        scene.windows.iter().find(|w| w.layer == layer).unwrap().hidden
    };
    let mut channels = Vec::new();
    let mut open = |b: &mut Bench<'_>, token, client| {
        let added = b.call(ADD_TO_DISPLAY_AS_USER, &msg("54", token, client));
        assert_eq!(exception(&added), 0);
        channels.push(added.parcel.file.clone());
        assert_eq!(exception(&b.call(RELAYOUT, &msg("61", token, client))), 0);
        assert_eq!(b.call(FINISH_DRAWING, &msg("64", token, client)).drawn, Some(PID));
    };
    open(&mut b, 17, WINDOW);
    let first = b.sessions.windows[0].app.surface;
    b.windows.latch(first, display()).unwrap();
    b.presented = true;

    // The one below keeps its window and gets the input back at once, also
    // from one that never had a window.
    for drawn in [false, true] {
        switch(&mut b, 17, 18, Switch::Over { see_through: true }).unwrap();
        assert!(!hidden(&b, first));
        if drawn {
            open(&mut b, 18, WINDOW + 3);
        }
        switch(&mut b, 18, 17, Switch::Back { stayed: true }).unwrap();
        assert!(!b.sessions.windows[0].returning && !hidden(&b, first));
        let scene = b.windows.scene();
        let base = scene.windows.iter().find(|w| w.layer == first).unwrap();
        assert!(b.windows.permits_input(base) && scene.dialog(base).is_none());
    }
    assert!(switch(&mut b, 17, 18, Switch::Back { stayed: true }).is_err());
    let mut request = Writer::default();
    let mut objects = Vec::new();
    request.interface("android.view.IWindowSession");
    request.handle(&mut objects, WINDOW + 3);
    assert_eq!(exception(&b.call(REMOVE, &(request.bytes, objects))), 0);
    let scene = b.windows.scene();
    let base = scene.windows.iter().find(|w| w.layer == first).unwrap();
    assert!(b.windows.permits_input(base));

    switch(&mut b, 17, 18, Switch::Over { see_through: true }).unwrap();
    open(&mut b, 18, WINDOW + 1);
    let second = b.sessions.windows[1].app.surface;
    assert!(b.sessions.windows[1].is_floating_activity());
    assert!(!hidden(&b, first) && !hidden(&b, second));

    // An opaque one hides both, and each one comes back in its turn.
    switch(&mut b, 18, 19, OVER).unwrap();
    assert!(hidden(&b, first) && hidden(&b, second));
    open(&mut b, 19, WINDOW + 2);
    let third = b.sessions.windows[2].app.surface;
    assert!(b.sessions.windows[2].dialog.is_none());
    b.windows.latch(third, display()).unwrap();
    for (at, from, to) in [(1, 19, 18), (0, 18, 17)] {
        switch(&mut b, from, to, turn(true)).unwrap();
        let client = WINDOW + at as u32;
        assert_eq!(exception(&b.call(RELAYOUT, &msg("61", to, client))), 0);
        assert_eq!(b.call(FINISH_DRAWING, &msg("64", to, client)).drawn, Some(PID));
        let layer = b.sessions.windows[at].app.surface;
        b.windows.latch(layer, display()).unwrap();
        let scene = b.windows.scene();
        let top = scene.windows.iter().find(|w| w.layer == layer).unwrap();
        assert!(b.windows.permits_input(top));
        let mut request = Writer::default();
        let mut objects = Vec::new();
        request.interface("android.view.IWindowSession");
        request.handle(&mut objects, client + 1);
        assert_eq!(exception(&b.call(REMOVE, &(request.bytes, objects))), 0);
    }
}

#[test]
fn dialog_activity_preserves_underlying_activity_focus_and_return() {
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes.clear();
    let mut process = counter();
    process.activity_token = Binder::Handle(17);
    process.factor = 1.;
    b.sessions.admit(process).unwrap();

    let msg = |id, token, client| translate(line(id, "request"), Some(token), |_| client);
    let remove = |client| {
        let mut request = Writer::default();
        let mut objects = Vec::new();
        request.interface("android.view.IWindowSession");
        request.handle(&mut objects, client);
        (request.bytes, objects)
    };
    let switch = |b: &mut Bench<'_>, from, to, back: bool| {
        b.sessions.switch_activity(
            from,
            to,
            turn(back),
            &mut Compositor {
                presented_base: b.windows.scene().latched,
                windows: &mut b.windows,
                display: display(),
                next_node: &mut b.next_node,
            },
        )
    };

    // Open base Activity A (token 17).
    let added_a = b.call(ADD_TO_DISPLAY_AS_USER, &msg("54", 17, WINDOW));
    assert_eq!(exception(&added_a), 0);
    let _channel_a = added_a.parcel.file.clone();
    assert_eq!(exception(&b.call(RELAYOUT, &msg("61", 17, WINDOW))), 0);
    assert_eq!(b.call(FINISH_DRAWING, &msg("64", 17, WINDOW)).drawn, Some(PID));
    let base_layer = b.sessions.windows[0].app.surface;
    b.windows.latch(base_layer, display()).unwrap();
    b.presented = true;

    // Launch dialog-themed Activity B (token 18) on top of A.
    switch(&mut b, 17, 18, false).unwrap();
    let add_b =
        floating_activity_request("54", 18, WINDOW + 1, [-2, -2], [0, 0], 0x11, 2, 0.5, [0, 0]);
    let added_b = b.call(ADD_TO_DISPLAY_AS_USER, &add_b);
    assert_eq!(exception(&added_b), 0);
    let _channel_b = added_b.parcel.file.clone();

    // Base A must be visible again underneath B!
    let base_win = b
        .windows
        .scene()
        .windows
        .iter()
        .find(|w| w.layer == base_layer)
        .unwrap();
    assert!(!base_win.hidden);

    let relayout_b = floating_activity_request(
        "61",
        18,
        WINDOW + 1,
        [-2, -2],
        [0, 0],
        0x11,
        2,
        0.5,
        [800, 500],
    );
    let reply = b.call(RELAYOUT, &relayout_b);
    assert_eq!(exception(&reply), 0);
    let mut r = Reader::with_objects(&reply.parcel.bytes, &reply.parcel.offsets);
    let words: Vec<i32> = (0..7).map(|_| r.i32().unwrap()).collect();
    assert_eq!(&words[3..7], &[140, 950, 940, 1450]);

    let drawn_b = b.call(FINISH_DRAWING, &msg("64", 18, WINDOW + 1));
    assert_eq!(drawn_b.drawn, None);

    let scene = b.windows.scene();
    let base_win = scene.windows.iter().find(|w| w.layer == base_layer).unwrap();
    let (top, dialog) = scene.dialog(base_win).unwrap();
    assert_eq!(dialog.base, base_layer);
    assert_eq!(dialog.frame_origin, [140, 950]);
    assert_eq!(dialog.dim, 0.5);
    assert!(b.windows.permits_input(top));
    assert!(!b.windows.permits_input(base_win));

    // Close dialog Activity B and return to A.
    assert_eq!(exception(&b.call(REMOVE, &remove(WINDOW + 1))), 0);
    switch(&mut b, 18, 17, true).unwrap();
    assert!(b.sessions.windows[0].returning);
    assert_eq!(exception(&b.call(RELAYOUT, &msg("61", 17, WINDOW))), 0);
    assert_eq!(b.call(FINISH_DRAWING, &msg("64", 17, WINDOW)).drawn, Some(PID));
    let returned = b.sessions.windows[0].app.surface;
    b.windows.latch(returned, display()).unwrap();
    let scene = b.windows.scene();
    let base_win = scene.windows.iter().find(|w| w.layer == returned).unwrap();
    assert!(b.windows.permits_input(base_win));
}

#[test]
fn fullscreen_landscape_overflow_menu_clips_and_returns_cleanly() {
    let app = Recorder::default();
    let mut b = Bench::new(&app);
    b.sessions.processes[0].factor = 1.;
    let _base_channel = b.call(ADD_TO_DISPLAY_AS_USER, &received("54"));
    assert_eq!(exception(&_base_channel), 0);
    assert_eq!(exception(&b.call(RELAYOUT, &received("61"))), 0);
    assert_eq!(b.call(FINISH_DRAWING, &received("64")).drawn, Some(PID));
    let base = b.sessions.windows[0].app.surface;
    b.windows.latch(base, display()).unwrap();
    b.presented = true;

    // Simulate maximizing to 16:10 landscape fullscreen (1080x675).
    let resize_base = |height: i32, seq: i32| {
        let (mut bytes, objects) = received("70");
        let attrs = objects[0] as usize + 28 + 4;
        let tail = bytes.len() - 24;
        for (at, value) in [
            (attrs, 1080i32),
            (attrs + 4, height),
            (attrs + 36, 0x33),
            (tail, 1080),
            (tail + 4, height),
            (tail + 16, seq),
        ] {
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        (bytes, objects)
    };
    assert!(
        b.call(RELAYOUT_ASYNC, &resize_base(675, 3))
            .parcel
            .bytes
            .is_empty()
    );
    assert_eq!(
        b.sessions.windows[0].layout.unwrap().frame,
        whole([1080, 675])
    );

    // Add tall overflow menu (e.g., 22-item Toolbar menu measured at 1512px)
    // anchored at y=125 in a 675px-tall landscape window.
    let _menu_channel = b.call(ADD_TO_DISPLAY_AS_USER, &dropdown("54", WINDOW));
    assert_eq!(exception(&_menu_channel), 0);
    let tall_menu = |y: i32, height: i32| {
        let (mut bytes, objects) = dropdown("61", WINDOW);
        let start = objects[1] as usize - 76;
        bytes[start + 4..start + 8].copy_from_slice(&height.to_le_bytes());
        bytes[start + 12..start + 16].copy_from_slice(&y.to_le_bytes());
        let end = bytes.len() - 24;
        bytes[end + 4..end + 8].copy_from_slice(&height.to_le_bytes());
        (bytes, objects)
    };
    let clipped = b.call(RELAYOUT, &tall_menu(125, 1512));
    assert_eq!(exception(&clipped), 0);
    assert_eq!(
        clipped.parcel.bytes[12..28],
        [539i32, 125, 1054, 675].map(i32::to_le_bytes).concat()
    );
    assert_eq!(b.sessions.windows[1].layout.unwrap().extent, [515, 550]);

    // Negative y pulled upward by PopupWindow.tryFitVertical also clips cleanly
    // into [0, 675] under DISPLAY_CLIP_VERTICAL.
    let pulled_up = b.call(RELAYOUT, &tall_menu(-40, 800));
    assert_eq!(exception(&pulled_up), 0);
    assert_eq!(
        pulled_up.parcel.bytes[12..28],
        [539i32, 0, 1054, 675].map(i32::to_le_bytes).concat()
    );
    assert_eq!(b.sessions.windows[1].layout.unwrap().extent, [515, 675]);

    // Restore y=125 clipped layout and draw so the menu takes focus.
    assert_eq!(exception(&b.call(RELAYOUT, &tall_menu(125, 1512))), 0);
    b.call(FINISH_DRAWING, &modal_request("64"));
    let scene = b.windows.scene();
    let (top, _) = scene.dialog(&scene.windows[1]).unwrap();
    assert!(b.windows.permits_input(top));

    // Exit fullscreen back to portrait (1080x2400) while the menu is still open.
    assert!(
        b.call(RELAYOUT_ASYNC, &resize_base(2400, 4))
            .parcel
            .bytes
            .is_empty()
    );
    let expanded = b.call(RELAYOUT, &tall_menu(125, 1512));
    assert_eq!(exception(&expanded), 0);
    assert_eq!(
        expanded.parcel.bytes[12..28],
        [539i32, 125, 1054, 1637].map(i32::to_le_bytes).concat()
    );
    assert_eq!(b.sessions.windows[1].layout.unwrap().extent, [515, 1512]);

    // Negative controls remain rejected.
    let mut bad = centered_dialog();
    bad.kind = 1002;
    bad.gravity = 0x1080_0033;
    bad.flags = 0x4186_0200;
    bad.width = 515;
    bad.height = 1512;
    bad.x = 539;
    bad.y = 700; // anchor below parent=675
    assert!(
        dialog::geometry(
            &bad,
            display(),
            1.,
            Some(whole([1080, 675])),
            Some([515, 1512])
        )
        .is_none()
    );
    bad.y = 125;
    assert!(
        dialog::geometry(&bad, display(), 1., Some(whole([1080, 675])), Some([0, 100])).is_none()
    );
    bad.x = 50_000;
    assert!(
        dialog::geometry(
            &bad,
            display(),
            1.,
            Some(whole([1080, 675])),
            Some([515, 100])
        )
        .is_none()
    );
    bad.x = 539;
    bad.flags |= 0x2000; // FLAG_SECURE
    assert!(!dialog::supported(&bad));
    bad.flags = 0x4186_0200 | 0x4000; // FLAG_SCALED
    assert!(!dialog::supported(&bad));

    // Dismissing the menu returns focus to the base window.
    assert_eq!(exception(&b.call(REMOVE, &modal_request("80"))), 0);
    assert!(b.windows.permits_input(&b.windows.scene().windows[0]));
}

#[test]
fn inert_application_toast_window_places_with_gravity_without_stealing_focus() {
    let mut attrs = centered_dialog();
    attrs.kind = dialog::TYPE_APPLICATION;
    attrs.width = -2;
    attrs.height = -2;
    attrs.gravity = 0x50; // Gravity.BOTTOM
    attrs.flags = 0x0100_0098; // HARDWARE_ACCELERATED | KEEP_SCREEN_ON | NOT_TOUCHABLE | NOT_FOCUSABLE
    attrs.format = super::TRANSLUCENT;
    attrs.dim_amount = 1.;
    attrs.surface_insets = Rect {
        left: 60,
        top: 60,
        right: 60,
        bottom: 60,
    };

    assert!(dialog::is_inert_app(&attrs));
    assert!(!dialog::is_overlay(&attrs));
    assert!(dialog::supported(&attrs));

    let parent = whole([600, 1334]);
    let preliminary = dialog::geometry(&attrs, display(), 1., Some(parent), None).unwrap();
    assert_eq!(preliminary.dim, 0.);
    assert_eq!(preliminary.overlay, Some([600, 1334]));

    let measured = dialog::geometry(&attrs, display(), 1., Some(parent), Some([300, 80])).unwrap();
    assert_eq!(
        measured.frame,
        Rect {
            left: 150,
            top: 1254,
            right: 450,
            bottom: 1334,
        }
    );
    assert_eq!(measured.buffer_size, [420, 200]);
    assert_eq!(measured.surface_origin, [90, 1194]);
    assert_eq!(measured.overlay, Some([300, 80]));
    assert_eq!(measured.dim, 0.);

    // Negative controls: security, blur, and non-inert off-center TYPE_APPLICATION stay refused.
    for forbidden in [0x2000, 0x4, 0x20, 0x40000] {
        let mut bad = attrs.clone();
        bad.flags |= forbidden;
        assert!(!dialog::supported(&bad));
    }
    let mut focusable = attrs;
    focusable.flags &= !0x10; // drop FLAG_NOT_TOUCHABLE -> no longer inert
    assert!(!dialog::is_inert_app(&focusable));
    assert!(dialog::geometry(&focusable, display(), 1., Some(parent), Some([300, 80])).is_none());
}
