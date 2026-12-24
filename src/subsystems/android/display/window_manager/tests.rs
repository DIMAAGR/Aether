use super::window_session::tests::{counter, display, received as session_request};
use super::*;
const NODE: u64 = 5;
const FIRST_SESSION: u64 = NODE + 1;
use crate::subsystems::android::activity::tests::{CAPTURES, field, hex, masked};
use std::cell::RefCell;

const UID: u32 = 10009;
const PID: u32 = 4242;
const CALLBACK: u32 = 31;
const TYPE_BINDER: u32 = 0x7362_2a85;
const TYPE_HANDLE: u32 = 0x7368_2a85;

#[derive(Default)]
struct Recorder {
    sent: RefCell<Vec<(u32, u32, u32)>>,
    watched: RefCell<Vec<u32>>,
    fail_watch: std::cell::Cell<Option<u32>>,
    forgotten: RefCell<Vec<(u32, bool)>>,
}

impl App for Recorder {
    fn watch(&self, handle: u32) -> io::Result<()> {
        if self.fail_watch.get() == Some(handle) {
            return Err(io::ErrorKind::NotConnected.into());
        }
        self.watched.borrow_mut().push(handle);
        Ok(())
    }

    fn forget(&self, handle: u32, died: bool) -> io::Result<()> {
        self.forgotten.borrow_mut().push((handle, died));
        Ok(())
    }

    fn send(&self, handle: u32, code: u32, parcel: Parcel) -> io::Result<()> {
        if !parcel.offsets.is_empty() {
            self.sent.borrow_mut().push((handle, code, 0));
            return Ok(());
        }
        self.sent.borrow_mut().push((
            handle,
            code,
            u32::from_le_bytes(parcel.bytes.as_slice().try_into().unwrap()),
        ));
        Ok(())
    }
}

fn manager(app: &Recorder) -> WindowManager<'_, Recorder> {
    let mut manager = WindowManager::new(app, NODE, 1.0);
    manager.admit(counter()).unwrap();
    manager
}

struct Captured {
    id: String,
    code: u32,
    bytes: Vec<u8>,
    objects: Vec<u64>,
    reply: (Vec<u8>, Vec<u64>),
}

fn objects(line: &str) -> Vec<u64> {
    match field(line, "objects").unwrap() {
        "-" => Vec::new(),
        list => list.split(',').map(|o| o.parse().unwrap()).collect(),
    }
}

fn conversation() -> Vec<Captured> {
    let lines: Vec<&str> = CAPTURES.lines().filter(|l| !l.starts_with('#')).collect();
    lines
        .iter()
        .filter(|line| {
            field(line, "dir") == Some("request") && field(line, "interface") == Some(DESCRIPTOR)
        })
        .map(|line| {
            let id = field(line, "id").unwrap();
            let reply = lines
                .iter()
                .find(|r| field(r, "dir") == Some("reply") && field(r, "id") == Some(id))
                .map(|r| (hex(field(r, "hex").unwrap()), objects(r)))
                .unwrap();
            Captured {
                id: id.into(),
                code: field(line, "code").unwrap().parse().unwrap(),
                bytes: hex(field(line, "hex").unwrap()),
                objects: objects(line),
                reply,
            }
        })
        .collect()
}

/// The app's callback binder as the broker hands it over.
fn received(bytes: &[u8], objects: &[u64]) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    for &offset in objects {
        let at = offset as usize;
        assert_eq!(
            u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()),
            TYPE_BINDER
        );
        let mut object = Writer::default();
        object
            .i32(TYPE_HANDLE as i32)
            .i32(0)
            .i32(CALLBACK as i32)
            .i32(0)
            .i64(0);
        bytes[at..at + 24].copy_from_slice(&object.bytes);
    }
    bytes
}

fn call<'a>(node: u64, code: u32, pid: u32, parcel: &'a [u8], objects: &'a [u64]) -> Call<'a> {
    Call {
        node,
        pid,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        code,
        uid: UID,
        parcel,
        objects,
    }
}

fn exception(reply: &Parcel) -> i32 {
    i32::from_le_bytes(reply.bytes[..4].try_into().unwrap())
}

#[test]
fn the_captured_answers_are_reproduced() {
    let conversation = conversation();
    let app = Recorder::default();
    let mut manager = manager(&app);
    let mut windows = WindowAuthority::default();
    let mut next = FIRST_SESSION;
    let mut compositor = Compositor {
        presented_base: None,
        windows: &mut windows,
        display: display(),
        next_node: &mut next,
    };
    for captured in &conversation {
        let parcel = received(&captured.bytes, &captured.objects);
        let reply = manager
            .answer(
                &call(NODE, captured.code, PID, &parcel, &captured.objects),
                &mut compositor,
            )
            .parcel;
        let (expected, expected_objects) = &captured.reply;
        assert_eq!(&reply.offsets, expected_objects, "reply to {}", captured.id);
        let shift: Vec<u64> = reply.offsets.iter().map(|o| o + 8).collect();
        assert_eq!(
            masked(&[&[0; 8][..], &reply.bytes].concat(), &shift),
            masked(&[&[0; 8][..], expected].concat(), &shift),
            "reply to {}",
            captured.id
        );
    }
    // The animator scale, the navigation bar and the session.
    assert_eq!(conversation.len(), 3);
    assert_eq!(*app.watched.borrow(), [CALLBACK]);
    assert_eq!(
        manager.sessions,
        [Session {
            node: FIRST_SESSION,
            uid: UID,
            pid: PID,
            callback: CALLBACK
        }]
    );
}

#[test]
fn sessions_belong_to_started_processes_until_they_go() {
    let conversation = conversation();
    let open = conversation
        .iter()
        .find(|c| c.code == OPEN_SESSION)
        .unwrap();
    let parcel = received(&open.bytes, &open.objects);
    let app = Recorder::default();
    let mut manager = manager(&app);
    let mut windows = WindowAuthority::default();
    let mut next = FIRST_SESSION;
    let mut compositor = Compositor {
        presented_base: None,
        windows: &mut windows,
        display: display(),
        next_node: &mut next,
    };

    // A process the composition did not start.
    let reply = manager
        .answer(
            &call(NODE, OPEN_SESSION, PID + 1, &parcel, &open.objects),
            &mut compositor,
        )
        .parcel;
    assert_eq!(exception(&reply), EX_ILLEGAL_STATE);
    assert!(app.watched.borrow().is_empty() && manager.sessions.is_empty());

    assert!(!manager.has_session(UID, PID));
    // Each session is a distinct node with the window interface.
    for _ in 0..2 {
        let reply = manager
            .answer(
                &call(NODE, OPEN_SESSION, PID, &parcel, &open.objects),
                &mut compositor,
            )
            .parcel;
        assert_eq!(exception(&reply), 0);
    }
    assert!(manager.has_session(UID, PID));
    assert!(!manager.has_session(UID + 1, PID));
    assert!(!manager.has_session(UID, PID + 1));
    let nodes: Vec<u64> = manager.sessions.iter().map(|s| s.node).collect();
    assert_eq!(nodes, [FIRST_SESSION, FIRST_SESSION + 1]);
    assert_eq!(manager.reply_flags(FIRST_SESSION, PING), 0);
    assert_eq!(
        manager.reply_flags(FIRST_SESSION, window_session::ADD_TO_DISPLAY_AS_USER),
        0
    );
    assert_eq!(manager.reply_flags(FIRST_SESSION, 5), STATUS_CODE);
    let reply = manager
        .answer(
            &call(FIRST_SESSION, INTERFACE, PID, &[], &[]),
            &mut compositor,
        )
        .parcel;
    let mut reader = Reader::new(&reply.bytes);
    assert_eq!(reader.string().unwrap(), SESSION);

    // Released, the node is gone; when the process dies, all of its sessions.
    assert_eq!(*app.watched.borrow(), [CALLBACK]);
    manager.released(FIRST_SESSION, compositor.windows);
    assert!(app.forgotten.borrow().is_empty());
    assert_eq!(manager.reply_flags(FIRST_SESSION, PING), STATUS_CODE);
    manager.died(u64::from(CALLBACK), compositor.windows);
    assert!(manager.sessions.is_empty());
    manager.died(u64::from(CALLBACK), compositor.windows);
    assert_eq!(*app.forgotten.borrow(), [(CALLBACK, true)]);
    assert!(!manager.has_session(UID, PID));
    // A dead process needs a new admission. Nodes are not reused.
    let reply = manager
        .answer(
            &call(NODE, OPEN_SESSION, PID, &parcel, &open.objects),
            &mut compositor,
        )
        .parcel;
    assert_eq!(exception(&reply), EX_ILLEGAL_STATE);
    manager.admit(counter()).unwrap();
    let reply = manager
        .answer(
            &call(NODE, OPEN_SESSION, PID, &parcel, &open.objects),
            &mut compositor,
        )
        .parcel;
    assert_eq!(exception(&reply), 0);
    assert_eq!(manager.sessions[0].node, FIRST_SESSION + 2);

    manager.released(FIRST_SESSION + 2, compositor.windows);
    manager.released(FIRST_SESSION + 2, compositor.windows);
    assert_eq!(
        *app.forgotten.borrow(),
        [(CALLBACK, true), (CALLBACK, false)]
    );

    // Codes outside the facade are unknown transactions.
    let reply = manager
        .answer(&call(NODE, 5, PID, &parcel, &[]), &mut compositor)
        .parcel;
    assert_eq!(exception(&reply), UNKNOWN_TRANSACTION);
}

#[test]
fn a_live_session_borrows_the_compositor_and_reports_the_first_draw() {
    let conversation = conversation();
    let open = conversation
        .iter()
        .find(|c| c.code == OPEN_SESSION)
        .unwrap();
    let parcel = received(&open.bytes, &open.objects);
    let app = Recorder::default();
    let mut manager = manager(&app);
    let mut windows = WindowAuthority::default();
    let mut next = FIRST_SESSION;
    let mut compositor = Compositor {
        presented_base: None,
        windows: &mut windows,
        display: display(),
        next_node: &mut next,
    };
    assert!(manager.owns(NODE));
    assert!(!manager.owns(FIRST_SESSION));
    let opened = manager.answer(
        &call(NODE, OPEN_SESSION, PID, &parcel, &open.objects),
        &mut compositor,
    );
    assert_eq!(exception(&opened.parcel), 0);
    assert!(manager.owns(FIRST_SESSION));
    // Another compositor client advances the same allocator.
    *compositor.next_node += 1;
    let mut _channel = None;
    for (code, id, pid, drawn) in [
        (2, "54", PID, None),
        (40, "59", 0, None),
        (6, "61", PID, None),
        (10, "64", 0, Some(PID)),
        (10, "64", 0, None),
    ] {
        let (body, objects) = session_request(id);
        let answer = manager.answer(
            &call(FIRST_SESSION, code, pid, &body, &objects),
            &mut compositor,
        );
        if code == 2 {
            _channel = answer.parcel.file.clone();
        }
        assert_eq!(answer.drawn, drawn);
        if pid == 0 {
            assert!(answer.parcel.bytes.is_empty());
        } else {
            assert_eq!(exception(&answer.parcel), 0);
        }
    }
    assert_eq!(*compositor.next_node, FIRST_SESSION + 4);

    // The window has one name, whoever asks and how often. It tells its
    // observers about the focus, and nobody after the window is gone.
    let named = |interface: &str, handle: Option<u32>| {
        let mut body = Writer::default();
        body.interface(interface);
        let at = body.bytes.len() as u64;
        if let Some(handle) = handle {
            body.i32(TYPE_HANDLE as i32)
                .i32(0)
                .i32(handle as i32)
                .i32(0);
            body.i64(0).i32(0);
        }
        (body.bytes, handle.map_or(Vec::new(), |_| vec![at]))
    };
    let ask = |manager: &mut WindowManager<'_, Recorder>,
               compositor: &mut Compositor<'_, '_>,
               node,
               code,
               (body, objects): (Vec<u8>, Vec<u64>)| {
        let answer = manager.answer(&call(node, code, PID, &body, &objects), compositor);
        assert_eq!(exception(&answer.parcel), 0);
        answer.parcel
    };
    // One-way requests about bars and edge gestures have no answer.
    for (code, tail) in [
        (window_session::UPDATE_REQUESTED_VISIBLE_TYPES, &[0][..]),
        (
            window_session::ON_RECTANGLE_ON_SCREEN_REQUESTED,
            &[1, 0, 0, 5, 5][..],
        ),
        (
            window_session::REPORT_SYSTEM_GESTURE_EXCLUSION_CHANGED,
            &[2, 1, 0, 0, 5, 5, 0][..],
        ),
    ] {
        let (mut body, objects) = named(SESSION, Some(9));
        for word in tail {
            body.extend_from_slice(&i32::to_le_bytes(*word));
        }
        let one_way = call(FIRST_SESSION, code, 0, &body, &objects);
        let answer = manager.answer(&one_way, &mut compositor);
        assert!(answer.parcel.bytes.is_empty() && answer.drawn.is_none());
        assert_eq!(manager.reply_flags(FIRST_SESSION, code), 0);
    }
    let id = "android.view.IWindowId";
    let get = window_session::GET_WINDOW_ID;
    let none = ask(
        &mut manager,
        &mut compositor,
        FIRST_SESSION,
        get,
        named(SESSION, Some(77)),
    );
    assert!(none.offsets.is_empty());
    for _ in 0..2 {
        let window = named(SESSION, Some(9));
        let name = ask(&mut manager, &mut compositor, FIRST_SESSION, get, window);
        assert_eq!(name.offsets, [4]);
    }
    assert_eq!(*compositor.next_node, FIRST_SESSION + 5);
    let name = FIRST_SESSION + 4;
    assert!(manager.owns(name));
    let word = |parcel: Parcel| i32::from_le_bytes(parcel.bytes[4..8].try_into().unwrap());
    // The first draw gave it the focus.
    let focused = ask(&mut manager, &mut compositor, name, 3, named(id, None));
    assert_eq!(word(focused), 1);
    for _ in 0..2 {
        ask(&mut manager, &mut compositor, name, 1, named(id, Some(50)));
    }
    assert_eq!(app.watched.borrow().iter().filter(|h| **h == 50).count(), 1);
    app.sent.borrow_mut().clear();
    for focus in [false, true] {
        let window = manager.shown_connections().next().unwrap();
        window.focus(focus).unwrap();
        let focused = ask(&mut manager, &mut compositor, name, 3, named(id, None));
        assert_eq!(word(focused), i32::from(focus));
        manager.report_focus();
    }
    assert_eq!(*app.sent.borrow(), [(50, 2, 0), (50, 1, 0)]);
    ask(&mut manager, &mut compositor, name, 2, named(id, Some(50)));
    assert_eq!(app.forgotten.take(), [(50, false)]);
    assert_eq!(compositor.windows.scene().windows.len(), 1);
    manager.died(u64::from(CALLBACK), compositor.windows);
    assert!(compositor.windows.scene().windows.is_empty());
    assert!(!manager.owns(FIRST_SESSION) && !manager.owns(name));
    assert_eq!(
        manager.reply_flags(FIRST_SESSION, window_session::RELAYOUT),
        STATUS_CODE
    );
    assert_eq!(*app.forgotten.borrow(), [(9, false), (CALLBACK, true)]);
}

#[test]
fn withdrawing_the_display_releases_shared_callbacks_and_the_remote_token_once() {
    let app = Recorder::default();
    let mut manager = WindowManager::new(&app, NODE, 1.);
    let start = crate::android::activity::authority::captured_start();
    let mut process = Process::from_start(&start, display()).unwrap();
    process.activity_token = crate::android::binder::wire::Binder::Handle(17);
    manager.admit(process).unwrap();
    let mut windows = WindowAuthority::default();
    let mut next = FIRST_SESSION;
    let conversation = conversation();
    let open = conversation
        .iter()
        .find(|c| c.code == OPEN_SESSION)
        .unwrap();
    let parcel = received(&open.bytes, &open.objects);
    let request = call(NODE, OPEN_SESSION, PID, &parcel, &open.objects);
    let mut compositor = Compositor {
        presented_base: None,
        windows: &mut windows,
        display: display(),
        next_node: &mut next,
    };
    for _ in 0..2 {
        assert_eq!(
            exception(&manager.answer(&request, &mut compositor).parcel),
            0
        );
    }
    manager.revoke(compositor.windows);
    manager.revoke(compositor.windows);
    assert!(!manager.owns(FIRST_SESSION));
    assert!(!manager.owns(FIRST_SESSION + 1));
    assert_eq!(*app.forgotten.borrow(), [(17, false), (CALLBACK, false)]);
    assert_eq!(
        exception(&manager.answer(&request, &mut compositor).parcel),
        EX_ILLEGAL_STATE
    );
}

#[test]
fn only_the_admitted_window_projection_resolves_the_effective_scale() {
    use crate::android::{
        activity::authority::captured_start, settings::core_settings::with_animator_scale,
        visual_fixture::VisualFixture,
    };
    for (raw, disabled, expected) in [
        ("-2", false, 0.0f32),
        ("-0", false, 0.),
        ("0.25", false, 0.25),
        ("21", false, 20.),
        ("1", true, 0.),
        ("NaN", true, 0.),
    ] {
        let mut start = captured_start();
        start.bind.services.retain(|(name, _)| name != "window");
        start.settings.as_mut().unwrap().1 = with_animator_scale(raw);
        let mut grant = crate::display::private_display(display()).unwrap();
        let app = VisualFixture::Counter.app();
        if raw == "NaN" {
            assert!(start.prepare_windows(app, &mut grant, false).is_err());
            assert!(grant.windows.is_none());
        }
        start.prepare_windows(app, &mut grant, disabled).unwrap();
        assert_eq!(
            grant
                .windows
                .as_ref()
                .unwrap()
                .plan
                .try_recv()
                .unwrap()
                .animator_scale
                .to_bits(),
            expected.to_bits()
        );
    }
}

#[test]
fn the_window_offer_requires_the_admitted_publisher_and_a_translated_token() {
    let app = Recorder::default();
    let start = crate::android::activity::authority::captured_start();
    let mut w = Writer::default();
    let mut offsets = Vec::new();
    w.interface(OFFER_DESCRIPTOR).handle(&mut offsets, 17);
    let publisher = std::process::id();
    assert!(HostedWindows::prepare(&start, display(), f32::NAN).is_err());
    let mut pending = Some(Box::new(
        HostedWindows::prepare(&start, display(), 1.).unwrap(),
    ));
    drop(start);
    let mut request = call(1, OFFER_WINDOW, publisher, &w.bytes, &offsets);
    let mut offer =
        |request: &Call<'_>| WindowManager::offer(&app, NODE, request, &mut pending, display());
    assert!(offer(&request).is_err());
    request.uid = 1000;
    assert!(offer(&request).is_err());
    request.security_context = b"u:r:system_server:s0\0";
    for pid in [0, publisher + 1] {
        request.pid = pid;
        assert!(offer(&request).is_err());
    }
    request.pid = publisher;
    request.objects = &[];
    assert!(offer(&request).is_err());
    request.objects = &offsets;
    assert!(app.watched.borrow().is_empty());
    let (mut manager, reply) = offer(&request).unwrap();
    let mut read = Reader::with_objects(&reply.bytes, &reply.offsets);
    assert_eq!(read.i32().unwrap(), 0);
    assert_eq!(read.nullable_local_binder().unwrap(), Some(NODE));
    assert!(read.is_empty());
    assert!(offer(&request).is_err());
    assert_eq!(*app.watched.borrow(), [17]);

    let mut windows = WindowAuthority::default();
    let mut next = FIRST_SESSION;
    let mut compositor = Compositor {
        presented_base: None,
        windows: &mut windows,
        display: display(),
        next_node: &mut next,
    };
    let mut change = Writer::default();
    let mut objects = Vec::new();
    change.interface(OFFER_DESCRIPTOR).handle(&mut objects, 17);
    change.handle(&mut objects, 18);
    assert!(manager.windows.replace_activity(17, 17).is_err());
    assert!(manager.windows.replace_activity(16, 18).is_err());
    let transfer = Call {
        node: NODE,
        code: REPLACE_ACTIVITY,
        parcel: &change.bytes,
        objects: &objects,
        ..request
    };
    let mut status = |call: &Call<'_>| exception(&manager.answer(call, &mut compositor).parcel);
    for bad in [
        Call {
            pid: publisher + 1,
            ..transfer
        },
        Call {
            uid: UID,
            ..transfer
        },
        Call {
            security_context: b"u:r:untrusted_app:s0\0",
            ..transfer
        },
        Call {
            objects: &[],
            ..transfer
        },
    ] {
        assert_ne!(status(&bad), 0);
    }
    for code in [PUSH_ACTIVITY, POP_ACTIVITY] {
        assert_eq!(
            status(&Call {
                code,
                pid: publisher + 1,
                ..transfer
            }),
            EX_SECURITY
        );
        assert_eq!(status(&Call { code, ..transfer }), EX_ILLEGAL_STATE);
    }
    app.fail_watch.set(Some(18));
    assert_eq!(status(&transfer), EX_ILLEGAL_STATE);
    assert!(app.forgotten.borrow().is_empty());
    app.fail_watch.set(None);
    assert_eq!(status(&transfer), 0);
    assert_eq!(status(&transfer), EX_SECURITY);
    assert_eq!(*app.watched.borrow(), [17, 18]);
    assert_eq!(*app.forgotten.borrow(), [(17, false)]);
    assert!(!manager.windows.owns_handle(17));
    assert!(manager.windows.owns_handle(18));
}

#[test]
fn the_first_draw_goes_to_the_retained_activity_handle_once() {
    let app = Recorder::default();
    let mut manager = WindowManager::new(&app, NODE, 1.);
    let start = crate::android::activity::authority::captured_start();
    let mut process = Process::from_start(&start, display()).unwrap();
    process.activity_token = crate::android::binder::wire::Binder::Handle(17);
    manager.admit(process).unwrap();
    let mut windows = WindowAuthority::default();
    let mut next = FIRST_SESSION;
    let mut compositor = Compositor {
        presented_base: None,
        windows: &mut windows,
        display: display(),
        next_node: &mut next,
    };
    let conversation = conversation();
    let open = conversation
        .iter()
        .find(|c| c.code == OPEN_SESSION)
        .unwrap();
    let parcel = received(&open.bytes, &open.objects);
    let request = call(NODE, OPEN_SESSION, PID, &parcel, &open.objects);
    assert_eq!(
        exception(&manager.answer(&request, &mut compositor).parcel),
        0
    );
    let mut _channel = None;
    for (code, id, pid) in [(2, "54", PID), (6, "61", PID), (10, "64", 0), (10, "64", 0)] {
        let (body, objects) = window_session::tests::translated(id, Some(17));
        let answer = manager.answer(
            &call(FIRST_SESSION, code, pid, &body, &objects),
            &mut compositor,
        );
        if code == 2 {
            _channel = answer.parcel.file.clone();
        }
    }
    assert_eq!(
        manager.windows.replace_activity(17, 18).unwrap_err().kind(),
        io::ErrorKind::ResourceBusy
    );
    assert_eq!(
        *app.sent.borrow(),
        [(17, crate::android::activity::authority::WINDOW_DRAWN, PID)]
    );
}

#[test]
fn touch_mode_requests_are_scoped_and_read_to_completion() {
    let app = Recorder::default();
    let mut manager = manager(&app);
    let mut windows = WindowAuthority::default();
    let mut next = FIRST_SESSION;
    let mut compositor = Compositor {
        presented_base: None,
        windows: &mut windows,
        display: display(),
        next_node: &mut next,
    };
    for (code, pid, args, expected) in [
        (SET_IN_TOUCH_MODE, PID, &[0, 0][..], 0),
        (SET_IN_TOUCH_MODE, PID, &[0], EX_BAD_PARCELABLE),
        (SET_IN_TOUCH_MODE, PID, &[0, 0, 1], EX_BAD_PARCELABLE),
        (SET_IN_TOUCH_MODE, PID + 1, &[0, 0], EX_SECURITY),
        (IS_IN_TOUCH_MODE, PID, &[1], EX_UNSUPPORTED_OPERATION),
        (IS_IN_TOUCH_MODE, PID, &[0], 0),
    ] {
        let mut request = Writer::default();
        request.interface(DESCRIPTOR);
        for arg in args {
            request.i32(*arg);
        }
        let reply = manager
            .answer(&call(NODE, code, pid, &request.bytes, &[]), &mut compositor)
            .parcel;
        assert_eq!(exception(&reply), expected);
        if expected == 0 && code == IS_IN_TOUCH_MODE {
            assert_eq!(reply.bytes[4..], 1i32.to_le_bytes());
        }
    }
}
