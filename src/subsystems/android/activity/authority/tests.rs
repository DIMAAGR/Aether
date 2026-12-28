use super::*;
use crate::subsystems::android::activity::{bind, tests::masked};
use crate::subsystems::android::binder::SharedRegion;
use std::cell::{Cell, RefCell};

const CAPTURES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/quickcore/r1-counter-captures-g9.txt"
));
const UID: u32 = 10009;
const PID: u32 = 4242;
const THREAD: u32 = 9;
const TYPE_BINDER: u32 = 0x7362_2a85;
const TYPE_HANDLE: u32 = 0x7368_2a85;

/// Node, locales, global and activity sequences, and whether it relaunches.
type LanguageChange = (u64, String, i32, i32);

#[derive(Default)]
struct Recorder {
    transfers: RefCell<Vec<(WindowChange, u64, u64)>>,
    languages: RefCell<Vec<LanguageChange>>,
    sizes: RefCell<Vec<(u64, [i32; 2], i32)>>,
    reject_change: bool,
    /// The first Activity already added a window.
    windowed: bool,
    /// The window has a frame on its way to the screen.
    drawing: Cell<bool>,
    /// More than the first Activity may be replaced.
    chained: bool,
    forgotten: RefCell<Vec<(u32, bool)>>,
    fail_code: Option<u32>,
    watched: RefCell<Vec<u32>>,
    sent: RefCell<Vec<(u32, u32, Parcel)>>,
}

impl App for Recorder {
    fn change_activity(
        &self,
        change: WindowChange,
        _window: Option<&HeldHandle<'_>>,
        old: u64,
        new: u64,
    ) -> io::Result<()> {
        self.transfers.borrow_mut().push((change, old, new));
        if self.reject_change {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if self.windowed && change == WindowChange::Replace
            || self.drawing.get() && change == WindowChange::Push
        {
            return Err(io::ErrorKind::ResourceBusy.into());
        }
        if change == WindowChange::Replace && !self.chained {
            assert_eq!((old, new), (ACTIVITY_TOKEN, handoff::NEXT));
        }
        Ok(())
    }

    fn change_language(
        &self,
        _window: Option<&HeldHandle<'_>>,
        activity: u64,
        global: &Configuration,
        sequence: i32,
    ) -> io::Result<()> {
        self.languages
            .borrow_mut()
            .push((activity, global.locales.clone(), global.seq, sequence));
        Ok(())
    }

    fn change_size(
        &self,
        _window: Option<&HeldHandle<'_>>,
        activity: u64,
        size: [i32; 2],
        sequence: i32,
        _half: bool,
    ) -> io::Result<()> {
        self.sizes.borrow_mut().push((activity, size, sequence));
        Ok(())
    }

    fn watch(&self, handle: u32) -> io::Result<()> {
        self.watched.borrow_mut().push(handle);
        Ok(())
    }

    fn forget(&self, handle: u32, died: bool) -> io::Result<()> {
        self.forgotten.borrow_mut().push((handle, died));
        Ok(())
    }

    fn send(&self, handle: u32, code: u32, parcel: Parcel) -> io::Result<()> {
        if self.fail_code == Some(code) {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        self.sent.borrow_mut().push((handle, code, parcel));
        Ok(())
    }
}

struct Captured {
    id: u32,
    to_app: bool,
    interface: String,
    code: u32,
    bytes: Vec<u8>,
    objects: Vec<u64>,
    reply: Option<(Vec<u8>, Vec<u64>)>,
}

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split(' ')
        .find_map(|part| part.strip_prefix(key)?.strip_prefix('='))
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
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
        .filter(|line| field(line, "dir") == Some("request"))
        .map(|line| {
            let id = field(line, "id").unwrap();
            let reply = lines
                .iter()
                .find(|r| field(r, "dir") == Some("reply") && field(r, "id") == Some(id))
                .map(|r| (hex(field(r, "hex").unwrap()), objects(r)));
            Captured {
                id: id.parse().unwrap(),
                to_app: field(line, "target") == Some("dev.aether.probes.counter"),
                interface: field(line, "interface").unwrap().into(),
                code: field(line, "code").unwrap().parse().unwrap(),
                bytes: hex(field(line, "hex").unwrap()),
                objects: objects(line),
                reply,
            }
        })
        .collect()
}

/// The request as the broker hands it over: the app's own binders become
/// handles, and handles to this authority's nodes become its binders.
fn received(bytes: &[u8], objects: &[u64]) -> Vec<u8> {
    received_for(bytes, objects, ACTIVITY_TOKEN)
}

fn received_for(bytes: &[u8], objects: &[u64], activity: u64) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    for &offset in objects {
        let at = offset as usize;
        let kind = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let mut object = Writer::default();
        match kind {
            TYPE_BINDER => {
                object
                    .i32(TYPE_HANDLE as i32)
                    .i32(0)
                    .i32(THREAD as i32)
                    .i32(0)
                    .i64(0);
            }
            TYPE_HANDLE => {
                object
                    .i32(TYPE_BINDER as i32)
                    .i32(0)
                    .i64(activity as i64)
                    .i64(activity as i64);
            }
            other => panic!("object type {other:#x}"),
        }
        bytes[at..at + 24].copy_from_slice(&object.bytes);
    }
    bytes
}

fn node(interface: &str) -> Option<u64> {
    match interface {
        ACTIVITY_MANAGER => Some(ACTIVITY_MANAGER_NODE),
        ACTIVITY_TASK_MANAGER => Some(ACTIVITY_TASK_MANAGER_NODE),
        CLIENT_CONTROLLER => Some(CONTROLLER_NODE),
        _ => None,
    }
}

pub(crate) fn captured_start() -> Start {
    start(&conversation())
}

fn start(conversation: &[Captured]) -> Start {
    let mut start = start_without_font_map(conversation);
    start.font_map = Some((
        Arc::new(
            crate::platforms::memory::file::shared_memory(16384, true)
                .unwrap()
                .1
                .unwrap(),
        ),
        4096,
    ));
    start
}

fn start_without_font_map(conversation: &[Captured]) -> Start {
    let to_app = |code| {
        conversation
            .iter()
            .find(|c| c.to_app && c.interface == bind::DESCRIPTOR && c.code == code)
            .unwrap()
    };
    let bind = bind::tests::read(&to_app(bind::BIND_APPLICATION).bytes);
    let items =
        transaction::read_schedule(&to_app(transaction::SCHEDULE_TRANSACTION).bytes).unwrap();
    let Item::Launch(launch) = &items[0] else {
        panic!("launch first");
    };
    let provider = conversation
        .iter()
        .find(|c| c.interface == ACTIVITY_MANAGER && c.code == GET_CONTENT_PROVIDER)
        .and_then(|c| c.reply.as_ref())
        .unwrap();
    let mut reader = Reader::new(&provider.0);
    assert_eq!([reader.i32().unwrap(), reader.i32().unwrap()], [0, 1]);
    let info = ProviderInfo::read_from(&mut reader).unwrap();
    let mut permissions = Permissions::default();
    let manifest = crate::android::package::inspection_for_tests::counter();
    permissions
        .install(UID, &manifest, None, || panic!("no splits for Counter"))
        .unwrap();
    Start {
        documents: Documents::default(),
        profile: Some(Default::default()),
        packages: Some(crate::android::package::authority::captured_packages()),
        permissions,
        display: None,
        actions: None,
        languages: None,
        user_choices: UserChoices::default(),
        shared_storage: None,
        open_storage: None,
        spawn: None,
        wake: None,
        others: None,
        background: false,
        later_actions: None,
        pages: None,
        compositor_registered: None,
        settings: Some((info, crate::android::settings::captured_provider())),
        uid: UID,
        pid: PID,
        start_seq: 11,
        bind,
        font_map: None,
        launch: (**launch).clone(),
    }
}

#[test]
fn a_reserved_display_needs_no_worker_until_the_activity_offer() {
    use crate::android::{display::DisplayConfiguration, visual_fixture::VisualFixture};
    use std::sync::mpsc::TryRecvError;
    let app = VisualFixture::Counter.app();
    for fault in ["ok", "other", "revoked", "lost"] {
        let screen = DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let mut display = crate::display::private_display(screen).unwrap();
        let owner = if fault == "other" {
            VisualFixture::Input.app()
        } else {
            app
        };
        let reservation = WindowReservation::reserve(owner, &mut display).unwrap();
        assert!(WindowReservation::reserve(app, &mut display).is_err());
        let publication = display.windows.take().unwrap();
        assert!(matches!(
            publication.plan.try_recv(),
            Err(TryRecvError::Empty)
        ));
        publication.registered.send(()).unwrap();
        let mut start = captured_start();
        start.bind.services.retain(|(name, _)| name != "window");
        if fault == "revoked" {
            display.revocation().revoke();
        }
        if fault == "lost" {
            drop(publication);
            assert_eq!(
                start.bind_windows(reservation, false).unwrap_err().kind(),
                io::ErrorKind::BrokenPipe
            );
            continue;
        }
        let bound = start.bind_windows(reservation, false);
        if fault == "ok" {
            bound.unwrap();
            start.wait_for_compositor(Duration::ZERO).unwrap();
            assert!(publication.plan.try_recv().is_ok());
        } else {
            assert!(bound.is_err());
            assert!(start.compositor_registered.is_none());
        }
        assert!(matches!(
            publication.plan.try_recv(),
            Err(TryRecvError::Disconnected)
        ));
    }
}

#[test]
fn display_loss_before_attach_cancels_the_activity_wait() {
    use crate::android::{display::DisplayConfiguration, visual_fixture::VisualFixture};
    let screen = DisplayConfiguration::new(1080, 2400, 420).unwrap();
    for explicit in [false, true] {
        let mut start = captured_start();
        start.bind.services.clear();
        let mut display = crate::display::private_display(screen).unwrap();
        start
            .prepare_windows(VisualFixture::Counter.app(), &mut display, false)
            .unwrap();
        let recorder = Recorder::default();
        let mut owner = ActivityAuthority::new(&recorder, start);
        let _finish = owner.arm_finish(Duration::from_secs(1)).unwrap();
        assert!(matches!(
            owner.event_source().unwrap(),
            Some(HostEvent::Activity { deadline: None, .. })
        ));
        if explicit {
            display.revocation().revoke();
        } else {
            drop(display);
        }
        assert!(matches!(owner.event_source(),Err(e) if e.kind()==io::ErrorKind::NotConnected));
        assert!(owner.drained().is_err());
    }
}

#[test]
fn only_window_publication_consumes_the_compositor_registration() {
    use crate::android::{display::DisplayConfiguration, visual_fixture::VisualFixture};
    let prepare = || {
        let mut start = captured_start();
        start.bind.services.retain(|(name, _)| name != "window");
        let screen = DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let mut display = crate::display::private_display(screen).unwrap();
        start
            .prepare_windows(VisualFixture::Counter.app(), &mut display, false)
            .unwrap();
        (start, display.windows.take().unwrap())
    };
    let (mut start, publication) = prepare();
    publication.registered.send(()).unwrap();
    start.wait_for_compositor(Duration::ZERO).unwrap();
    assert_eq!(
        start
            .wait_for_compositor(Duration::ZERO)
            .unwrap_err()
            .kind(),
        io::ErrorKind::NotConnected
    );
    let (mut start, publication) = prepare();
    drop(publication);
    assert_eq!(
        start
            .wait_for_compositor(Duration::ZERO)
            .unwrap_err()
            .kind(),
        io::ErrorKind::BrokenPipe
    );
    let (mut start, publication) = prepare();
    assert_eq!(
        start
            .wait_for_compositor(Duration::ZERO)
            .unwrap_err()
            .kind(),
        io::ErrorKind::TimedOut
    );
    assert!(publication.registered.send(()).is_err());
}

#[test]
fn visual_start_uses_the_workers_preinstalled_fonts_without_a_reference_fd() {
    use crate::android::visual_fixture::VisualFixture;
    let app = VisualFixture::Counter.app();
    let trace = conversation();
    let prepare = |pid, sequence, change: fn(&mut Start)| {
        let mut plan = start(&trace);
        plan.bind.services.clear();
        change(&mut plan);
        Start::visual(
            app,
            pid,
            sequence,
            plan.bind,
            plan.launch,
            plan.settings.unwrap(),
            plan.permissions,
        )
    };
    assert!(prepare(0, 11, |_| {}).is_err());
    assert!(prepare(PID, 0, |_| {}).is_err());
    assert!(prepare(PID, u64::MAX, |_| {}).is_err());
    assert!(
        prepare(PID, 11, |s| s
            .bind
            .services
            .push(("window".into(), Binder::Handle(7))))
        .is_err()
    );
    assert!(prepare(PID, 11, |s| s.bind.info.target_sdk_version += 1).is_err());
    assert!(
        prepare(PID, 11, |s| {
            s.launch.info.component.item.name = Some("other".into());
            s.launch.intent.component.as_mut().unwrap().1 = "other".into();
        })
        .is_err()
    );
    assert!(prepare(PID, 11, |s| s.settings.as_mut().unwrap().0.authority = None).is_err());

    assert!(prepare(PID, 11, |s| s.permissions = Permissions::default()).is_err());
    let plan = prepare(PID, 11, |_| {}).unwrap();
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, plan);
    let attach = trace
        .iter()
        .find(|c| c.interface == ACTIVITY_MANAGER && c.code == ATTACH_APPLICATION)
        .unwrap();
    let reply = owner.answer(&Call {
        node: ACTIVITY_MANAGER_NODE,
        pid: PID,
        uid: UID,
        security_context: b"",
        code: ATTACH_APPLICATION,
        parcel: &received(&attach.bytes, &attach.objects),
        objects: &attach.objects,
    });
    assert_eq!(&reply.bytes[..4], &[0; 4]);
    assert_eq!(owner.state, State::Attached);
    let sent = recorder.sent.borrow();
    let (handle, code, parcel) = &sent[0];
    assert_eq!((*handle, *code), (THREAD, bind::BIND_APPLICATION));
    assert!(parcel.file.is_none() && parcel.region.is_none());
    assert!(parcel.offsets.is_empty());
    assert_eq!(
        &parcel.bytes[parcel.bytes.len() - 20..parcel.bytes.len() - 16],
        &[0; 4]
    );
}

#[test]
fn the_captured_conversation_is_reproduced() {
    let conversation = conversation();
    let app = Recorder::default();
    let mut plan = start(&conversation);
    let manifest = crate::android::package::inspection_for_tests::counter();
    let layout = crate::android::display::DisplayConfiguration::new(1080, 2400, 420)
        .unwrap()
        .fullscreen(plan.bind.config.clone(), plan.launch.override_config.seq)
        .unwrap();
    let window = layout.window_info();
    plan.launch = initial_launch(
        &manifest,
        &plan.bind,
        plan.launch.ident,
        false,
        true,
        layout.activity,
        window,
    )
    .unwrap();
    let mut authority = ActivityAuthority::new(&app, plan);
    let mut finish = authority.arm_finish(Duration::from_secs(15)).unwrap();
    assert!(matches!(
        authority.event_source().unwrap(),
        Some(HostEvent::Readable(_))
    ));
    let mut answered = 0;
    for captured in &conversation {
        if captured.to_app {
            // The session end, as the supervisor would signal it, comes just
            // before the reference paused the activity.
            if captured.code == transaction::SCHEDULE_TRANSACTION
                && transaction::read_schedule(&captured.bytes).unwrap().len() == 2
                && answered > 0
                && matches!(
                    transaction::read_schedule(&captured.bytes).unwrap()[1],
                    Item::Pause { .. }
                )
            {
                assert!(finish.request(PID + 1).is_err());
                finish.request(PID).unwrap();
                assert!(finish.request(PID).is_err());
                assert!(matches!(
                    authority.event_source().unwrap(),
                    Some(HostEvent::DisconnectUntil(_, _))
                ));
            }
            // The first draw, as the session authority will report it.
            if captured.code == SCHEDULE_ENTER_ANIMATION_COMPLETE {
                let before = app.sent.borrow().len();
                let mut draw = Call {
                    node: ACTIVITY_TOKEN,
                    code: WINDOW_DRAWN,
                    uid: UID,
                    pid: 0,
                    security_context: b"u:r:surfaceflinger:s0\0",
                    parcel: &PID.to_le_bytes(),
                    objects: &[],
                };
                authority.oneway(&draw);
                draw.uid = 1000;
                draw.security_context = b"u:r:system_server:s0\0";
                authority.oneway(&draw);
                draw.security_context = b"u:r:surfaceflinger:s0\0";
                draw.pid = PID;
                authority.oneway(&draw);
                draw.pid = 0;
                draw.parcel = &[];
                authority.oneway(&draw);
                let wrong = (PID + 1).to_le_bytes();
                draw.parcel = &wrong;
                authority.oneway(&draw);
                assert_eq!(app.sent.borrow().len(), before);
                let expected = PID.to_le_bytes();
                draw.parcel = &expected;
                authority.oneway(&draw);
            }
            continue;
        }
        let Some(node) = node(&captured.interface) else {
            continue;
        };
        let parcel = received(&captured.bytes, &captured.objects);
        let call = Call {
            node,
            pid: if captured.reply.is_some() { PID } else { 0 },
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            code: captured.code,
            uid: UID,
            parcel: &parcel,
            objects: &captured.objects,
        };
        match &captured.reply {
            None => authority.oneway(&call),
            Some((expected, expected_objects)) => {
                let reply = authority.answer(&call);
                if node == ACTIVITY_MANAGER_NODE && captured.code == GET_CONTENT_PROVIDER {
                    let mut reader = Reader::with_objects(&reply.bytes, &reply.offsets);
                    assert_eq!([reader.i32().unwrap(), reader.i32().unwrap()], [0, 1]);
                    ProviderInfo::read_from(&mut reader).unwrap();
                    assert_eq!(reader.nullable_local_binder().unwrap(), Some(SETTINGS_NODE));
                    assert_eq!(
                        reader.nullable_local_binder().unwrap(),
                        Some(CONNECTION_NODE)
                    );
                }
                assert_eq!(&reply.offsets, expected_objects, "reply to {}", captured.id);
                assert_eq!(
                    masked(
                        &[&[0; 8][..], &reply.bytes].concat(),
                        &shift(&reply.offsets)
                    ),
                    masked(&[&[0; 8][..], expected].concat(), &shift(expected_objects)),
                    "reply to {}",
                    captured.id
                );
                answered += 1;
            }
        }
    }
    assert_eq!(answered, 13);
    assert_eq!(authority.state, State::Destroyed);
    assert!(!authority.active());
    assert!(authority.start.font_map.is_none());
    let drained = authority.drained().unwrap();
    assert!(drained.matches(PID, 11));
    assert!(!drained.matches(PID + 1, 11));
    assert!(!drained.matches(PID, 12));
    assert_eq!(*app.forgotten.borrow(), [(THREAD, false)]);
    assert_eq!(*app.watched.borrow(), [THREAD]);
    let expected: Vec<_> = conversation
        .iter()
        .filter(|c| c.to_app && c.interface == bind::DESCRIPTOR)
        .collect();
    let sent = app.sent.borrow();
    assert_eq!(sent.len(), expected.len());
    for ((handle, code, parcel), captured) in sent.iter().zip(expected) {
        assert_eq!((*handle, *code), (THREAD, captured.code), "{}", captured.id);
        assert_eq!(parcel.offsets, captured.objects, "{}", captured.id);
        assert_eq!(
            masked(&parcel.bytes, &parcel.offsets),
            masked(&captured.bytes, &captured.objects),
            "{}",
            captured.id
        );
    }
    assert!(matches!(sent[0].2.region, Some(SharedRegion::Fonts(4096))));
}

/// Reply objects shifted past the eight masked header bytes.
fn shift(offsets: &[u64]) -> Vec<u64> {
    offsets.iter().map(|o| o + 8).collect()
}

#[test]
fn permission_lookup_distinguishes_the_binder_caller_from_the_target() {
    use crate::android::{
        package::permission_decl::test_manifest,
        permissions::{PERMISSION_DENIED, PERMISSION_GRANTED},
    };
    let app = Recorder::default();
    let mut plan = captured_start();
    let name = "dev.app.NORMAL";
    let manifest = test_manifest(&plan.bind.package_name, 35, &[name], &[(name, 0)]);
    let mut permissions = Permissions::default();
    permissions
        .install(UID, &manifest, None, || Ok(vec![]))
        .unwrap();
    plan.permissions = permissions;
    let mut owner = ActivityAuthority::new(&app, plan);
    let mut check = |caller, permission: Option<&str>, target, device| {
        let mut request = Writer::default();
        request.interface(ACTIVITY_MANAGER);
        if let Some(name) = permission {
            request.string(name);
        } else {
            request.i32(-1);
        }
        request.i32(PID as i32).i32(target).i32(device);
        let reply = owner.answer(&Call {
            node: ACTIVITY_MANAGER_NODE,
            code: CHECK_PERMISSION_FOR_DEVICE,
            pid: PID,
            uid: caller,
            security_context: b"",
            parcel: &request.bytes,
            objects: &[],
        });
        assert!(reply.offsets.is_empty());
        let mut reader = Reader::new(&reply.bytes);
        match reader.i32().unwrap() {
            0 => Ok(reader.i32().unwrap()),
            error => {
                assert_eq!(
                    reader.string().unwrap(),
                    "permission check outside the admitted profile"
                );
                Err(error)
            }
        }
    };
    let target = UID as i32;
    assert_eq!(check(UID, Some(name), target, 0), Ok(PERMISSION_GRANTED));
    assert_eq!(
        check(UID, Some("unknown"), target, 0),
        Ok(PERMISSION_DENIED)
    );
    assert_eq!(check(UID, None, 1000, 0), Ok(PERMISSION_DENIED));
    assert_eq!(
        check(UID + 1, Some(name), target, 0),
        Err(EX_UNSUPPORTED_OPERATION)
    );
    assert_eq!(
        check(UID, Some(name), target + 1, 0),
        Err(EX_UNSUPPORTED_OPERATION)
    );
    assert_eq!(
        check(UID, Some(name), target, 1),
        Err(EX_UNSUPPORTED_OPERATION)
    );
    assert_eq!(owner.state, State::Starting);
    assert!(app.sent.borrow().is_empty());
}

#[test]
fn calls_from_elsewhere_or_out_of_order_are_refused() {
    let conversation = conversation();
    let app = Recorder::default();
    let mut authority = ActivityAuthority::new(&app, start(&conversation));
    let attach = conversation
        .iter()
        .find(|c| c.interface == ACTIVITY_MANAGER && c.code == ATTACH_APPLICATION)
        .unwrap();
    let finish_attach = conversation
        .iter()
        .find(|c| c.interface == ACTIVITY_MANAGER && c.code == FINISH_ATTACH_APPLICATION)
        .unwrap();
    let status = |reply: Parcel| i32::from_le_bytes(reply.bytes[..4].try_into().unwrap());
    let parcel = received(&attach.bytes, &attach.objects);
    let mut answer = |uid: u32, code: u32, parcel: &[u8], objects: &[u64]| {
        authority.answer(&Call {
            node: ACTIVITY_MANAGER_NODE,
            pid: PID,
            security_context: b"",
            code,
            uid,
            parcel,
            objects,
        })
    };
    // Another app, then finishing before attaching.
    assert_eq!(
        status(answer(
            UID + 1,
            ATTACH_APPLICATION,
            &parcel,
            &attach.objects
        )),
        EX_SECURITY
    );
    assert_eq!(
        status(answer(
            UID,
            FINISH_ATTACH_APPLICATION,
            &finish_attach.bytes,
            &[]
        )),
        EX_ILLEGAL_STATE
    );
    assert_eq!(
        status(answer(UID, ATTACH_APPLICATION, &parcel, &attach.objects)),
        0
    );
    assert_eq!(
        status(answer(UID, ATTACH_APPLICATION, &parcel, &attach.objects)),
        EX_ILLEGAL_STATE
    );
    assert_eq!(status(answer(UID, 99, &[], &[])), UNKNOWN_TRANSACTION);
    assert_eq!(app.sent.borrow().len(), 2);
}

#[test]
fn an_unavailable_legacy_serial_is_refused_before_watching_the_app() {
    let conversation = conversation();
    let mut plan = start(&conversation);
    plan.bind.info.target_sdk_version = 27;
    refused_before_watch(&conversation, plan, EX_UNSUPPORTED_OPERATION);
}

#[test]
fn the_ordinary_service_cache_is_bound_to_one_user_app() {
    let conversation = conversation();
    let mut plan = start(&conversation);
    plan.bind.info.uid += 1;
    refused_before_watch(&conversation, plan, EX_SECURITY);
    let mut plan = start(&conversation);
    plan.bind.package_name.push_str(".other");
    refused_before_watch(&conversation, plan, EX_SECURITY);
    for uid in [1000, 20000, 99000, 110009] {
        let mut plan = start(&conversation);
        plan.uid = uid;
        plan.bind.info.uid = uid as i32;
        refused_before_watch(&conversation, plan, EX_SECURITY);
    }
}

fn refused_before_watch(conversation: &[Captured], plan: Start, expected: i32) {
    let uid = plan.uid;
    let app = Recorder::default();
    let mut authority = ActivityAuthority::new(&app, plan);
    let attach = conversation
        .iter()
        .find(|c| c.interface == ACTIVITY_MANAGER && c.code == ATTACH_APPLICATION)
        .unwrap();
    let reply = authority.answer(&Call {
        node: ACTIVITY_MANAGER_NODE,
        pid: PID,
        security_context: b"",
        code: ATTACH_APPLICATION,
        uid,
        parcel: &received(&attach.bytes, &attach.objects),
        objects: &attach.objects,
    });
    assert_eq!(
        i32::from_le_bytes(reply.bytes[..4].try_into().unwrap()),
        expected
    );
    assert!(app.watched.borrow().is_empty());
    assert!(app.sent.borrow().is_empty());
    assert_eq!(authority.state, State::Starting);
}

#[cfg(feature = "keystore")]
pub(crate) fn captured_settings() -> ProviderInfo {
    start(&conversation()).settings.unwrap().0
}

#[test]
fn bind_and_launch_use_the_same_fullscreen_display() {
    use crate::android::display::DisplayConfiguration;
    let plan = start(&conversation());
    let mut base = plan.bind.config.clone();
    // Supply a different geometry first to catch stale fields on reconfiguration.
    base = DisplayConfiguration::new(800, 600, 160)
        .unwrap()
        .fullscreen(base, 7)
        .unwrap()
        .global;
    let layout = DisplayConfiguration::new(1080, 2400, 420)
        .unwrap()
        .fullscreen(base, plan.launch.override_config.seq)
        .unwrap();
    assert_eq!(layout.global, plan.bind.config);
    assert_eq!(layout.global, plan.launch.config);
    assert_eq!(layout.activity, plan.launch.override_config);
    assert_eq!(layout.window_info(), plan.launch.window);
}

#[test]
fn launcher_matches_the_complete_captured_activity_info() {
    let plan = start(&conversation());
    let manifest = crate::android::package::inspection_for_tests::counter();
    let app = &plan.bind.info;
    assert_eq!(
        launch_info(&manifest, app, false).unwrap(),
        plan.launch.info
    );
    assert_eq!(launch_info(&manifest, app, true).unwrap().max_recents, 6);
    let mut other = app.clone();
    other.item.package_name = Some("other.app".into());
    assert!(launch_info(&manifest, &other, false).is_err());
    let mut scoped = app.clone();
    scoped.task_affinity = plan.launch.info.task_affinity.clone();
    assert_eq!(
        launch_info(&manifest, &scoped, false)
            .unwrap()
            .task_affinity,
        scoped.task_affinity
    );
}

#[test]
fn visual_intent_applies_the_document_mode_before_delivery() {
    let plan = start(&conversation());
    let manifest = crate::android::package::inspection_for_tests::counter();
    let mut info = launch_info(&manifest, &plan.bind.info, false).unwrap();
    assert_eq!(Intent::launcher(&info).unwrap(), plan.launch.intent);
    for (mode, flags) in [
        (0, 0x1008_0000),
        (1, 0x1008_0000),
        (2, 0x1808_0000),
        (3, 0x1000_0000),
    ] {
        info.document_launch_mode = mode;
        assert_eq!(Intent::launcher(&info).unwrap().flags, flags);
    }
    for launch in [2, 3] {
        info.launch_mode = launch;
        for mode in 0..=3 {
            info.document_launch_mode = mode;
            assert_eq!(Intent::launcher(&info).unwrap().flags, 0x1000_0000);
        }
    }
    info.document_launch_mode = 4;
    assert!(Intent::launcher(&info).is_err());
    info.launch_mode = 0;
    assert!(Intent::launcher(&info).is_err());
    info.document_launch_mode = 0;
    info.launch_mode = 1;
    assert_eq!(Intent::launcher(&info).unwrap().flags, 0x1008_0000);
    info.launch_mode = 4;
    assert!(Intent::launcher(&info).is_err());
}

#[test]
fn launch_identity_cannot_redirect_the_bound_application() {
    let messages = conversation();
    let mut plan = start(&messages);
    plan.launch.info.component.application.uid += 1;
    refused_before_watch(&messages, plan, EX_SECURITY);
    let mut plan = start(&messages);
    plan.launch.info.component.item.package_name = Some("other.app".into());
    refused_before_watch(&messages, plan, EX_SECURITY);
    let mut plan = start(&messages);
    plan.launch
        .intent
        .component
        .as_mut()
        .unwrap()
        .1
        .push_str("Other");
    refused_before_watch(&messages, plan, EX_SECURITY);
    let mut plan = start(&messages);
    plan.launch.intent.component = None;
    refused_before_watch(&messages, plan, EX_SECURITY);
}

#[test]
fn a_hidden_shell_is_not_disclosed_in_the_initial_launch() {
    let mut plan = start(&conversation());
    let manifest = crate::android::package::inspection_for_tests::counter();
    let launch = |bind: &BindApplication| {
        initial_launch(
            &manifest,
            bind,
            42,
            false,
            false,
            plan.launch.override_config.clone(),
            plan.launch.window.clone(),
        )
    };
    let item = launch(&plan.bind).unwrap();
    assert_eq!(item.ident, 42);
    assert_eq!(item.referrer, None);
    assert_eq!(item.token, Token::Null);
    plan.bind.package_name.push_str(".other");
    assert_eq!(
        launch(&plan.bind).unwrap_err().kind(),
        io::ErrorKind::PermissionDenied
    );
}

#[test]
fn compatibility_uses_device_density_independently_of_the_logical_display() {
    use crate::android::activity::configuration::CompatibilityInfo;
    let plan = start(&conversation());
    let bind = plan.bind;
    assert_eq!(
        CompatibilityInfo::for_device(160, &bind.info, &bind.changes).unwrap(),
        bind.compat
    );
    let mut changes = bind.changes.clone();
    changes.disabled = vec![168_419_799, 273_564_678];
    assert_eq!(bind.config.density_dpi, 420);
    assert!(CompatibilityInfo::for_device(0, &bind.info, &changes).is_err());
    let native = CompatibilityInfo::for_device(240, &bind.info, &changes).unwrap();
    assert_eq!((native.flags, native.application_density), (4, 240));
    assert_eq!(native.application_scale, 1.);
    assert_eq!(native.application_density_inverted_scale, 1.);
    let mut legacy = bind.info.clone();
    legacy.requires_smallest_width_dp = 320;
    assert!(CompatibilityInfo::for_device(240, &legacy, &changes).is_err());
    changes.disabled = vec![273_564_678];
    assert!(CompatibilityInfo::for_device(240, &bind.info, &changes).is_err());
    changes.disabled = vec![182_811_243];
    let scaled = CompatibilityInfo::for_device(240, &bind.info, &changes).unwrap();
    assert_eq!(scaled.application_scale, 0.85);
    assert_eq!(scaled.application_density, 282);
}

#[test]
fn premature_death_failed_bind_and_eof_never_confirm_destruction() {
    let captures = conversation();
    let attach = captures
        .iter()
        .find(|c| c.interface == ACTIVITY_MANAGER && c.code == ATTACH_APPLICATION)
        .unwrap();
    let bytes = received(&attach.bytes, &attach.objects);
    let call = Call {
        node: ACTIVITY_MANAGER_NODE,
        pid: PID,
        security_context: b"",
        code: ATTACH_APPLICATION,
        uid: UID,
        parcel: &bytes,
        objects: &attach.objects,
    };
    for (failed, died) in [(false, true), (false, false), (true, false)] {
        let app = Recorder {
            fail_code: failed.then_some(bind::BIND_APPLICATION),
            ..Default::default()
        };
        let mut owner = ActivityAuthority::new(&app, start(&captures));
        assert!(owner.finish().is_err());
        let reply = owner.answer(&call);
        assert_eq!(
            i32::from_le_bytes(reply.bytes[..4].try_into().unwrap()),
            if failed { EX_ILLEGAL_STATE } else { 0 }
        );
        assert_eq!(owner.active(), !failed);
        assert_eq!(app.sent.borrow().len(), if failed { 0 } else { 2 });
        if died {
            owner.died(u64::from(THREAD) + 1);
            assert!(owner.active());
            owner.died(THREAD.into());
            owner.died(THREAD.into());
            assert!(!owner.active());
        }
        assert!(owner.finish().is_err());
        assert!(owner.drained().is_err());
        assert_eq!(*app.forgotten.borrow(), [(THREAD, died)]);
    }
}

#[test]
fn cancellation_out_of_order_finish_and_expiry_do_not_drain_an_activity() {
    let app = Recorder::default();
    for step in ["cancel", "premature", "expired", "cancel-during-pause"] {
        let mut owner = ActivityAuthority::new(&app, captured_start());
        assert!(owner.arm_finish(Duration::ZERO).is_err());
        let mut finish = owner.arm_finish(Duration::from_secs(15)).unwrap();
        assert!(owner.arm_finish(Duration::from_secs(15)).is_err());
        let expected = match step {
            "cancel" => {
                drop(finish);
                io::ErrorKind::UnexpectedEof
            }
            "premature" => {
                finish.request(PID).unwrap();
                io::ErrorKind::InvalidInput
            }
            _ => {
                owner.thread = Some(THREAD);
                owner.state = State::Resumed;
                finish.request(PID).unwrap();
                owner.event_source().unwrap();
                assert_eq!(owner.state, State::Pausing);
                if step == "expired" {
                    owner.drain.as_mut().unwrap().deadline = Some(Instant::now());
                    io::ErrorKind::TimedOut
                } else {
                    drop(finish);
                    io::ErrorKind::UnexpectedEof
                }
            }
        };
        let mut ended = None;
        crate::shared::testing::eventually(|| {
            ended = owner.event_source().err();
            ended.is_some()
        });
        assert_eq!(ended.unwrap().kind(), expected);
        assert!(owner.drained().is_err());
    }
}

#[cfg(feature = "keystore")]
pub(crate) fn captured_drain(pid: u32) -> DrainedActivity {
    let captures = conversation();
    let destroyed = captures
        .iter()
        .find(|c| c.interface == CLIENT_CONTROLLER && c.code == ACTIVITY_DESTROYED)
        .unwrap();
    let app = Recorder::default();
    let mut plan = start(&captures);
    plan.pid = pid;
    let mut authority = ActivityAuthority::new(&app, plan);
    authority.state = State::Destroying;
    authority.thread = Some(THREAD);
    authority.oneway(&Call {
        node: CONTROLLER_NODE,
        pid: 0,
        uid: UID,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        code: ACTIVITY_DESTROYED,
        parcel: &received(&destroyed.bytes, &destroyed.objects),
        objects: &destroyed.objects,
    });
    authority.drained().unwrap()
}

#[test]
fn settings_generation_is_scoped_to_the_attached_activity_process() {
    let app = Recorder::default();
    let mut owner = ActivityAuthority::new(&app, captured_start());
    let exchanges = crate::android::settings::exchanges();
    assert_eq!(exchanges.len(), 3);
    for (bytes, objects, mut expected) in exchanges {
        let mut query = Call {
            node: SETTINGS_NODE,
            code: 21,
            uid: UID,
            pid: PID,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &bytes,
            objects: &objects,
        };
        if owner.thread.is_none() {
            let refused = owner.answer(&query);
            assert_eq!(
                i32::from_le_bytes(refused.bytes[..4].try_into().unwrap()),
                EX_SECURITY
            );
            owner.thread = Some(THREAD);
            owner.state = State::Attached;
            // Knowing the node and completing attach do not acquire a holder.
            let before = owner.answer(&query);
            assert_eq!(
                i32::from_le_bytes(before.bytes[..4].try_into().unwrap()),
                EX_SECURITY
            );
            assert!(before.region.is_none() && before.file.is_none());
            let package = owner.start.bind.package_name.clone();
            let mut acquire = |pid, thread, caller: &str, name: &str, user, expected| {
                let mut request = Writer::default();
                let mut objects = Vec::new();
                request
                    .interface(ACTIVITY_MANAGER)
                    .handle(&mut objects, thread);
                request.string(caller).string(name).i32(user).i32(1);
                let reply = owner.answer(&Call {
                    node: ACTIVITY_MANAGER_NODE,
                    code: GET_CONTENT_PROVIDER,
                    uid: UID,
                    pid,
                    security_context: query.security_context,
                    parcel: &request.bytes,
                    objects: &objects,
                });
                assert_eq!(
                    i32::from_le_bytes(reply.bytes[..4].try_into().unwrap()),
                    expected
                );
                let issued = expected == 0 && name == "settings";
                assert_eq!(reply.offsets.len(), if issued { 2 } else { 0 });
                assert_eq!(owner.settings_issued, issued);
                if expected == 0 && !issued {
                    assert_eq!(reply.bytes, [0; 8]);
                }
            };
            acquire(PID + 1, THREAD, &package, "settings", 0, EX_SECURITY);
            acquire(PID, THREAD + 1, &package, "settings", 0, EX_SECURITY);
            acquire(PID, THREAD, "dev.other", "settings", 0, EX_SECURITY);
            acquire(PID, THREAD, &package, "other", 0, 0);
            acquire(
                PID,
                THREAD,
                &package,
                "settings",
                1,
                EX_UNSUPPORTED_OPERATION,
            );
            for _ in 0..2 {
                acquire(PID, THREAD, &package, "settings", 0, 0);
            }
        }
        for (uid, pid) in [(UID, PID + 1), (UID + 1, PID), (UID, 0)] {
            query.uid = uid;
            query.pid = pid;
            let refused = owner.answer(&query);
            assert_eq!(
                i32::from_le_bytes(refused.bytes[..4].try_into().unwrap()),
                EX_SECURITY
            );
            assert!(refused.file.is_none() && refused.region.is_none());
        }
        query.uid = UID;
        query.pid = PID;
        let reply = owner.answer(&query);
        assert_eq!(reply.offsets, [196]);
        assert!(reply.file.is_some() && matches!(reply.region, Some(SharedRegion::Settings(_))));
        expected[204..212].copy_from_slice(&reply.bytes[204..212]);
        assert_eq!(reply.bytes, expected);
    }
    owner.start.settings = None;
    assert_eq!(owner.reply_flags(SETTINGS_NODE, 21), STATUS_CODE);
}

#[test]
fn a_hosted_endpoint_is_bound_to_one_visual_app_before_registration() {
    use crate::android::visual_fixture::VisualFixture;
    let start = captured_start();
    let app = VisualFixture::Counter.app();
    assert!(
        matches!(start.host_principal(app), Ok(FixturePrincipal::HostedActivity(owner)) if owner == app)
    );
    let (socket, mut peer) = std::os::unix::net::UnixStream::pair().unwrap();
    assert_eq!(
        start
            .register(
                move || {
                    drop(socket);
                    panic!("wrong principal")
                },
                VisualFixture::Input.app()
            )
            .err()
            .unwrap()
            .kind(),
        io::ErrorKind::PermissionDenied
    );
    let mut input = [0u8; 4];
    assert_eq!(std::io::Read::read(&mut peer, &mut input).unwrap(), 0);
}

#[test]
fn an_incomplete_visual_endpoint_never_notifies_the_supervisor() {
    use crate::android::visual_fixture::VisualFixture;
    use std::os::unix::net::UnixStream;
    let app = VisualFixture::Counter.app();
    let mut start = captured_start();
    start.bind.services.clear();
    let deadline = Duration::from_secs(1);
    let (channel, mut peer) = UnixStream::pair().unwrap();
    let result = start.serve_visual(
        move || {
            drop(channel);
            panic!("premature connection")
        },
        app,
        deadline,
        deadline,
        |_| panic!("not ready"),
    );
    assert_eq!(result.err().unwrap().kind(), io::ErrorKind::NotConnected);
    assert_eq!(std::io::Read::read(&mut peer, &mut [0]).unwrap(), 0);

    for (publication, drain) in [
        (Duration::ZERO, deadline),
        (deadline, Duration::ZERO),
        (deadline, deadline),
    ] {
        let mut start = captured_start();
        start.bind.services.clear();
        let screen = crate::android::display::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let mut display = crate::display::private_display(screen).unwrap();
        start.prepare_windows(app, &mut display, false).unwrap();
        let (channel, mut peer) = UnixStream::pair().unwrap();
        // Keep the peer address valid. Interrupt only the reply, after
        // the endpoint can send its identity and enter the Binder loop.
        peer.shutdown(std::net::Shutdown::Write).unwrap();
        peer.set_read_timeout(Some(deadline)).unwrap();
        let result = start.serve_visual(
            || VisualHost::prepare(app, channel, UnixStream::pair()?.0),
            app,
            publication,
            drain,
            |_| panic!("not ready"),
        );
        let error = result.err().unwrap();
        if publication.is_zero() || drain.is_zero() {
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
            assert_eq!(std::io::Read::read(&mut peer, &mut [0]).unwrap(), 0);
        } else {
            assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof, "{error:?}");
            let mut pid = [0; 4];
            std::io::Read::read_exact(&mut peer, &mut pid).unwrap();
            assert_eq!(u32::from_le_bytes(pid), std::process::id());
        }
        assert!(display.windows.take().unwrap().registered.send(()).is_err());
    }
}

#[test]
fn display_offer_is_bound_to_the_reserved_screen_and_its_process() {
    use crate::android::{
        display::{DisplayConfiguration, display_manager},
        visual_fixture::VisualFixture,
    };
    let screen = DisplayConfiguration::new(1080, 2400, 420).unwrap();
    let mut start = captured_start();
    start.bind.services.clear();
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, start);
    assert!(owner.offer_display().is_err());
    let mut display = crate::display::private_display(screen).unwrap();
    owner
        .start
        .prepare_windows(VisualFixture::Counter.app(), &mut display, false)
        .unwrap();
    owner.offer_display().unwrap();
    assert!(owner.offer_display().is_err());
    assert_eq!(
        owner.start.bind.services,
        [("display".into(), Binder::Local(DISPLAY_NODE))]
    );
    let mut request = Writer::default();
    request.interface(display_manager::DESCRIPTOR).i32(0);
    let call = Call {
        node: DISPLAY_NODE,
        code: 1,
        pid: PID,
        uid: UID,
        security_context: b"",
        parcel: &request.bytes,
        objects: &[],
    };
    let answer = |owner: &mut ActivityAuthority<'_, Recorder>, c: &Call<'_>| {
        Reader::new(&owner.answer(c).bytes).i32().unwrap()
    };
    assert_eq!(answer(&mut owner, &call), 0);
    assert_eq!(
        answer(
            &mut owner,
            &Call {
                pid: PID + 1,
                ..call
            }
        ),
        EX_SECURITY
    );
    assert_eq!(
        answer(
            &mut owner,
            &Call {
                uid: UID + 1,
                ..call
            }
        ),
        EX_SECURITY
    );
    let node = owner
        .start
        .profile
        .unwrap()
        .offers()
        .find_map(|(name, node)| (name == "input").then_some(node))
        .unwrap();
    let mut input = Writer::default();
    input.interface("android.hardware.input.IInputManager");
    let velocity = Call {
        node,
        parcel: &input.bytes,
        ..call
    };
    assert_eq!(answer(&mut owner, &velocity), 0);
    assert_eq!(
        answer(
            &mut owner,
            &Call {
                pid: PID + 1,
                ..velocity
            }
        ),
        EX_SECURITY
    );
    assert_eq!(
        answer(
            &mut owner,
            &Call {
                uid: UID + 1,
                ..velocity
            }
        ),
        EX_SECURITY
    );
    display.revocation().revoke();
    assert_eq!(answer(&mut owner, &velocity), EX_SECURITY);
    assert_eq!(answer(&mut owner, &call), EX_SECURITY);
}

#[test]
fn user_unlock_query_requires_the_admitted_process_and_a_live_ce_grant() -> io::Result<()> {
    let (storage, peer) = crate::android::vold::InternalStorage::test_session()?;
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    let request = |user| {
        let mut w = Writer::default();
        w.interface(USER_MANAGER).i32(user);
        w.bytes
    };
    let bytes = request(0);
    let call = Call {
        node: USER_NODE,
        code: IS_USER_UNLOCKING_OR_UNLOCKED,
        pid: PID,
        uid: UID,
        security_context: b"",
        parcel: &bytes,
        objects: &[],
    };
    let status = |owner: &mut ActivityAuthority<'_, Recorder>, call: &Call<'_>| {
        Reader::new(&owner.answer(call).bytes).i32().unwrap()
    };
    assert_ne!(status(&mut owner, &call), 0);
    owner.storage = Some(&storage);
    assert_eq!(owner.answer(&call).bytes, [0, 0, 0, 0, 1, 0, 0, 0]);
    for user in [-1, -2, 1, 10] {
        assert_eq!(
            status(
                &mut owner,
                &Call {
                    parcel: &request(user),
                    ..call
                }
            ),
            EX_SECURITY
        );
    }
    assert_eq!(
        status(
            &mut owner,
            &Call {
                uid: UID + 1,
                ..call
            }
        ),
        EX_SECURITY
    );
    assert_eq!(
        status(
            &mut owner,
            &Call {
                pid: PID + 1,
                ..call
            }
        ),
        EX_SECURITY
    );
    assert_eq!(
        status(
            &mut owner,
            &Call {
                parcel: &bytes[..bytes.len() - 4],
                ..call
            }
        ),
        EX_BAD_PARCELABLE
    );
    let mut extra = bytes.clone();
    extra.extend_from_slice(&[0; 4]);
    assert_eq!(
        status(
            &mut owner,
            &Call {
                parcel: &extra,
                ..call
            }
        ),
        EX_BAD_PARCELABLE
    );
    // isUserUnlocked has the same answer and the same checks.
    let unlocked = Call { code: 88, ..call };
    assert_eq!(status(&mut owner, &unlocked), 0);
    assert_eq!(owner.reply_flags(USER_NODE, 89), STATUS_CODE);
    drop(peer);
    crate::shared::testing::eventually(|| status(&mut owner, &call) != 0);
    assert_ne!(status(&mut owner, &unlocked), 0);
    Ok(())
}

#[test]
fn sibling_provider_waits_for_publication_and_forgets_dead_handles() {
    const REMOTE: u32 = 500;
    let recorder = Recorder::default();
    let mut plan = start_without_font_map(&conversation());
    let package = plan.bind.package_name.clone();
    plan.bind.process_name = format!("{package}:ui");
    let packages = plan.packages.as_mut().unwrap();
    crate::android::package::permission_decl::test_private_provider(
        &mut packages.packages[0].manifest,
        "dev.private;dev.alias",
    );
    let infos = packages.providers_in(&plan.bind.info, &package).unwrap();
    assert_eq!(infos.len(), 1);
    plan.spawn = Some(Box::new(|seq| {
        Ok(companions::StartedProcess {
            pid: REMOTE + (seq as u32 - 12),
            elapsed_millis: 5,
            uptime_millis: 4,
        })
    }));
    let mut owner = ActivityAuthority::new(&recorder, plan);
    owner.thread = Some(THREAD);
    owner.state = State::Resumed;
    let invoke = |owner: &mut ActivityAuthority<'_, Recorder>,
                  pid,
                  uid,
                  code,
                  body: &dyn Fn(&mut Writer, &mut Vec<u64>)| {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(ACTIVITY_MANAGER);
        body(&mut w, &mut objects);
        owner.dispatch(&Call {
            node: ACTIVITY_MANAGER_NODE,
            code,
            uid,
            pid,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &w.bytes,
            objects: &objects,
        })
    };
    let acquire = |owner: &mut ActivityAuthority<'_, Recorder>, uid, name: &str, user| {
        invoke(owner, PID, uid, GET_CONTENT_PROVIDER, &|w, objects| {
            w.handle(objects, THREAD);
            w.string(&package).string(name).i32(user).i32(1);
        })
    };
    assert!(acquire(&mut owner, UID + 1, "dev.private", 0).is_err());
    assert!(acquire(&mut owner, UID, "dev.private", 1).is_err());
    let absent = acquire(&mut owner, UID, "dev.unknown", 0).ok().unwrap();
    assert_eq!(absent.bytes, [0; 8]);
    assert!(!owner.companions.contains(REMOTE));
    let pending = acquire(&mut owner, UID, "dev.alias", 0).ok().unwrap();
    assert!(owner.companions.contains(REMOTE));
    assert!(pending.offsets.is_empty());
    assert_eq!(&pending.bytes[4..8], &1i32.to_le_bytes());
    let attach = |owner: &mut ActivityAuthority<'_, Recorder>, pid, seq, thread| {
        invoke(owner, pid, UID, ATTACH_APPLICATION, &|w, objects| {
            w.handle(objects, thread);
            w.i64(seq);
        })
        .ok()
        .unwrap();
    };
    attach(&mut owner, REMOTE, 12, 81);
    let publish = |w: &mut Writer, objects: &mut Vec<u64>| {
        w.handle(objects, 81);
        w.i32(1).i32(1);
        infos[0].write_to(w);
        w.handle(objects, 82);
        w.null_binder();
        w.i32(1).i32(0);
    };
    invoke(&mut owner, REMOTE, UID, PUBLISH_CONTENT_PROVIDERS, &publish)
        .ok()
        .unwrap();
    let (thread, code, notification) = recorder.sent.borrow_mut().pop().unwrap();
    assert_eq!(
        (thread, code),
        (THREAD, neighbors::providers::NOTIFY_PUBLISHED)
    );
    assert_eq!(notification.offsets.len(), 1);
    // The process that declares it makes its own instance: no provider and
    // `mLocal`, whether it published or not.
    let own = invoke(&mut owner, REMOTE, UID, GET_CONTENT_PROVIDER, &|w, objects| {
        w.handle(objects, 81);
        w.string(&package).string("dev.alias").i32(0).i32(1);
    });
    let own = own.ok().unwrap();
    assert_eq!(own.bytes[4..8], 1i32.to_le_bytes());
    assert!(own.offsets.is_empty() && own.bytes.ends_with(&[0, 0, 0, 0, 1, 0, 0, 0]));
    let published = acquire(&mut owner, UID, "dev.private", 0).ok().unwrap();
    assert_eq!(published.offsets.len(), 1);
    let at = published.offsets[0] as usize;
    assert_eq!(&published.bytes[at + 8..at + 16], &82u64.to_le_bytes());
    owner.companion_died(82);
    assert_eq!(
        acquire(&mut owner, UID, "dev.private", 0)
            .ok()
            .unwrap()
            .bytes,
        [0; 8]
    );
    owner.companion_died(81);
    assert!(!owner.companions.contains(REMOTE));
    acquire(&mut owner, UID, "dev.private", 0).ok().unwrap();
    attach(&mut owner, REMOTE + 1, 13, 83);
    owner.companion_died(83);
    let (_, code, failed) = recorder.sent.borrow_mut().pop().unwrap();
    assert_eq!(code, neighbors::providers::NOTIFY_PUBLISHED);
    assert!(failed.offsets.is_empty());
    assert!(failed.bytes.ends_with(&0i32.to_le_bytes()));
}

#[test]
fn private_publication_precedes_finish_attach_and_grants_no_remote_handle() {
    let mut plan = captured_start();
    let mut provider = ProviderInfo::default();
    provider.component.application = plan.bind.info.clone();
    provider.component.process_name = plan.bind.info.process_name.clone();
    provider.component.item.package_name = plan.bind.info.item.package_name.clone();
    provider.component.item.name = Some("dev.fixture.Init".into());
    provider.component.enabled = true;
    provider.authority = Some("dev.fixture.init".into());
    let mut second = provider.clone();
    second.component.item.name = Some("dev.fixture.Files".into());
    second.authority = Some("dev.fixture.files".into());
    second.grant_uri_permissions = true;
    plan.bind.providers = vec![provider.clone(), second.clone()];
    let seq = plan.start_seq;
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, plan);
    let publish = |caller, holders: &[(u32, &ProviderInfo)]| {
        let mut writer = Writer::default();
        let mut offsets = Vec::new();
        writer.interface(ACTIVITY_MANAGER);
        writer.handle(&mut offsets, caller);
        writer.i32(holders.len() as i32);
        for (token, info) in holders {
            writer.i32(1);
            info.write_to(&mut writer);
            writer.handle(&mut offsets, *token);
            writer
                .i32(TYPE_BINDER as i32)
                .i32(0)
                .i64(0)
                .i64(0)
                .i32(0)
                .i32(1)
                .i32(0);
        }
        Parcel::new(writer.bytes, offsets)
    };
    let request = |caller, token, info| publish(caller, &[(token, info), (13, &second)]);
    let valid = request(THREAD, 12, &provider);
    let call = Call {
        node: ACTIVITY_MANAGER_NODE,
        code: PUBLISH_CONTENT_PROVIDERS,
        pid: PID,
        uid: UID,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &valid.bytes,
        objects: &valid.offsets,
    };
    let status = |owner: &mut ActivityAuthority<'_, Recorder>, call: &Call<'_>| {
        Reader::new(&owner.answer(call).bytes).i32().unwrap()
    };
    assert_ne!(status(&mut owner, &call), 0);
    let mut attach = Writer::default();
    let mut offsets = Vec::new();
    attach.interface(ACTIVITY_MANAGER);
    attach.handle(&mut offsets, THREAD);
    attach.i64(seq);
    assert_eq!(
        status(
            &mut owner,
            &Call {
                code: ATTACH_APPLICATION,
                parcel: &attach.bytes,
                objects: &offsets,
                ..call
            }
        ),
        0
    );
    let sent = recorder.sent.borrow();
    let (_, _, parcel) = sent
        .iter()
        .find(|(_, code, _)| *code == bind::BIND_APPLICATION)
        .unwrap();
    assert_eq!(
        bind::tests::read(&parcel.bytes).providers,
        [provider.clone(), second.clone()]
    );
    drop(sent);
    let mut finish = Writer::default();
    finish.interface(ACTIVITY_MANAGER).i64(seq).i64(0);
    let done = Call {
        code: FINISH_ATTACH_APPLICATION,
        parcel: &finish.bytes,
        objects: &[],
        ..call
    };
    assert_ne!(status(&mut owner, &done), 0);
    for bad in [
        Call {
            uid: UID + 1,
            ..call
        },
        Call {
            pid: PID + 1,
            ..call
        },
        Call {
            security_context: b"",
            ..call
        },
        Call {
            objects: &[],
            ..call
        },
    ] {
        assert_ne!(status(&mut owner, &bad), 0);
    }
    let mut other = provider.clone();
    other.authority = Some("settings".into());
    let mut trailing = request(THREAD, 12, &provider);
    trailing.bytes.push(0);
    for bad in [
        request(THREAD + 1, 12, &provider),
        request(THREAD, THREAD, &provider),
        request(THREAD, 0, &provider),
        request(THREAD, 12, &other),
        // Both holders, in binding order, with their own binders.
        request(THREAD, 13, &provider),
        publish(THREAD, &[(12, &provider)]),
        publish(THREAD, &[(13, &second), (12, &provider)]),
        publish(THREAD, &[(12, &provider), (13, &second), (14, &second)]),
        trailing,
    ] {
        assert_ne!(
            status(
                &mut owner,
                &Call {
                    parcel: &bad.bytes,
                    objects: &bad.offsets,
                    ..call
                }
            ),
            0
        );
        assert!(!owner.providers_published);
    }
    assert_eq!(status(&mut owner, &call), 0);
    assert_ne!(status(&mut owner, &call), 0);
    assert_eq!(recorder.watched.borrow().as_slice(), [THREAD, 12, 13]);
    assert_eq!(owner.providers, [(0, 12), (1, 13)]);
    owner.died(12);
    assert_eq!(owner.providers, [(1, 13)]);
    assert_eq!(recorder.forgotten.borrow().as_slice(), [(12, true)]);
    assert_eq!(status(&mut owner, &done), 0);
    assert_ne!(status(&mut owner, &call), 0);
    owner.died(THREAD.into());
    assert_ne!(status(&mut owner, &call), 0);
}

#[test]
fn removed_primary_storage_is_not_a_path_grant() -> io::Result<()> {
    let (lease, peer) = crate::android::vold::InternalStorage::test_session()?;
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    let package = owner.start.bind.package_name.clone();
    let list = |user, name: &str, flags| {
        let mut w = Writer::default();
        w.interface(storage::DESCRIPTOR)
            .i32(user)
            .string(name)
            .i32(flags);
        w.bytes
    };
    let bytes = list(0, &package, 256);
    let call = Call {
        node: MOUNT_NODE,
        pid: PID,
        uid: UID,
        code: storage::GET_VOLUME_LIST,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &bytes,
        objects: &[],
    };
    let status = |owner: &mut ActivityAuthority<'_, Recorder>, call: &Call<'_>| {
        Reader::new(&owner.answer(call).bytes).i32().unwrap()
    };
    assert_eq!(status(&mut owner, &call), EX_SECURITY);
    owner.thread = Some(THREAD);
    owner.state = State::Attached;
    assert_ne!(status(&mut owner, &call), 0);
    owner.storage = Some(&lease);
    let reply = owner.answer(&call);
    assert!(reply.offsets.is_empty() && reply.file.is_none());
    let mut r = Reader::new(&reply.bytes);
    assert_eq!([r.i32()?, r.i32()?, r.i32()?], [0, 1, 1]);
    for field in ["stub_primary", "/sdcard", "/sdcard", "Unknown"] {
        assert_eq!(r.string8()?.as_deref(), Some(field));
    }
    assert_eq!(
        [r.i32()?, r.i32()?, r.i32()?, r.i32()?, r.i32()?],
        [1, 0, 1, 0, 0]
    );
    assert_eq!(r.i64()?, 0);
    assert_eq!(r.string()?, "android.os.UserHandle");
    assert_eq!([r.i32()?, r.i32()?], [0, 0]);
    assert_eq!(r.string8()?, None);
    assert_eq!(r.string8()?.as_deref(), Some("removed"));
    assert!(r.is_empty());
    for bad in [
        Call {
            uid: UID + 1,
            ..call
        },
        Call {
            pid: PID + 1,
            ..call
        },
        Call {
            objects: &[0],
            ..call
        },
        Call {
            security_context: b"",
            ..call
        },
    ] {
        assert_eq!(status(&mut owner, &bad), EX_SECURITY);
    }
    for parcel in [
        list(1, &package, 0),
        list(0, "other", 0),
        list(0, &package, 0x4000),
    ] {
        assert_ne!(
            status(
                &mut owner,
                &Call {
                    parcel: &parcel,
                    ..call
                }
            ),
            0
        );
    }
    let mut create = Writer::default();
    let path = format!("/sdcard/Android/data/{package}/files");
    create
        .interface(storage::DESCRIPTOR)
        .string(&package)
        .string(&path);
    let mkdir = Call {
        code: storage::MKDIRS,
        parcel: &create.bytes,
        ..call
    };
    let reply = owner.answer(&mkdir);
    let mut r = Reader::new(&reply.bytes);
    assert_eq!(r.i32()?, EX_SECURITY);
    assert_eq!(
        r.string()?,
        format!("Invalid mkdirs path: {path} is not a known app path.")
    );
    assert_eq!(r.i32()?, 0);
    assert!(r.is_empty());
    // With the storage of ADR 097, as the reference answers.
    let mut nonce = [0; 16];
    crate::platforms::process::entropy(&mut nonce)?;
    let root = std::env::temp_dir().join(format!("volume-{:x}", u128::from_ne_bytes(nonce)));
    std::fs::create_dir_all(root.join("0/Android/data"))?;
    owner.start.shared_storage = Some(File::open(&root)?);
    let reply = owner.answer(&call);
    let mut r = Reader::new(&reply.bytes);
    assert_eq!([r.i32()?, r.i32()?, r.i32()?], [0, 1, 1]);
    let path = "/storage/emulated/0";
    for field in ["emulated;0", path, path, "Internal shared storage"] {
        assert_eq!(r.string8()?.as_deref(), Some(field));
    }
    assert_eq!(
        [r.i32()?, r.i32()?, r.i32()?, r.i32()?, r.i32()?],
        [1, 0, 1, 0, 0]
    );
    assert_eq!(r.i64()?, 0);
    assert_eq!(r.string()?, "android.os.UserHandle");
    assert_eq!([r.i32()?, r.i32()?], [0, 1]);
    assert_eq!((r.string8()?, r.string8()?), (None, None));
    assert_eq!(r.string8()?.as_deref(), Some("mounted"));
    assert!(r.is_empty());
    for (path, made) in [
        (format!("{path}/Android/data/{package}/files/a"), true),
        (format!("{path}/Android/data/other/files"), false),
    ] {
        let mut create = Writer::default();
        create.interface(storage::DESCRIPTOR);
        create.string(&package).string(&path);
        let reply = owner.answer(&Call {
            parcel: &create.bytes,
            ..mkdir
        });
        assert_eq!(Reader::new(&reply.bytes).i32()? == 0, made);
        let below = path.strip_prefix("/storage/emulated/").unwrap();
        assert_eq!(root.join(below).is_dir(), made);
    }
    // The room of the same storage, which needs no permission.
    let ask = |volume: Option<&str>, rest: usize| {
        let mut w = Writer::default();
        w.interface(storage_stats::DESCRIPTOR);
        match volume {
            Some(volume) => w.string(volume),
            None => w.i32(-1),
        };
        w.string(&package);
        w.bytes.resize(w.bytes.len() + rest, 0);
        w.bytes
    };
    let internal = ask(None, 0);
    let stats = |code| Call {
        node: STORAGE_STATS_NODE,
        code,
        parcel: &internal,
        ..call
    };
    let amount = |owner: &mut ActivityAuthority<'_, Recorder>, code| {
        let reply = owner.answer(&stats(code));
        let mut r = Reader::new(&reply.bytes);
        (r.i32().unwrap(), r.i64().unwrap(), r.is_empty())
    };
    let (total, free) = (amount(&mut owner, 3), amount(&mut owner, 4));
    assert_eq!((total.0, total.2, free.0, free.2), (0, true, 0, true));
    assert!(0 < free.1 && free.1 < total.1);
    for code in [1, 2] {
        assert_eq!(owner.answer(&stats(code)).bytes, [0; 8]);
    }
    for (bad, expected) in [
        (
            Call {
                uid: UID + 1,
                ..stats(3)
            },
            EX_SECURITY,
        ),
        (
            Call {
                parcel: &ask(None, 4),
                ..stats(3)
            },
            EX_BAD_PARCELABLE,
        ),
        (
            Call {
                parcel: &ask(Some("1234-5678"), 0),
                ..stats(3)
            },
            EX_UNSUPPORTED_OPERATION,
        ),
        // Without the package, and the crates, which are not answered.
        (stats(7), EX_BAD_PARCELABLE),
        (stats(11), UNKNOWN_TRANSACTION),
    ] {
        assert_eq!(status(&mut owner, &bad), expected);
    }
    std::fs::remove_dir_all(root)?;
    drop(peer);
    crate::shared::testing::eventually(|| status(&mut owner, &call) == EX_ILLEGAL_STATE);
    assert_eq!(status(&mut owner, &mkdir), EX_ILLEGAL_STATE);
    Ok(())
}

#[test]
fn only_the_live_visual_session_can_confirm_pause_and_destruction() {
    use crate::android::{display::DisplayConfiguration, visual_fixture::VisualFixture};
    let mut start = captured_start();
    start.bind.services.clear();
    let screen = DisplayConfiguration::new(1080, 2400, 420).unwrap();
    let mut display = crate::display::private_display(screen).unwrap();
    start
        .prepare_windows(VisualFixture::Counter.app(), &mut display, false)
        .unwrap();
    let app = Recorder::default();
    let mut owner = ActivityAuthority::new(&app, start);
    owner.thread = Some(THREAD);
    owner.state = State::Pausing;
    let mut w = Writer::default();
    let mut offsets = Vec::new();
    w.interface(CLIENT_CONTROLLER);
    push_binder(&mut w, &mut offsets, ACTIVITY_TOKEN);
    let pause = Call {
        node: CONTROLLER_NODE,
        code: ACTIVITY_PAUSED,
        uid: UID,
        pid: PID,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &w.bytes,
        objects: &offsets,
    };
    for invalid in [
        Call {
            security_context: b"",
            ..pause
        },
        Call {
            objects: &[0, offsets[0]],
            ..pause
        },
        Call { pid: 0, ..pause },
    ] {
        assert_ne!(owner.answer(&invalid).bytes, [0; 4]);
        assert_eq!(owner.state, State::Pausing);
        assert!(app.sent.borrow().is_empty());
    }
    assert_eq!(owner.answer(&pause).bytes, [0; 4]);
    let destroyed = Call {
        pid: 0,
        code: ACTIVITY_DESTROYED,
        ..pause
    };
    for invalid in [
        Call {
            security_context: b"",
            ..destroyed
        },
        Call {
            security_context: b"u:r:system_server:s0\0",
            ..destroyed
        },
        Call {
            pid: PID,
            ..destroyed
        },
        Call {
            uid: UID + 1,
            ..destroyed
        },
    ] {
        owner.oneway(&invalid);
        assert_eq!(owner.state, State::Destroying);
        assert_eq!(owner.thread, Some(THREAD));
    }
    display.revocation().revoke();
    owner.oneway(&destroyed);
    assert_eq!(owner.state, State::Destroying);
    assert!(owner.drained().is_err());
}

#[test]
fn activity_transfer_cannot_outlive_the_old_token_or_skip_finish() {
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.state = State::Pausing;
    owner.thread = Some(THREAD);
    owner.handoff = handoff::Handoff::Requested {
        request: None,
        launch: Box::new(owner.start.launch.clone()),
        finishing: false,
    };
    let mut w = Writer::default();
    let mut offsets = Vec::new();
    w.interface(CLIENT_CONTROLLER);
    push_binder(&mut w, &mut offsets, ACTIVITY_TOKEN);
    let call = Call {
        node: CONTROLLER_NODE,
        code: ACTIVITY_PAUSED,
        uid: UID,
        pid: PID,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &w.bytes,
        objects: &offsets,
    };
    let rejected = |answer: Parcel| assert_ne!(Reader::new(&answer.bytes).i32().unwrap(), 0);
    rejected(owner.answer(&Call {
        pid: PID + 1,
        ..call
    }));
    assert_eq!(owner.state, State::Pausing);
    // Without finish() the caller stays below, and nothing covers it while
    // its frame is on the way to the screen.
    recorder.drawing.set(true);
    let reply = owner.answer(&call);
    assert_eq!(Reader::new(&reply.bytes).i32().unwrap(), 0);
    assert_eq!(owner.state, State::Pausing);
    assert!(matches!(owner.handoff, handoff::Handoff::Covering { .. }));
    assert!(recorder.sent.borrow().is_empty());
    assert_eq!(recorder.transfers.borrow().len(), 1);
    rejected(owner.answer(&call));
    assert!(owner.drained().is_err());
}

#[test]
fn private_extras_leave_the_authority_on_launch() {
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.thread = Some(THREAD);
    let mut bundle = Writer::default();
    crate::android::binder::bundle::write(
        &mut bundle,
        vec![("x", crate::android::binder::bundle::Reply::Integer(42))],
    );
    let extras =
        crate::android::binder::bundle::PrivateExtras::read(&mut Reader::new(&bundle.bytes))
            .unwrap();
    owner.start.launch.intent.extras = extras.clone();
    assert!(owner.launch().is_ok());
    assert!(owner.start.launch.intent.extras.is_none());
    let sent = recorder.sent.borrow();
    let parcel = &sent[0].2;
    let items = transaction::read_schedule(&parcel.bytes).unwrap();
    let Item::Launch(item) = &items[0] else {
        panic!()
    };
    assert_eq!(item.intent.extras, extras);
}

pub(super) fn calculator_plan() -> Start {
    let manifest = crate::android::package::inspection_for_tests::calculator();
    let mut plan = captured_start();
    let installed = &mut plan.packages.as_mut().unwrap().packages[0];
    installed.state.code_path = app_info::code_path(&manifest.package, &[1; 16], &[2; 16]);
    plan.bind.info = app_info::application_info(&manifest, &installed.state, 0, 42).unwrap();
    plan.bind.package_name = manifest.package.clone();
    plan.bind.process_name = manifest.package.clone();
    plan.launch = initial_launch(
        &manifest,
        &plan.bind,
        1,
        false,
        true,
        plan.launch.override_config,
        plan.launch.window,
    )
    .unwrap();
    installed.manifest = manifest;
    plan
}

#[test]
fn private_extras_visit_only_the_same_app_after_draw() {
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, calculator_plan());
    owner.state = State::Resumed;
    owner.thread = Some(THREAD);
    let package = owner.start.bind.package_name.clone();
    for class in [
        "org.fossify.math.activities.SettingsActivity",
        "org.fossify.commons.activities.AboutActivity",
    ] {
        let mut offsets = Vec::new();
        let mut w = Writer::default();
        w.interface(ACTIVITY_TASK_MANAGER);
        w.handle(&mut offsets, THREAD);
        w.string(&package).i32(-1).i32(1);
        let start = w.bytes.len();
        Intent {
            component: Some((package.clone(), class.into())),
            content_user_hint: -2,
            ..Default::default()
        }
        .write(&mut w);
        w.bytes.truncate(w.bytes.len() - 8);
        let at = w.bytes.len();
        w.i32(32)
            .i32(0x4c444e42)
            .i32(1)
            .string("a")
            .i32(11)
            .i32(12)
            .i32(1)
            .i32(1)
            .i32(42)
            .i32(0)
            .i32(-1);
        push_binder(&mut w, &mut offsets, ACTIVITY_TOKEN);
        w.i32(-1).i32(-1).i32(0).i32(0).i32(0);
        let call = Call {
            node: ACTIVITY_TASK_MANAGER_NODE,
            code: START_ACTIVITY,
            uid: UID,
            pid: PID,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &w.bytes,
            objects: &offsets,
        };
        let resolve = |owner: &ActivityAuthority<'_, Recorder>, call: &Call<'_>| {
            let mut request = Reader::with_objects(call.parcel, call.objects);
            request.interface(ACTIVITY_TASK_MANAGER).unwrap();
            owner.private_launch(call, &mut request)
        };
        // An own Activity may cover its caller before the first frame.
        owner.window_drawn = false;
        assert!(resolve(&owner, &call).is_ok());
        owner.window_drawn = true;
        let projected = resolve(&owner, &call)
            .unwrap_or_else(|Refusal::Exception(code, reason)| panic!("{class}: {code} {reason}"));
        let mut delivered = Writer::default();
        projected.intent.write(&mut delivered);
        assert_eq!(delivered.bytes, w.bytes[start..at + 44]);
        let nested = [offsets[0], at as u64 + 12, offsets[1]];
        assert!(
            resolve(
                &owner,
                &Call {
                    objects: &nested,
                    ..call
                }
            )
            .is_err()
        );
        let mut grant = w.bytes.clone();
        grant[start + 16] = 1;
        assert!(
            resolve(
                &owner,
                &Call {
                    parcel: &grant,
                    ..call
                }
            )
            .is_err()
        );
        let mut large = w.bytes.clone();
        let pad = (crate::android::binder::MAX_PARCEL - large.len()) & !3;
        large.splice(at + 40..at + 40, vec![0; pad]);
        large[at..at + 4].copy_from_slice(&(32 + pad as i32).to_le_bytes());
        let shifted = [offsets[0], offsets[1] + pad as u64];
        assert!(
            resolve(
                &owner,
                &Call {
                    parcel: &large,
                    objects: &shifted,
                    ..call
                }
            )
            .is_err()
        );
        assert!(recorder.sent.borrow().is_empty() && owner.window_drawn);
    }
}

/// `ActivityOptions.makeSceneTransitionAnimation` brings who hears about the
/// transition. An object anywhere else in the request is still refused.
#[test]
fn a_start_with_a_transition_opens_its_screen() {
    const RECEIVER: u32 = 77;
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, calculator_plan());
    owner.state = State::Resumed;
    owner.thread = Some(THREAD);
    owner.window_drawn = true;
    let package = owner.start.bind.package_name.clone();
    let resolve = |in_options: bool, in_who: bool| {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(ACTIVITY_TASK_MANAGER);
        w.handle(&mut objects, THREAD);
        w.string(&package).i32(-1).i32(1);
        Intent {
            component: Some((package.clone(), "org.fossify.math.activities.SettingsActivity".into())),
            content_user_hint: -2,
            ..Default::default()
        }
        .write(&mut w);
        w.i32(-1);
        push_binder(&mut w, &mut objects, ACTIVITY_TOKEN);
        if in_who {
            w.handle(&mut objects, RECEIVER);
        }
        w.i32(-1).i32(-1).i32(0).i32(0).i32(1);
        let (mut value, mut inside) = (Writer::default(), Vec::new());
        value.string("android.os.ResultReceiver");
        if in_options {
            value.handle(&mut inside, RECEIVER);
        }
        let length = value.bytes.len() as i32;
        w.i32(length + 20).i32(0x4c44_4e42);
        w.i32(1).string("a").i32(4).i32(length);
        let start = w.bytes.len() as u64;
        w.bytes.extend(value.bytes);
        objects.extend(inside.iter().map(|at| start + at));
        let call = Call {
            node: ACTIVITY_TASK_MANAGER_NODE,
            code: START_ACTIVITY,
            uid: UID,
            pid: PID,
            security_context: b"",
            parcel: &w.bytes,
            objects: &objects,
        };
        let mut request = Reader::with_objects(&w.bytes, &objects);
        request.interface(ACTIVITY_TASK_MANAGER).unwrap();
        owner.private_launch(&call, &mut request).is_ok()
    };
    assert!(resolve(false, false));
    assert!(resolve(true, false));
    assert!(!resolve(false, true));
}

/// A `ResultReceiver`, a `Messenger` or a `PendingIntent` of the app in the
/// extras reaches the Activity as it is, for as long as the Intent is here.
#[test]
fn a_launch_carries_the_objects_of_its_extras_and_lets_them_go() {
    const RECEIVER: u32 = 77;
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, calculator_plan());
    owner.state = State::Resumed;
    owner.thread = Some(THREAD);
    owner.window_drawn = true;
    let package = owner.start.bind.package_name.clone();
    let sender = {
        let mut request = Writer::default();
        request.i32(1).string(&package).i32(-1);
        request.i32(0x7362_2a85).i32(0).i64(0).i64(0).i32(0);
        request.i32(-1).i32(7).i32(1).i32(1);
        Intent {
            component: Some((package.clone(), "Chosen".into())),
            content_user_hint: -2,
            ..Default::default()
        }
        .write(&mut request);
        request.i32(-1).i32(1 << 26).i32(0).i32(0);
        let mut reader = Reader::new(&request.bytes);
        (owner.senders.get(&package, 35, &mut reader).ok().flatten()).expect("a sender")
    };
    type Put<'a> = &'a dyn Fn(&mut Writer, &mut Vec<u64>);
    // The Intent, the place of its extras and the objects of the request.
    let ask = |own: bool, put: Put<'_>| {
        let (mut w, mut offsets) = (Writer::default(), Vec::new());
        w.interface(ACTIVITY_TASK_MANAGER);
        w.handle(&mut offsets, THREAD);
        w.string(&package).i32(-1).i32(1);
        let class = "org.fossify.math.activities.SettingsActivity";
        Intent {
            action: (!own).then(|| "android.settings.WIFI_SETTINGS".into()),
            component: own.then(|| (package.clone(), class.into())),
            content_user_hint: -2,
            ..Default::default()
        }
        .write(&mut w);
        w.bytes.truncate(w.bytes.len() - 8);
        let (mut value, mut inside) = (Writer::default(), Vec::new());
        value.string("android.os.ResultReceiver");
        put(&mut value, &mut inside);
        let length = value.bytes.len() as i32;
        // The count, the key, the kind and the length come before it.
        w.i32(length + 20).i32(0x4c44_4e42);
        w.i32(1).string("a").i32(4).i32(length);
        let start = w.bytes.len() as u64;
        w.bytes.extend(value.bytes);
        w.i32(0);
        offsets.extend(inside.iter().map(|at| start + at));
        w.i32(-1);
        push_binder(&mut w, &mut offsets, ACTIVITY_TOKEN);
        w.i32(-1).i32(-1).i32(0).i32(0).i32(0);
        (w.bytes, offsets)
    };
    let resolve = |owner: &ActivityAuthority<'_, Recorder>, (bytes, objects): &(Vec<u8>, Vec<u64>)| {
        let call = Call {
            node: ACTIVITY_TASK_MANAGER_NODE,
            code: START_ACTIVITY,
            uid: UID,
            pid: PID,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: bytes,
            objects,
        };
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(ACTIVITY_TASK_MANAGER).unwrap();
        owner.private_launch(&call, &mut request)
    };
    let live = ask(true, &|w, at| {
        w.handle(at, RECEIVER);
        push_binder(w, at, sender);
        w.handle(at, RECEIVER);
    });
    let mut launch = resolve(&owner, &live).ok().expect("a launch");
    // Until the Intent is kept, nothing of it is passed on.
    let objects = |launch: &LaunchActivity| {
        let items = [Item::Launch(Box::new(launch.clone()))];
        let (bytes, offsets) = transaction::schedule(&items);
        let kinds = offsets.iter().map(|at| {
            let object = &bytes[*at as usize..][..24];
            let value = u64::from_le_bytes(object[8..16].try_into().unwrap());
            (u32::from_le_bytes(object[..4].try_into().unwrap()), value)
        });
        kinds.collect::<Vec<_>>()
    };
    let before = objects(&launch);
    owner.keep_extras(&mut launch.intent).ok().unwrap();
    assert_eq!(*recorder.watched.borrow(), [RECEIVER]);
    let after = objects(&launch);
    let of_app = (0x7368_2a85, u64::from(RECEIVER));
    let added = [of_app, (0x7362_2a85, sender), of_app];
    assert_eq!(after.len(), before.len() + 3);
    assert!(after.windows(3).any(|three| three == added), "{after:?}");
    // The last copy lets the reference go, once no call is being answered.
    let copy = launch.clone();
    drop(launch);
    owner.let_go();
    assert!(recorder.forgotten.borrow().is_empty());
    drop(copy);
    owner.let_go();
    assert_eq!(*recorder.forgotten.borrow(), [(RECEIVER, false)]);
    // A file, a node that is not a sender of the app, or one more object.
    for strange in [
        ask(true, &|w, at| {
            at.push(w.bytes.len() as u64);
            w.i32(0x6664_2a85).i32(0).i64(5).i64(0).i32(0);
        }),
        ask(true, &|w, at| {
            push_binder(w, at, ACTIVITY_TOKEN);
        }),
        ask(true, &|w, at| {
            push_binder(w, at, sender + 1);
        }),
        ask(true, &|w, at| {
            w.handle(at, RECEIVER);
            at.push(at[0] + 4);
        }),
        // The Mac takes no object of an app.
        ask(false, &|w, at| {
            w.handle(at, RECEIVER);
        }),
    ] {
        assert!(resolve(&owner, &strange).is_err());
    }
}

/// `ContextImpl.startActivity` from a service, a receiver or the application.
#[test]
fn a_start_without_an_activity_opens_in_a_task_and_has_no_result() {
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, calculator_plan());
    owner.state = State::Resumed;
    owner.thread = Some(THREAD);
    owner.window_drawn = true;
    let package = owner.start.bind.package_name.clone();
    let resolve = |source: Option<u64>, code: i32, extra: bool| {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(ACTIVITY_TASK_MANAGER);
        w.handle(&mut objects, THREAD);
        w.string(&package).i32(-1).i32(1);
        Intent {
            component: Some((
                package.clone(),
                "org.fossify.math.activities.SettingsActivity".into(),
            )),
            content_user_hint: -2,
            ..Default::default()
        }
        .write(&mut w);
        w.i32(-1);
        match source {
            Some(token) => push_binder(&mut w, &mut objects, token),
            None => {
                w.i32(0x7362_2a85).i32(0).i64(0).i64(0).i32(0);
            }
        }
        w.i32(-1).i32(code).i32(0).i32(0).i32(0);
        if extra {
            objects.push(objects[0] + 24);
        }
        let call = Call {
            node: ACTIVITY_TASK_MANAGER_NODE,
            code: START_ACTIVITY,
            uid: UID,
            pid: PID,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &w.bytes,
            objects: &objects,
        };
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(ACTIVITY_TASK_MANAGER).unwrap();
        owner.private_start(&call, &mut request)
    };
    const NEW_TASK: i32 = 1 << 28;
    let (launch, wanted) = resolve(Some(ACTIVITY_TOKEN), 7, false).ok().unwrap();
    assert_eq!((launch.intent.flags & NEW_TASK, wanted), (0, Some(7)));
    let (launch, wanted) = resolve(None, 7, false).ok().unwrap();
    assert_eq!((launch.intent.flags & NEW_TASK, wanted), (NEW_TASK, None));
    // A token this session never gave is not the same as none.
    assert!(resolve(Some(ACTIVITY_TOKEN + 9), -1, false).is_err());
    assert!(resolve(None, -1, true).is_err());
}

#[test]
fn a_start_without_user_action_pauses_without_the_leave_hint() {
    const NO_USER_ACTION: i32 = 0x0004_0000;
    for (flags, expected) in [(0, true), (NO_USER_ACTION, false)] {
        let recorder = Recorder::default();
        let mut owner = ActivityAuthority::new(&recorder, captured_start());
        owner.thread = Some(THREAD);
        owner.state = State::Resumed;
        owner.window_drawn = true;
        let mut launch = Box::new(captured_start().launch);
        launch.intent.flags = flags;
        assert_eq!(owner.open(launch, None).ok(), Some(0));
        let items = recorder.sent.borrow();
        let paused = transaction::read_schedule(&items.last().unwrap().2.bytes).unwrap();
        assert!(matches!(
            paused.last(),
            Some(Item::Pause { finished: false, user_leaving, .. }) if *user_leaving == expected
        ));
    }
}

#[test]
fn calculator_visits_restore_main_and_reject_late_callbacks_after_splash() {
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, calculator_plan());
    owner.state = State::Resumed;
    owner.thread = Some(THREAD);
    let package = owner.start.bind.package_name.clone();
    let open = |owner: &mut ActivityAuthority<'_, Recorder>, token, class: &str| {
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(ACTIVITY_TASK_MANAGER);
        w.handle(&mut objects, THREAD);
        w.string(&package).i32(-1).i32(1);
        Intent {
            component: Some((package.clone(), class.to_owned())),
            content_user_hint: -2,
            ..Default::default()
        }
        .write(&mut w);
        w.i32(-1);
        push_binder(&mut w, &mut objects, token);
        w.i32(-1).i32(-1).i32(0).i32(0).i32(0);
        owner
            .answer(&Call {
                node: ACTIVITY_TASK_MANAGER_NODE,
                code: START_ACTIVITY,
                uid: UID,
                pid: PID,
                security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
                parcel: &w.bytes,
                objects: &objects,
            })
            .bytes
            .clone()
    };
    let draw = |owner: &mut ActivityAuthority<'_, Recorder>, node| {
        owner.oneway(&Call {
            node,
            code: WINDOW_DRAWN,
            uid: 1000,
            pid: 0,
            security_context: b"u:r:surfaceflinger:s0\0",
            parcel: &PID.to_le_bytes(),
            objects: &[],
        });
    };
    let splash = ACTIVITY_TOKEN;
    let main = handoff::NEXT;
    assert_eq!(
        open(
            &mut owner,
            splash,
            "org.fossify.math.activities.MainActivity"
        ),
        [0; 8]
    );
    assert_eq!(control(&mut owner, FINISH_ACTIVITY, splash, &[0, 0, 0]), 0);
    assert_eq!(control(&mut owner, ACTIVITY_PAUSED, splash, &[]), 0);
    control(&mut owner, ACTIVITY_RESUMED, main, &[0]);
    control(&mut owner, ACTIVITY_DESTROYED, splash, &[]);
    assert!(matches!(owner.handoff, handoff::Handoff::Complete(_)));
    assert_eq!(owner.state, State::Resumed);
    draw(&mut owner, main);
    assert!(owner.window_drawn);
    let original = owner.start.launch.clone();
    let mut retired = vec![splash];
    let mut expected_transfers = vec![(WindowChange::Replace, splash, main)];
    for (index, class) in [
        "org.fossify.math.activities.SettingsActivity",
        "org.fossify.commons.activities.AboutActivity",
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(open(&mut owner, main, class), [0; 8]);
        assert_eq!(control(&mut owner, ACTIVITY_PAUSED, main, &[]), 0);
        let child = owner.handoff.node();
        assert_eq!(child, main + 4 * (index as u64 + 1));
        assert_eq!(
            owner.start.launch.info.component.item.name.as_deref(),
            Some(class)
        );
        expected_transfers.push((WindowChange::Push, main, child));
        let sent = recorder.sent.borrow().len();
        for &old in &retired {
            // r1 answers that an Activity already gone finished.
            assert_eq!(control(&mut owner, FINISH_ACTIVITY, old, &[0, 0, 0]), 0);
            assert_eq!(control(&mut owner, ACTIVITY_PAUSED, old, &[]), EX_SECURITY);
            control(&mut owner, ACTIVITY_RESUMED, old, &[0]);
            control(&mut owner, ACTIVITY_STOPPED, old, &[0, 0, 0]);
            control(&mut owner, ACTIVITY_DESTROYED, old, &[]);
            draw(&mut owner, old);
        }
        assert!(!owner.window_drawn);
        assert_eq!(recorder.sent.borrow().len(), sent);
        assert_eq!(owner.handoff.node(), child);
        draw(&mut owner, child);
        assert!(owner.window_drawn);
        control(&mut owner, ACTIVITY_STOPPED, main, &[0, 0, 0]);
        assert_eq!(control(&mut owner, FINISH_ACTIVITY, child, &[0, 0, 0]), 0);
        let sent = recorder.sent.borrow().len();
        assert_eq!(control(&mut owner, ACTIVITY_PAUSED, child, &[]), 0);
        expected_transfers.push((WindowChange::Pop, child, main));
        let (resume, offsets) = transaction::schedule(&[Item::Resume {
            token: Token::Node(main),
            proc_state: -1,
            update_proc_state: false,
            forward: false,
            send_compat_fake_focus: false,
        }]);
        {
            let sent = recorder.sent.borrow();
            assert_eq!(sent[sent.len() - 2].1, transaction::SCHEDULE_TRANSACTION);
            assert_eq!(sent[sent.len() - 2].2.bytes, resume);
            assert_eq!(sent[sent.len() - 2].2.offsets, offsets);
        }
        assert_eq!(recorder.sent.borrow().len(), sent + 2);
        control(&mut owner, ACTIVITY_RESUMED, main, &[0]);
        let sent = recorder.sent.borrow().len();
        for &old in &retired {
            control(&mut owner, ACTIVITY_DESTROYED, old, &[]);
        }
        draw(&mut owner, child);
        assert!(!owner.window_drawn);
        assert_eq!(recorder.sent.borrow().len(), sent);
        assert!(matches!(owner.handoff, handoff::Handoff::Restoring { .. }));
        control(&mut owner, ACTIVITY_DESTROYED, child, &[]);
        assert!(matches!(owner.handoff, handoff::Handoff::Complete(_)));
        assert_eq!(owner.start.launch, original);
        assert_eq!(owner.handoff.node(), main);
        assert_eq!(owner.state, State::Resumed);
        draw(&mut owner, main);
        assert!(owner.window_drawn);
        retired.push(child);
    }
    assert_eq!(*recorder.transfers.borrow(), expected_transfers);
}

#[test]
fn calculator_resolves_a_second_private_launch_without_retiring_the_caller() {
    let trace =
        include_str!("../../../../../tests/fixtures/quickcore/activity/calculator-picker.txt");
    let row = |id: &str| {
        let line = trace
            .lines()
            .find(|s| {
                s.starts_with("binder-capture ")
                    && field(s, "id") == Some(id)
                    && field(s, "dir") == Some("request")
            })
            .unwrap();
        (hex(field(line, "hex").unwrap()), objects(line))
    };
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, calculator_plan());
    owner.state = State::Resumed;
    owner.thread = Some(THREAD);
    let resolve = |owner: &ActivityAuthority<'_, Recorder>, id: &str, token| {
        let (original, objects) = row(id);
        let bytes = received_for(&original, &objects, token);
        let call = Call {
            node: ACTIVITY_TASK_MANAGER_NODE,
            code: START_ACTIVITY,
            uid: UID,
            pid: PID,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &bytes,
            objects: &objects,
        };
        let mut request = Reader::with_objects(&bytes, &objects);
        request.interface(ACTIVITY_TASK_MANAGER).unwrap();
        owner.private_launch(&call, &mut request)
    };
    owner.start.launch = *resolve(&owner, "14", ACTIVITY_TOKEN).ok().unwrap();
    owner.handoff = handoff::Handoff::Complete(handoff::NEXT);
    owner.window_drawn = true;
    // The one that is gone opens it from nowhere, as in Android 15.
    let gone = resolve(&owner, "37", ACTIVITY_TOKEN).ok().unwrap();
    assert_eq!(gone.intent.flags & (1 << 28), 1 << 28);
    assert!(resolve(&owner, "37", handoff::NEXT + 4).is_err());
    let projection = resolve(&owner, "37", handoff::NEXT).expect("private destination");
    let reference = transaction::read_schedule(&row("42").0).unwrap();
    let Item::Launch(expected) = &reference[0] else {
        panic!()
    };
    assert_eq!(projection.intent, expected.intent);
    let mut info = expected.info.clone();
    info.component.application = projection.info.component.application.clone();
    assert_eq!(projection.info, info);
    assert_eq!(projection.referrer, expected.referrer);
    assert_eq!(projection.proc_state, expected.proc_state);
    assert_eq!(owner.state, State::Resumed);
    assert!(owner.window_drawn && recorder.sent.borrow().is_empty());
    let (request, objects) = row("37");
    let bytes = received_for(&request, &objects, handoff::NEXT);
    let start = Call {
        node: ACTIVITY_TASK_MANAGER_NODE,
        code: START_ACTIVITY,
        pid: PID,
        uid: UID,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &bytes,
        objects: &objects,
    };
    assert_eq!(owner.answer(&start).bytes, [0; 8]);
    assert_eq!(owner.state, State::Pausing);
    assert_eq!(
        without_token(&recorder.sent.borrow()[0].2.bytes),
        without_token(&row("38").0)
    );
    assert_eq!(control(&mut owner, ACTIVITY_PAUSED, handoff::NEXT, &[]), 0);
    let child = owner.handoff.node();
    assert_eq!(child, handoff::NEXT + 4);
    assert_eq!(owner.start.launch.intent, projection.intent);
    assert_eq!(owner.start.launch.info, projection.info);
    assert_eq!(
        recorder.transfers.borrow().as_slice(),
        &[(WindowChange::Push, handoff::NEXT, child)]
    );
    owner.window_drawn(PID);
    control(&mut owner, ACTIVITY_STOPPED, handoff::NEXT, &[1, 0, 0, 0]);
    assert_eq!(control(&mut owner, FINISH_ACTIVITY, child, &[0, 0, 0]), 0);
    assert_eq!(control(&mut owner, ACTIVITY_PAUSED, child, &[]), 0);
    control(&mut owner, ACTIVITY_RESUMED, handoff::NEXT, &[0]);
    control(&mut owner, ACTIVITY_DESTROYED, child, &[]);
    owner.window_drawn(PID);
    assert_eq!(owner.handoff.node(), handoff::NEXT);
    assert_eq!(owner.answer(&start).bytes, [0; 8]);
    assert_eq!(control(&mut owner, ACTIVITY_PAUSED, handoff::NEXT, &[]), 0);
    assert_ne!(child, owner.handoff.node());
    assert_ne!(control(&mut owner, ACTIVITY_PAUSED, child, &[]), 0);
}

#[test]
fn calculator_handoff_uses_original_requests_and_separate_tokens() {
    let trace =
        include_str!("../../../../../tests/fixtures/quickcore/activity/calculator-handoff.txt");
    let row = |id: u32| {
        let line = trace
            .lines()
            .find(|s| {
                s.starts_with("binder-capture ")
                    && field(s, "id") == Some(id.to_string().as_str())
                    && field(s, "dir") == Some("request")
            })
            .unwrap();
        (hex(field(line, "hex").unwrap()), objects(line))
    };
    let plan = calculator_plan();
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, plan);
    owner.thread = Some(THREAD);
    owner.state = State::Resumed;
    let request = |id, token| {
        let (bytes, objects) = row(id);
        Parcel::new(received_for(&bytes, &objects, token), objects)
    };
    let start = request(14, ACTIVITY_TOKEN);
    let call = Call {
        node: ACTIVITY_TASK_MANAGER_NODE,
        code: START_ACTIVITY,
        uid: UID,
        pid: PID,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &start.bytes,
        objects: &start.offsets,
    };
    #[track_caller]
    fn rejected(answer: Parcel) {
        assert_ne!(Reader::new(&answer.bytes).i32().unwrap(), 0);
    }
    let wrong = request(14, handoff::NEXT);
    let mut trailing = start.bytes.clone();
    trailing.extend_from_slice(&0i32.to_le_bytes());
    rejected(owner.answer(&Call {
        parcel: &trailing,
        ..call
    }));
    for invalid in [
        Call {
            objects: &[],
            ..call
        },
        Call {
            security_context: b"",
            ..call
        },
        Call {
            uid: UID + 1,
            ..call
        },
        Call {
            parcel: &wrong.bytes,
            ..call
        },
    ] {
        rejected(owner.answer(&invalid));
    }
    owner.thread = Some(THREAD + 1);
    rejected(owner.answer(&call));
    owner.thread = Some(THREAD);
    assert!(recorder.sent.borrow().is_empty());
    assert_eq!(owner.answer(&call).bytes, [0; 8]);
    // Another start waits for the first one. The capture has only one.
    let sent = recorder.sent.borrow().len();
    assert_eq!(owner.answer(&call).bytes, [0; 8]);
    assert_eq!(recorder.sent.borrow().len(), sent);
    assert_eq!(owner.task.deferred.len(), 1);
    owner.task.deferred.clear();
    assert_eq!(owner.state, State::Pausing);
    for (id, code, token, oneway) in [
        (16, FINISH_ACTIVITY, ACTIVITY_TOKEN, false),
        (17, ACTIVITY_RESUMED, ACTIVITY_TOKEN, true),
        (18, ACTIVITY_TOP_RESUMED_STATE_LOST, ACTIVITY_TOKEN, false),
        (19, ACTIVITY_PAUSED, ACTIVITY_TOKEN, false),
        (28, ACTIVITY_RESUMED, handoff::NEXT, true),
        (30, ACTIVITY_DESTROYED, ACTIVITY_TOKEN, true),
    ] {
        let parcel = request(id, token);
        let action = Call {
            node: CONTROLLER_NODE,
            code,
            pid: if oneway { 0 } else { PID },
            parcel: &parcel.bytes,
            objects: &parcel.offsets,
            ..call
        };
        if oneway {
            owner.oneway(&action);
        } else {
            let answer = owner.answer(&action);
            assert_eq!(
                answer.bytes,
                if id == 16 {
                    [0i32, 1]
                        .into_iter()
                        .flat_map(i32::to_le_bytes)
                        .collect::<Vec<_>>()
                } else {
                    vec![0; 4]
                }
            );
            if id == 16 {
                let sent = recorder.sent.borrow().len();
                // Repeating it is accepted and has no second effect.
                assert_eq!(owner.answer(&action).bytes, answer.bytes);
                assert_eq!(recorder.sent.borrow().len(), sent);
            }
        }
    }
    assert_eq!(owner.state, State::Resumed);
    assert!(matches!(owner.handoff, handoff::Handoff::Complete(_)));
    let sent = recorder.sent.borrow();
    assert_eq!(sent.len(), 4);
    for (i, id) in [15, 20, 21, 29].into_iter().enumerate() {
        let actual = without_token(&sent[i].2.bytes);
        let reference = without_token(&row(id).0);
        if id == 20 {
            let (Item::Launch(a), Item::Launch(b)) = (&actual[0], &reference[0]) else {
                panic!()
            };
            assert_eq!(a.intent, b.intent);
            // The reference install uses another randomized code path and clock.
            // Compare the Activity projection with the same embedded app.
            let mut expected = b.info.clone();
            expected.component.application = a.info.component.application.clone();
            assert_eq!(a.info, expected);
            assert_eq!(a.referrer, b.referrer);
            assert_eq!(a.proc_state, b.proc_state);
            assert_eq!(actual[1..], reference[1..]);
        } else {
            assert_eq!(actual, reference);
        }
    }
    drop(sent);
    owner.finish().unwrap();
    let old = request(19, ACTIVITY_TOKEN);
    rejected(owner.answer(&Call {
        node: CONTROLLER_NODE,
        code: ACTIVITY_PAUSED,
        parcel: &old.bytes,
        objects: &old.offsets,
        ..call
    }));
    let paused = request(19, handoff::NEXT);
    assert_eq!(
        owner
            .answer(&Call {
                node: CONTROLLER_NODE,
                code: ACTIVITY_PAUSED,
                parcel: &paused.bytes,
                objects: &paused.offsets,
                ..call
            })
            .bytes,
        [0; 4]
    );
    for token in [ACTIVITY_TOKEN, handoff::NEXT] {
        let gone = request(30, token);
        owner.oneway(&Call {
            node: CONTROLLER_NODE,
            pid: 0,
            code: ACTIVITY_DESTROYED,
            parcel: &gone.bytes,
            objects: &gone.offsets,
            ..call
        });
        assert_eq!(owner.state == State::Destroyed, token == handoff::NEXT);
    }
    assert!(owner.drained().is_ok());
}

#[test]
fn one_way_notifications_require_the_private_sender_not_a_synchronous_pid() {
    let app = Recorder::default();
    let mut owner = ActivityAuthority::new(&app, captured_start());
    owner.state = State::Resumed;
    let request = Call {
        node: facades::VOICE_INTERACTION_NODE,
        pid: 0,
        uid: UID,
        code: 51,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &[],
        objects: &[],
    };
    assert!(owner.session_notification(&request));
    assert!(!owner.session_client(&request));
    assert!(!owner.session_notification(&Call {
        pid: PID,
        ..request
    }));
    assert!(!owner.session_notification(&Call {
        uid: UID + 1,
        ..request
    }));
    assert!(!owner.session_notification(&Call {
        security_context: b"",
        ..request
    }));
    owner.state = State::Destroyed;
    assert!(!owner.session_notification(&request));
}

#[test]
fn additional_launch_requires_session_identity_before_lifecycle_policy() {
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.state = State::Resumed;
    owner.thread = Some(THREAD);
    owner.window_drawn = true;
    let mut args = Writer::default();
    args.interface(ACTIVITY_TASK_MANAGER);
    let call = Call {
        node: ACTIVITY_TASK_MANAGER_NODE,
        code: START_ACTIVITY,
        uid: UID,
        pid: PID,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &args.bytes,
        objects: &[],
    };
    let status = |p: Parcel| Reader::new(&p.bytes).i32().unwrap();
    assert_eq!(
        status(owner.answer(&Call {
            security_context: b"",
            ..call
        })),
        EX_SECURITY
    );
    assert_eq!(
        status(owner.answer(&Call {
            pid: PID + 1,
            ..call
        })),
        EX_SECURITY
    );
    // After first draw a valid session can request a visit. An empty
    // request is malformed, also in the middle of a transition.
    assert_eq!(status(owner.answer(&call)), EX_BAD_PARCELABLE);
    owner.handoff = handoff::Handoff::Retiring;
    assert_eq!(status(owner.answer(&call)), EX_BAD_PARCELABLE);
    assert_eq!(owner.state, State::Resumed);
    assert!(recorder.sent.borrow().is_empty());
    // While the session ends, r1 aborts the start instead of failing the app.
    owner.state = State::Pausing;
    owner.drain = Some(Drain {
        reader: std::fs::File::open("/dev/null").unwrap().into(),
        timeout: Duration::ZERO,
        deadline: Some(Instant::now()),
    });
    assert_eq!(owner.answer(&call).bytes, [0, 0, 0, 0, 102, 0, 0, 0]);
}

fn control(owner: &mut ActivityAuthority<'_, Recorder>, code: u32, node: u64, tail: &[i32]) -> i32 {
    let mut request = Writer::default();
    let mut objects = Vec::new();
    request.interface(CLIENT_CONTROLLER);
    push_binder(&mut request, &mut objects, node);
    for &n in tail {
        request.i32(n);
    }
    let sync = matches!(
        code,
        ACTIVITY_PAUSED
            | FINISH_ACTIVITY
            | GET_DISPLAY_ID
            | SET_TASK_DESCRIPTION
            | WILL_ACTIVITY_BE_VISIBLE
            | GET_CALLING_ACTIVITY
            | SET_REQUESTED_ORIENTATION
            | GET_REQUESTED_ORIENTATION
            | OVERRIDE_PENDING_TRANSITION
    );
    let call = Call {
        node: CONTROLLER_NODE,
        pid: if sync { PID } else { 0 },
        uid: UID,
        code,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &request.bytes,
        objects: &objects,
    };
    if sync {
        Reader::new(&owner.answer(&call).bytes).i32().unwrap()
    } else {
        owner.oneway(&call);
        0
    }
}

#[test]
fn a_visit_waits_for_stop_and_resumes_the_live_instance_without_relaunching_it() {
    let parent = ACTIVITY_TOKEN;
    let child = handoff::NEXT + 4;
    for (close, fail) in [(false, false), (true, false), (false, true)] {
        let recorder = Recorder {
            reject_change: fail,
            ..Default::default()
        };
        let mut owner = ActivityAuthority::new(&recorder, captured_start());
        owner.thread = Some(THREAD);
        owner.state = State::Pausing;
        owner.window_drawn = true;
        let mut launch = owner.start.launch.clone();
        let ident = launch.ident;
        launch.ident += 1;
        owner.handoff = handoff::Handoff::Pushing {
            request: None,
            parent,
            child,
            launch: Box::new(launch),
        };
        let result = control(&mut owner, ACTIVITY_PAUSED, parent, &[]);
        if fail {
            assert_eq!(result, EX_ILLEGAL_STATE);
            assert_eq!(owner.state, State::Lost);
            assert!(recorder.sent.borrow().is_empty());
            continue;
        }
        assert_eq!(result, 0);
        assert!(!owner.window_drawn);
        assert_eq!(owner.start.launch.ident, ident + 1);
        control(&mut owner, ACTIVITY_STOPPED, parent, &[0, 0, 0]);
        owner.window_drawn(PID);
        owner.window_drawn(PID);
        let schedules = || {
            recorder
                .sent
                .borrow()
                .iter()
                .filter(|(_, code, _)| *code == transaction::SCHEDULE_TRANSACTION)
                .map(|(_, _, p)| transaction::read_schedule(&p.bytes).unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(schedules().len(), 3);
        assert!(matches!(schedules()[2].as_slice(), [Item::Stop { .. }]));
        for (token, tail) in [
            (child, &[0, 0, 0][..]),
            (parent, &[1, 8, 0, 0, 0]),
            (parent, &[0, 1, 0]),
            (parent, &[0, 0, 0, 0]),
            (parent, &[1, 4, 0x4c444e42, 10, 0, 0]),
        ] {
            control(&mut owner, ACTIVITY_STOPPED, token, tail);
            assert_eq!(schedules().len(), 3);
        }
        control(&mut owner, ACTIVITY_STOPPED, parent, &[1, 0, 0, 0]);
        if close {
            owner.finish().unwrap();
            assert_eq!(control(&mut owner, ACTIVITY_PAUSED, child, &[]), 0);
            control(&mut owner, ACTIVITY_DESTROYED, parent, &[]);
            assert_eq!(owner.state, State::Destroying);
            control(&mut owner, ACTIVITY_DESTROYED, child, &[]);
            assert_eq!(owner.state, State::Destroying);
            control(&mut owner, ACTIVITY_DESTROYED, parent, &[]);
            assert_eq!(owner.state, State::Destroyed);
            assert_eq!(recorder.transfers.borrow().len(), 1);
            continue;
        }
        assert_eq!(control(&mut owner, FINISH_ACTIVITY, child, &[0, 0, 0]), 0);
        // Finishing twice changes nothing.
        let sent = schedules().len();
        assert_eq!(control(&mut owner, FINISH_ACTIVITY, child, &[0, 0, 0]), 0);
        assert_eq!(schedules().len(), sent);
        assert_eq!(control(&mut owner, ACTIVITY_PAUSED, child, &[]), 0);
        assert_eq!(owner.start.launch.ident, ident);
        assert_eq!(owner.handoff.node(), parent);
        assert_eq!(
            recorder.transfers.borrow()[1],
            (WindowChange::Pop, child, parent)
        );
        assert!(matches!(
            schedules()[4].as_slice(),
            [Item::Resume { forward: false, .. }]
        ));
        control(&mut owner, ACTIVITY_DESTROYED, child, &[]);
        assert_eq!(schedules().len(), 6);
        control(&mut owner, ACTIVITY_RESUMED, parent, &[0]);
        control(&mut owner, ACTIVITY_RESUMED, parent, &[0]);
        assert_eq!(schedules().len(), 7);
        assert!(matches!(
            schedules()[6].as_slice(),
            [Item::Destroy { finished: true, .. }]
        ));
        control(&mut owner, ACTIVITY_DESTROYED, child, &[]);
        assert!(matches!(owner.handoff, handoff::Handoff::Initial));
        assert_eq!(owner.state, State::Resumed);
    }
}

/// r1 answers a request to the settings when the user leaves them, and the
/// access to all files reaches an app that is open.
#[test]
fn the_settings_answer_when_the_user_is_back_with_what_was_allowed() {
    use crate::android::package::permission_decl::test_manifest;
    use crate::android::permissions::{
        decisions::{Decision, Decisions},
        requests::ALL_FILES,
    };
    use crate::platforms::window_actions::WindowActions;
    use std::sync::Mutex;
    for (wanted, choice, reachable) in [
        (Some(9), Some(Decision::Allow), true),
        (None, Some(Decision::Allow), true),
        (Some(9), Some(Decision::Allow), false),
        (Some(9), Some(Decision::Deny), true),
        (Some(9), None, true),
    ] {
        let recorder = Recorder::default();
        let mut owner = ActivityAuthority::new(&recorder, captured_start());
        let _drain = owner.arm_finish(Duration::from_secs(9)).unwrap();
        owner.state = State::Resumed;
        owner.thread = Some(THREAD);
        let package = owner.start.bind.package_name.clone();
        let platform = test_manifest("android", 35, &[], &[(ALL_FILES, 0x442)]);
        let app = test_manifest(&package, 35, &[ALL_FILES], &[]);
        let mut permissions = Permissions::new(&platform).unwrap();
        permissions.install(UID, &app, None, || Ok(vec![])).unwrap();
        permissions.apply(UID, &Decisions::of(&[])).unwrap();
        owner.start.permissions = permissions;
        owner.start.user_choices.store = Some(ChoiceStore {
            load: Box::new(move || {
                Ok(Decisions::of(
                    &choice
                        .map(|d| (ALL_FILES, d))
                        .into_iter()
                        .collect::<Vec<_>>(),
                ))
            }),
            save: Box::new(|_, _| panic!("nothing to save")),
        });
        let opened = Arc::new(Mutex::new(0));
        let count = opened.clone();
        owner.start.open_storage = Some(Box::new(move || {
            *count.lock().unwrap() += 1;
            reachable
                .then_some(())
                .ok_or(io::ErrorKind::PermissionDenied.into())
        }));
        let (mut actions, window) = WindowActions::pair().unwrap();
        window.send(&[1]).unwrap();
        assert!(actions.open_settings(&package).unwrap());
        owner.start.actions = Some(actions);
        let token = owner.token();
        owner.away = Some((token, wanted));

        // The user is still there: the app hears nothing and has nothing.
        owner.event_source().unwrap();
        assert!(recorder.sent.borrow().is_empty());
        assert!(!owner.start.permissions.all_files(UID));

        window.send(&[3]).unwrap();
        owner.event_source().unwrap();
        let allowed = choice == Some(Decision::Allow);
        assert_eq!(*opened.lock().unwrap(), u32::from(allowed));
        assert_eq!(owner.start.permissions.all_files(UID), allowed && reachable);
        let sent = recorder.sent.borrow();
        let item = match wanted {
            Some(request) => Item::Result {
                token,
                result: transaction::ActivityResult {
                    who: None,
                    request,
                    code: 0,
                    data: None,
                },
            },
            None => Item::NoResults { token },
        };
        let (expected, _) = transaction::schedule(std::slice::from_ref(&item));
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].2.bytes, expected);
        assert!(owner.away.is_none());
    }
}

#[test]
fn web_view_requires_the_active_token_and_never_pushes_a_private_activity() {
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.state = State::Resumed;
    owner.thread = Some(THREAD);
    owner.window_drawn = true;
    let package = owner.start.bind.package_name.clone();
    let token = handoff::NEXT;
    owner.handoff = handoff::Handoff::Visiting {
        request: None,
        parent: ACTIVITY_TOKEN,
        child: token,
        launch: Box::new(owner.start.launch.clone()),
        phase: handoff::Visit::Stopped,
    };
    let mut send = |caller, target, flags, appended, locale: Option<&str>| {
        let mut w = Writer::default();
        let mut offsets = Vec::new();
        w.handle(&mut offsets, THREAD);
        w.string(&package).i32(-1).i32(1);
        if let Some(pkg) = locale {
            w.string8(Some("android.settings.APP_LOCALE_SETTINGS"));
            w.i32(2);
            w.string8(Some(&format!("package:{pkg}")));
        } else {
            w.string8(Some("android.intent.action.VIEW"));
            w.i32(1);
            w.string8(Some("https://example.org/path"));
        }
        w.i32(-1).i32(-1).i32(flags).i32(0).i32(-1).i32(-1);
        w.i32(0).i32(0).i32(0).i32(0).i32(-2).i32(-1).i32(0);
        w.i32(-1);
        push_binder(&mut w, &mut offsets, target);
        w.i32(-1).i32(-1).i32(0).i32(0).i32(0);
        if appended {
            w.i32(1);
        }
        let call = Call {
            node: ACTIVITY_TASK_MANAGER_NODE,
            code: START_ACTIVITY,
            uid: UID,
            pid: caller,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &w.bytes,
            objects: &offsets,
        };
        owner.start_activity(&call, &mut Reader::with_objects(call.parcel, call.objects))
    };
    assert!(send(PID + 1, token, 0, false, None).is_err());
    // A covered Activity is still a live caller. A foreign token is not.
    assert_eq!(send(PID, ACTIVITY_TOKEN, 0, false, None).ok(), Some(-91));
    assert!(send(PID, token + 4, 0, false, None).is_err());
    assert_eq!(send(PID, token, 1, false, None).ok(), Some(-91));
    assert!(send(PID, token, 0, true, None).is_err());
    assert_eq!(send(PID, token, 0, false, None).ok(), Some(-91));
    assert_eq!(send(PID, token, 0x1000_0000, false, None).ok(), Some(-91));
    assert!(send(PID, token, 0, false, Some("other.package")).is_err());
    assert_eq!(send(PID, token, 1, false, Some(&package)).ok(), Some(-91));
    assert_eq!(send(PID, token, 0, false, Some(&package)).ok(), Some(-91));
    assert_eq!(owner.handoff.node(), token);
    assert_eq!(owner.state, State::Resumed);
    assert!(recorder.sent.borrow().is_empty());
}

#[cfg(feature = "keystore")]
#[test]
fn language_selection_is_bound_to_the_resumed_token_and_advertised_list() {
    use crate::platforms::window_actions::WindowActions;
    use std::sync::{Arc, Mutex};
    for (index, stale, expected) in [
        (1u16, false, Some("pt-BR")),
        (0, false, Some("")),
        (1, true, None),
        (2, false, None),
        (u16::MAX, false, None),
    ] {
        let recorder = Recorder::default();
        let mut owner = ActivityAuthority::new(&recorder, captured_start());
        let _finish = owner.arm_finish(Duration::from_secs(1)).unwrap();
        owner.state = State::Resumed;
        let saved = Arc::new(Mutex::new(None));
        let result = saved.clone();
        owner.start.languages = Some(AppLanguages {
            selected: None,
            inherited: "en-US".into(),
            force_rtl: false,
            choices: Box::new(|| panic!("must use the offered list")),
            save: Box::new(move |tag| {
                *result.lock().unwrap() = Some(tag.to_owned());
                Ok(())
            }),
        });
        let (mut actions, window) = WindowActions::pair().unwrap();
        let choices = vec!["pt-BR".to_owned()];
        window.send(&[1]).unwrap();
        assert!(actions.choose_language(0, &choices).unwrap());
        let token = if stale {
            Token::Node(handoff::NEXT)
        } else {
            owner.token()
        };
        owner.picker = Some((token, choices));
        owner.start.actions = Some(actions);
        window.send(&index.to_be_bytes()).unwrap();
        let receipt = owner.event_source();
        if index == 2 {
            assert!(matches!(receipt,Err(e) if e.kind()==io::ErrorKind::InvalidData));
        } else {
            receipt.unwrap();
        }
        assert_eq!(saved.lock().unwrap().as_deref(), expected);
        assert!(owner.picker.is_none());
    }
}

#[test]
fn a_new_language_relaunches_the_activity_or_reaches_the_one_that_handles_it() {
    // locale and layoutDirection, as an app that swaps its own resources.
    for (handled, relaunch) in [(0, true), (0x4, true), (0x2004, false)] {
        let recorder = Recorder::default();
        let mut owner = ActivityAuthority::new(&recorder, captured_start());
        owner.state = State::Resumed;
        owner.window_drawn = true;
        owner.thread = Some(THREAD);
        owner.start.launch.info.config_changes = handled;
        assert!(owner.change_language("ar").is_err()); // No declared languages.
        owner.start.languages = Some(AppLanguages {
            selected: None,
            inherited: "en-US".into(),
            force_rtl: false,
            choices: Box::new(|| Ok(Vec::new())),
            save: Box::new(|_| Ok(())),
        });
        let before = owner.start.bind.config.clone();
        let sequence = owner.start.launch.override_config.seq;
        assert!(owner.change_language("").is_ok());
        assert!(owner.change_language("pt_BR").is_err());
        assert!(recorder.sent.borrow().is_empty() && recorder.languages.borrow().is_empty());

        assert!(owner.change_language("ar").is_ok());
        let global = &owner.start.bind.config;
        assert_eq!(global.locales, "ar,en-US");
        assert_eq!(global.screen_layout & 0xc0, 0x80);
        assert_eq!(global.seq, before.seq + 1);
        assert_eq!(&owner.start.launch.config, global);
        let activity = &owner.start.launch.override_config;
        assert_eq!(
            (activity.locales.as_str(), activity.seq),
            ("ar,en-US", sequence + 1)
        );
        assert_eq!(
            recorder.languages.borrow().as_slice(),
            &[(
                owner.handoff.node(),
                "ar,en-US".into(),
                global.seq,
                sequence + 1,
            )]
        );
        let sent = recorder.sent.borrow();
        let items: Vec<_> = sent
            .iter()
            .flat_map(|(_, _, p)| transaction::read_schedule(&p.bytes).unwrap())
            .collect();
        assert!(matches!(&items[0], Item::Configuration { config, .. } if **config == *global));
        if relaunch {
            assert!(
                matches!(&items[1], Item::Relaunch { changes: 0x2004, config, global: g, .. }
                if **config == *activity && **g == *global)
            );
            assert!(matches!(items[2], Item::Resume { .. }));
        } else {
            assert!(
                matches!(&items[1], Item::ActivityConfiguration { config, .. }
                if **config == *activity)
            );
            assert_eq!(items.len(), 2);
        }
        assert_eq!(owner.window_drawn, !relaunch);
        // Back to the languages of the system.
        drop(sent);
        assert!(owner.change_language("").is_ok());
        assert_eq!(owner.start.bind.config.locales, "en-US");
        assert_eq!(owner.start.bind.config.screen_layout, before.screen_layout);
    }
}

#[test]
fn a_new_window_size_relaunches_only_past_a_size_the_resources_tell_apart() {
    // screenSize|orientation, and all that a size can change.
    let declared = 0x480;
    // SizeConfigurationBuckets with a layout for 400 dp of height.
    let tall = [2, 1, 400];
    for (handled, buckets, size, relaunch) in [
        (0, None, [1080, 1300], Some(0x500)),
        (0, Some(&[0][..]), [1080, 1300], None),
        (0, Some(&tall[..]), [1080, 1300], None),
        (0, Some(&tall[..]), [1080, 1000], Some(0x580)),
        // A small screen where there was a normal one always counts.
        (declared, Some(&tall[..]), [1080, 1000], Some(0x580)),
        (declared | 0x100, Some(&tall[..]), [1080, 1000], None),
        (declared, None, [1080, 1000], Some(0xd80)),
        (declared | 0x900, None, [1080, 1000], None),
    ] {
        let recorder = Recorder::default();
        let mut start = captured_start();
        let mut global = start.bind.config.clone();
        global.locales = "en-US".into();
        let display = crate::android::display::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let layout = display.fullscreen(global, 7).unwrap();
        start.launch.window = layout.window_info();
        start.launch.config = layout.global.clone();
        start.launch.override_config = layout.activity;
        start.launch.info.config_changes = handled;
        start.bind.config = layout.global.clone();
        let mut owner = ActivityAuthority::new(&recorder, start);
        owner.state = State::Resumed;
        owner.window_drawn = true;
        owner.thread = Some(THREAD);
        let node = owner.handoff.node();
        if let Some(words) = buckets {
            let mut writer = Writer::default();
            let mut objects = Vec::new();
            push_binder(&mut writer, &mut objects, node);
            writer.i32(1);
            words.iter().for_each(|word| {
                writer.i32(*word);
            });
            let bytes = writer.bytes;
            let call = Call {
                node: CONTROLLER_NODE,
                code: REPORT_SIZE_CONFIGURATIONS,
                uid: UID,
                pid: PID,
                security_context: b"",
                parcel: &bytes,
                objects: &objects,
            };
            let mut request = Reader::with_objects(&bytes, &objects);
            assert!(owner.size_buckets(&call, &mut request).is_ok());
        }
        assert!(owner.change_size([1080, 2400], false).is_ok());
        assert!(recorder.sizes.borrow().is_empty());
        assert!(owner.change_size(size, false).is_ok());
        assert_eq!(recorder.sizes.borrow().as_slice(), &[(node, size, 8)]);
        // The session keeps the display and the Activity has the window.
        assert_eq!(owner.start.bind.config, layout.global);
        let activity = owner.start.launch.override_config.clone();
        let bounds = activity.window.bounds;
        assert_eq!([bounds.right, bounds.bottom], size);
        assert_eq!(activity.window.max_bounds, layout.global.window.bounds);
        assert_eq!(owner.start.launch.window.task_bounds, bounds);
        let sent = recorder.sent.borrow();
        let items = transaction::read_schedule(&sent[0].2.bytes).unwrap();
        // r1 `WindowProcessController`: the process follows its Activity, with
        // a sequence of its own, and hears of it first.
        let process = match &items[0] {
            Item::Configuration { config, .. } => config,
            Item::Relaunch { global, .. } => global,
            other => panic!("{size:?}: {other:?}"),
        };
        assert_eq!(process.window.bounds, bounds);
        assert_eq!(process.window.max_bounds, layout.global.window.bounds);
        assert_eq!(process.screen_width_dp, activity.screen_width_dp);
        assert_eq!(process.window.activity_type, layout.global.window.activity_type);
        assert_eq!(process.seq, layout.global.seq + 1);
        match (items.last().unwrap(), relaunch) {
            (Item::Resume { .. }, Some(expected)) => match &items[0] {
                Item::Relaunch { changes, config, .. } => {
                    assert_eq!((*changes, &**config), (expected, &activity));
                }
                other => panic!("{size:?}: {other:?}"),
            },
            (Item::ActivityConfiguration { config, .. }, None) => assert_eq!(**config, activity),
            (other, _) => panic!("{size:?} {handled:#x}: {other:?}"),
        }
        assert_eq!(owner.window_drawn, relaunch.is_none());
        drop(sent);
        assert!(owner.change_size([1080, 2400], false).is_ok());
        let mut back = owner.start.launch.override_config.clone();
        back.seq = 7;
        assert_eq!(back.window.bounds, layout.global.window.bounds);
        assert_eq!(back.screen_layout, layout.global.screen_layout);
    }
}

#[test]
fn a_stopped_caller_reaches_the_new_language_when_it_returns() {
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    assert!(owner.reconfigure(9).is_none());
    owner
        .start
        .bind
        .config
        .apply_locales(Some("en-GB,en-US"), false)
        .unwrap();
    let Some(Item::Relaunch {
        changes, config, ..
    }) = owner.reconfigure(9)
    else {
        panic!("a caller with the old language must relaunch");
    };
    assert_eq!((changes, config.seq), (0x2004, 9));
    assert_eq!(config.locales, "en-GB,en-US");
    assert!(owner.reconfigure(9).is_none());
}

#[test]
fn a_requested_result_reaches_the_caller_before_it_resumes() {
    let (parent, child) = (ACTIVITY_TOKEN, handoff::NEXT + 4);
    let intent = Intent {
        action: Some("picked".into()),
        content_user_hint: -2,
        ..Default::default()
    };
    for (wanted, code, data) in [
        (Some(7), -1, true),
        (Some(0), 0, false),
        // Nobody asked: finishActivityResults has no resultTo.
        (None, -1, true),
    ] {
        let recorder = Recorder::default();
        let mut owner = ActivityAuthority::new(&recorder, captured_start());
        owner.thread = Some(THREAD);
        owner.state = State::Resumed;
        owner.window_drawn = true;
        owner.handoff = handoff::Handoff::Visiting {
            parent,
            child,
            launch: Box::new(owner.start.launch.clone()),
            phase: handoff::Visit::Stopped,
            request: wanted,
        };
        let caller = |owner: &ActivityAuthority<'_, Recorder>| {
            owner.result_caller(owner.handoff.node()).is_some()
        };
        assert_eq!(caller(&owner), wanted.is_some());
        let finish = |owner: &mut ActivityAuthority<'_, Recorder>, tail: i32| {
            let mut w = Writer::default();
            let mut objects = Vec::new();
            w.interface(CLIENT_CONTROLLER);
            push_binder(&mut w, &mut objects, child);
            w.i32(code).i32(i32::from(data));
            if data {
                intent.write(&mut w);
            }
            w.i32(tail);
            let reply = owner.answer(&Call {
                node: CONTROLLER_NODE,
                code: FINISH_ACTIVITY,
                uid: UID,
                pid: PID,
                security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
                parcel: &w.bytes,
                objects: &objects,
            });
            Reader::new(&reply.bytes).i32().unwrap()
        };
        assert_ne!(finish(&mut owner, 3), 0, "no such finishTask mode");
        assert_eq!(owner.state, State::Resumed);
        assert_eq!(finish(&mut owner, 0), 0);
        assert_eq!(control(&mut owner, ACTIVITY_PAUSED, child, &[]), 0);
        let token = Token::Node(parent);
        let mut items = Vec::new();
        if let Some(request) = wanted {
            items.push(Item::Result {
                token,
                result: transaction::ActivityResult {
                    who: None,
                    request,
                    code,
                    data: data.then(|| Box::new(intent.clone())),
                },
            });
        }
        items.push(Item::Resume {
            token,
            proc_state: -1,
            update_proc_state: false,
            forward: false,
            send_compat_fake_focus: false,
        });
        let (bytes, offsets) = transaction::schedule(&items);
        let sent = recorder.sent.borrow();
        let returned = &sent[sent.len() - 2].2;
        assert_eq!((&returned.bytes, &returned.offsets), (&bytes, &offsets));
    }
}

#[test]
fn an_undrawn_caller_is_covered_only_after_it_is_on_screen() {
    let notice = |owner: &mut ActivityAuthority<'_, Recorder>, node, uid, pid: u32| {
        owner.oneway(&Call {
            node,
            code: WINDOW_PRESENTED,
            uid,
            pid: 0,
            security_context: b"u:r:surfaceflinger:s0\0",
            parcel: &pid.to_le_bytes(),
            objects: &[],
        });
    };
    for fail in [false, true] {
        let recorder = Recorder {
            reject_change: fail,
            ..Default::default()
        };
        let mut owner = ActivityAuthority::new(&recorder, captured_start());
        owner.thread = Some(THREAD);
        owner.state = State::Pausing;
        let mut launch = owner.start.launch.clone();
        launch.ident += 1;
        owner.handoff = handoff::Handoff::Requested {
            launch: Box::new(launch),
            finishing: false,
            request: Some(3),
        };
        assert!(owner.will_be_visible(owner.handoff.node()));
        recorder.drawing.set(true);
        assert_eq!(control(&mut owner, ACTIVITY_PAUSED, ACTIVITY_TOKEN, &[]), 0);
        assert!(matches!(owner.handoff, handoff::Handoff::Covering { .. }));
        assert_eq!(recorder.transfers.take().len(), 1);
        recorder.drawing.set(false);
        // Another token, identity or process is not the presenter's word.
        notice(&mut owner, handoff::NEXT, 1000, PID);
        notice(&mut owner, ACTIVITY_TOKEN, UID, PID);
        notice(&mut owner, ACTIVITY_TOKEN, 1000, PID + 1);
        assert!(recorder.transfers.borrow().is_empty() && recorder.sent.borrow().is_empty());
        if fail {
            for attempt in 1..=8 {
                assert_eq!(owner.state, State::Pausing, "{attempt}");
                notice(&mut owner, ACTIVITY_TOKEN, 1000, PID);
            }
            assert_eq!(owner.state, State::Lost);
            continue;
        }
        notice(&mut owner, ACTIVITY_TOKEN, 1000, PID);
        let child = handoff::NEXT + 4;
        assert_eq!(
            recorder.transfers.borrow().as_slice(),
            &[(WindowChange::Push, ACTIVITY_TOKEN, child)]
        );
        assert_eq!(owner.state, State::Resumed);
        assert_eq!(owner.handoff.node(), child);
        assert!(owner.result_caller(owner.handoff.node()).is_some());
        // A late notice of the covered caller changes nothing.
        notice(&mut owner, ACTIVITY_TOKEN, 1000, PID);
        assert_eq!(recorder.transfers.borrow().len(), 1);
    }
}

/// One that opened another and finished, after it added a window that no frame
/// reached: the next one covers it instead of taking its place.
#[test]
fn an_activity_that_finishes_with_a_window_is_covered() {
    let recorder = Recorder {
        windowed: true,
        ..Default::default()
    };
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.thread = Some(THREAD);
    owner.state = State::Pausing;
    let mut launch = owner.start.launch.clone();
    launch.ident += 1;
    owner.handoff = handoff::Handoff::Requested {
        launch: Box::new(launch),
        finishing: true,
        request: None,
    };
    assert_eq!(control(&mut owner, ACTIVITY_PAUSED, ACTIVITY_TOKEN, &[]), 0);
    // Nothing says that it was presented, and nothing has to.
    let child = owner.handoff.node();
    assert_ne!(child, ACTIVITY_TOKEN);
    assert_eq!(
        recorder.transfers.borrow().as_slice(),
        &[
            (WindowChange::Replace, ACTIVITY_TOKEN, handoff::NEXT),
            (WindowChange::Push, ACTIVITY_TOKEN, child)
        ]
    );
    assert_eq!(owner.state, State::Resumed);
}

#[test]
fn equal_pending_intents_share_a_sender_that_cancel_retires() {
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.state = State::Resumed;
    let package = owner.start.bind.package_name.clone();
    const NO_CREATE: i32 = 1 << 29;
    const CANCEL: i32 = 1 << 28;
    const UPDATE: i32 = 1 << 27;
    const IMMUTABLE: i32 = 1 << 26;
    let own = (
        Some((package.clone(), "Receiver".to_owned())),
        package.clone(),
    );
    // The reply: an exception, or the node, zero for null.
    let ask = |owner: &mut ActivityAuthority<'_, Recorder>,
               name: &str,
               kind: i32,
               request: i32,
               intent: &Intent,
               flags: i32,
               pid: u32| {
        let mut w = Writer::default();
        w.interface(ACTIVITY_MANAGER);
        w.i32(kind).string(name).i32(-1);
        w.null_binder();
        w.i32(-1).i32(request).i32(1).i32(1);
        intent.write(&mut w);
        w.i32(-1).i32(flags).i32(0).i32(0);
        let reply = owner.answer(&Call {
            node: ACTIVITY_MANAGER_NODE,
            code: GET_INTENT_SENDER_WITH_FEATURE,
            uid: UID,
            pid,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &w.bytes,
            objects: &[],
        });
        let mut r = Reader::with_objects(&reply.bytes, &reply.offsets);
        match r.i32().unwrap() {
            0 => Ok(r.nullable_local_binder().unwrap().unwrap_or(0)),
            exception => Err(exception),
        }
    };
    let explicit = Intent {
        action: Some("dev.RING".into()),
        component: own.0.clone(),
        content_user_hint: -2,
        ..Default::default()
    };
    let mut get =
        |request, intent: &Intent, flags| ask(&mut owner, &package, 1, request, intent, flags, PID);
    assert_eq!(get(1, &explicit, NO_CREATE | IMMUTABLE), Ok(0));
    let first = get(1, &explicit, IMMUTABLE).unwrap();
    assert_eq!(first, FIRST_SENDER_NODE);
    // filterEquals: neither the flags nor a repeated package matter.
    let same = Intent {
        flags: 4,
        package: Some(own.1.clone()),
        ..explicit.clone()
    };
    assert_eq!(get(1, &same, UPDATE | IMMUTABLE), Ok(first));
    assert_eq!(get(1, &same, NO_CREATE | IMMUTABLE), Ok(first));
    assert_eq!(get(2, &explicit, IMMUTABLE), Ok(first + 1));
    let other = Intent {
        action: Some("dev.STOP".into()),
        ..explicit.clone()
    };
    assert_eq!(get(1, &other, IMMUTABLE), Ok(first + 2));
    assert_eq!(get(1, &explicit, CANCEL | IMMUTABLE), Ok(first + 3));

    assert_eq!(
        ask(&mut owner, "another.app", 1, 1, &explicit, 0, PID),
        Err(EX_SECURITY)
    );
    assert_eq!(
        ask(&mut owner, &package, 1, 1, &explicit, 0, PID + 1),
        Err(EX_SECURITY)
    );
    assert_eq!(
        ask(&mut owner, &package, 3, 1, &explicit, 0, PID),
        Err(EX_UNSUPPORTED_OPERATION)
    );
    assert_eq!(owner.reply_flags(first, PING), 0);
    assert_eq!(owner.reply_flags(first, 1), STATUS_CODE);
    assert_eq!(owner.reply_flags(first + 4, PING), STATUS_CODE);

    let mut w = Writer::default();
    let mut objects = Vec::new();
    w.interface(ACTIVITY_MANAGER);
    push_binder(&mut w, &mut objects, first + 3);
    let reply = owner.answer(&Call {
        node: ACTIVITY_MANAGER_NODE,
        code: CANCEL_INTENT_SENDER,
        uid: UID,
        pid: PID,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &w.bytes,
        objects: &objects,
    });
    assert_eq!(reply.bytes, [0; 4]);
    assert_eq!(
        ask(
            &mut owner,
            &package,
            1,
            1,
            &explicit,
            NO_CREATE | IMMUTABLE,
            PID
        ),
        Ok(0)
    );
}

#[test]
fn a_permission_request_answers_the_current_state_and_grants_nothing() {
    let who = "@android:requestPermissions:";
    let device = std::cell::Cell::new(0);
    let request = |package: Option<&str>, component: Option<(String, String)>, who: &str, code| {
        let recorder = Recorder::default();
        let mut owner = ActivityAuthority::new(&recorder, captured_start());
        owner.thread = Some(THREAD);
        owner.state = State::Resumed;
        // The second Activity asks while it is created, before a frame.
        owner.handoff = handoff::Handoff::AwaitingResume;
        let token = owner.handoff.node();
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(ACTIVITY_TASK_MANAGER);
        w.handle(&mut objects, THREAD);
        w.string(&owner.start.bind.package_name).i32(-1).i32(1);
        let intent = Intent {
            action: Some("android.content.pm.action.REQUEST_PERMISSIONS".into()),
            package: package.map(Into::into),
            component,
            content_user_hint: -2,
            ..Default::default()
        };
        intent.write(&mut w);
        w.bytes.truncate(w.bytes.len() - 8);
        let names = "android.content.pm.extra.REQUEST_PERMISSIONS_NAMES";
        let results = "android.content.pm.extra.REQUEST_PERMISSIONS_RESULTS";
        let asked = "android.permission.READ_MEDIA_IMAGES".to_owned();
        let mut extra = Writer::default();
        // Both extras as a real app sends them.
        extra.i32(2).string(names).i32(14).i32(1).string(&asked);
        extra
            .string("android.content.pm.extra.REQUEST_PERMISSIONS_DEVICE_ID")
            .i32(1)
            .i32(device.get());
        w.i32(extra.bytes.len() as i32).i32(0x4c44_4e42);
        w.bytes.extend(extra.bytes);
        w.i32(0).i32(-1);
        push_binder(&mut w, &mut objects, token);
        w.string(who).i32(code).i32(0).i32(0).i32(0);
        let reply = owner.answer(&Call {
            node: ACTIVITY_TASK_MANAGER_NODE,
            code: START_ACTIVITY,
            uid: UID,
            pid: PID,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &w.bytes,
            objects: &objects,
        });
        assert_eq!(owner.state, State::Resumed);
        assert!(matches!(owner.handoff, handoff::Handoff::AwaitingResume));
        let sent: Vec<_> = (recorder.sent.borrow().iter())
            .map(|(_, _, parcel)| parcel.bytes.clone())
            .collect();
        let expected = transaction::schedule(&[Item::Result {
            token: Token::Node(token),
            result: transaction::ActivityResult {
                who: Some(who.into()),
                request: code,
                code: -1,
                data: Some(Box::new(Intent {
                    action: intent.action.clone(),
                    content_user_hint: -2,
                    extras: Some(crate::android::binder::bundle::PrivateExtras::answers(
                        (names, &[asked]),
                        (results, &[-1]),
                    )),
                    ..Default::default()
                })),
            },
        }]);
        let status = Reader::new(&reply.bytes).i32().unwrap();
        (status, sent == [expected.0])
    };
    let controller = Some("com.android.permissioncontroller");
    assert_eq!(request(controller, None, who, 7), (0, true));
    assert_eq!(request(None, None, who, 7), (0, true));
    device.set(1);
    let (status, delivered) = request(None, None, who, 7);
    assert!(status != 0 && !delivered, "another device");
    device.set(0);
    let class = Some(("dev.app".to_owned(), "Main".to_owned()));
    for (status, delivered) in [
        request(controller, class, who, 7),
        request(controller, None, who, -1),
        request(controller, None, "@android:view:", 7),
    ] {
        assert_ne!(status, 0);
        assert!(!delivered);
    }
}

/// The last Activity, and one the app finishes under the one it opened.
#[test]
fn an_activity_finishes_from_any_place_of_the_task() {
    let sent = |recorder: &Recorder| -> Vec<Vec<u8>> {
        (recorder.sent.borrow().iter())
            .filter(|(_, code, _)| *code == transaction::SCHEDULE_TRANSACTION)
            .map(|(_, _, p)| p.bytes.clone())
            .collect()
    };
    let destroy = |node| {
        let token = Token::Node(node);
        let finished = true;
        transaction::schedule(&[Item::Destroy { token, finished }]).0
    };
    // Without a host window to close, the last one goes at once.
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.thread = Some(THREAD);
    owner.state = State::Resumed;
    owner.window_drawn = true;
    for _ in 0..2 {
        assert_eq!(
            control(&mut owner, FINISH_ACTIVITY, ACTIVITY_TOKEN, &[0, 0, 0]),
            0
        );
        assert_eq!(sent(&recorder).len(), 1);
    }
    assert_eq!(control(&mut owner, ACTIVITY_PAUSED, ACTIVITY_TOKEN, &[]), 0);
    assert_eq!(owner.state, State::Destroying);
    assert_eq!(sent(&recorder)[1], destroy(ACTIVITY_TOKEN));

    // Three in the task. The middle one finishes and owes the first a result.
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.thread = Some(THREAD);
    owner.state = State::Resumed;
    owner.window_drawn = true;
    let (middle, top) = (handoff::NEXT + 4, handoff::NEXT + 8);
    let launch = || Box::new(captured_start().launch);
    owner.ancestors.push((ACTIVITY_TOKEN, launch(), Some(7)));
    owner.handoff = handoff::Handoff::Visiting {
        parent: middle,
        child: top,
        launch: launch(),
        phase: handoff::Visit::Stopping,
        request: Some(9),
    };
    assert_eq!(control(&mut owner, FINISH_ACTIVITY, middle, &[5, 0, 0]), 0);
    // It still draws behind the one that covers it.
    assert!(sent(&recorder).is_empty());
    // The top one also asks, and waits for the same moment.
    assert_eq!(control(&mut owner, FINISH_ACTIVITY, top, &[3, 0, 0]), 0);
    assert!(sent(&recorder).is_empty());
    control(&mut owner, ACTIVITY_STOPPED, middle, &[0, 0, 0]);
    let items = sent(&recorder);
    assert_eq!(items[0], destroy(middle));
    let paused = transaction::read_schedule(&items[1]).unwrap();
    assert!(matches!(
        paused.last(),
        Some(Item::Pause { finished: true, .. })
    ));
    assert!(owner.ancestors.is_empty());
    control(&mut owner, ACTIVITY_DESTROYED, middle, &[]);
    assert_eq!(control(&mut owner, ACTIVITY_PAUSED, top, &[]), 0);
    // Only the result it asked for, with the code the middle one gave.
    let token = Token::Node(ACTIVITY_TOKEN);
    let expected = transaction::schedule(&[
        Item::Result {
            token,
            result: transaction::ActivityResult {
                who: None,
                request: 7,
                code: 5,
                data: None,
            },
        },
        Item::Resume {
            token,
            proc_state: -1,
            update_proc_state: false,
            forward: false,
            send_compat_fake_focus: false,
        },
    ]);
    assert_eq!(sent(&recorder)[2], expected.0);
    assert_eq!(
        recorder.transfers.borrow().as_slice(),
        &[(WindowChange::Pop, top, ACTIVITY_TOKEN)]
    );
    // A foreign token has nothing to finish.
    let before = sent(&recorder).len();
    assert_eq!(control(&mut owner, FINISH_ACTIVITY, 9999, &[0, 0, 0]), 0);
    assert_eq!(sent(&recorder).len(), before);
}

/// `finishAndRemoveTask` takes the task along only from its root.
#[test]
fn a_task_is_removed_from_its_root_or_with_any_activity() {
    let (middle, top) = (handoff::NEXT + 4, handoff::NEXT + 8);
    let gone = |token: u64, task: i32| {
        let recorder = Recorder::default();
        let mut owner = ActivityAuthority::new(&recorder, captured_start());
        owner.thread = Some(THREAD);
        owner.state = State::Resumed;
        owner.window_drawn = true;
        let launch = || Box::new(captured_start().launch);
        owner.ancestors.push((ACTIVITY_TOKEN, launch(), Some(7)));
        owner.handoff = handoff::Handoff::Visiting {
            parent: middle,
            child: top,
            launch: launch(),
            phase: handoff::Visit::Stopped,
            request: Some(9),
        };
        let status = control(&mut owner, FINISH_ACTIVITY, token, &[5, 0, task]);
        let sent = recorder.sent.borrow();
        let items: Vec<_> = (sent.iter())
            .filter(|(_, code, _)| *code == transaction::SCHEDULE_TRANSACTION)
            .flat_map(|(_, _, p)| transaction::read_schedule(&p.bytes).unwrap())
            .filter_map(|item| match item {
                Item::Destroy { token, .. } => Some((token, false)),
                Item::Pause { token, .. } => Some((token, true)),
                _ => None,
            })
            .collect();
        (status, items)
    };
    let destroyed = |node| (Token::Node(node), false);
    let paused = |node| (Token::Node(node), true);
    for task in [0, 1] {
        assert_eq!(gone(middle, task), (0, vec![destroyed(middle)]));
        assert_eq!(gone(top, task), (0, vec![paused(top)]));
    }
    let whole = vec![destroyed(middle), destroyed(ACTIVITY_TOKEN), paused(top)];
    assert_eq!(gone(ACTIVITY_TOKEN, 1), (0, whole.clone()));
    for token in [ACTIVITY_TOKEN, middle, top] {
        assert_eq!(gone(token, 2), (0, whole.clone()));
        assert_eq!(gone(token, 3), (EX_SECURITY, vec![]));
    }
    // One that is gone takes nothing with it.
    assert_eq!(gone(9999, 2), (0, vec![]));
}

/// Back finishes what the app opened, never the root of its task.
#[test]
fn back_asks_only_a_covering_activity_to_finish() {
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.thread = Some(THREAD);
    owner.state = State::Resumed;
    let back = |owner: &mut ActivityAuthority<'_, Recorder>, node: u64, callback: bool| {
        let mut w = Writer::default();
        w.interface(CLIENT_CONTROLLER);
        let mut objects = Vec::new();
        push_binder(&mut w, &mut objects, node);
        if callback {
            w.handle(&mut objects, 77);
        }
        owner.oneway(&Call {
            node: CONTROLLER_NODE,
            code: ON_BACK_PRESSED,
            uid: UID,
            pid: 0,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &w.bytes,
            objects: &objects,
        });
        std::mem::take(&mut *recorder.sent.borrow_mut())
    };
    let task = |owner: &mut ActivityAuthority<'_, Recorder>, node, root| {
        let mut w = Writer::default();
        w.interface(CLIENT_CONTROLLER);
        let mut objects = Vec::new();
        push_binder(&mut w, &mut objects, node);
        w.i32(root);
        let reply = owner.answer(&Call {
            node: CONTROLLER_NODE,
            code: GET_TASK_FOR_ACTIVITY,
            uid: UID,
            pid: PID,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &w.bytes,
            objects: &objects,
        });
        let mut r = Reader::new(&reply.bytes);
        assert_eq!(r.i32().unwrap(), 0);
        r.i32().unwrap()
    };
    assert!(back(&mut owner, ACTIVITY_TOKEN, true).is_empty());
    assert_eq!(task(&mut owner, ACTIVITY_TOKEN, 1), TASK_ID);
    let top = handoff::NEXT + 4;
    owner.handoff = handoff::Handoff::Visiting {
        parent: ACTIVITY_TOKEN,
        child: top,
        launch: Box::new(captured_start().launch),
        phase: handoff::Visit::Stopped,
        request: None,
    };
    assert_eq!(task(&mut owner, top, 1), -1);
    assert_eq!(task(&mut owner, top, 0), TASK_ID);
    assert_eq!(task(&mut owner, ACTIVITY_TOKEN, 1), TASK_ID);
    assert_eq!(task(&mut owner, 9999, 0), -1);
    assert!(back(&mut owner, top, false).is_empty());
    assert!(back(&mut owner, 9999, true).is_empty());
    let sent = back(&mut owner, top, true);
    let mut expected = Writer::default();
    expected.interface("android.app.IRequestFinishCallback");
    assert_eq!(sent.len(), 1);
    assert_eq!((sent[0].0, sent[0].1), (77, 1));
    assert_eq!(sent[0].2.bytes, expected.bytes);
    // The last one left, when it is not the one that the launcher opened.
    owner.handoff = handoff::Handoff::Complete(top);
    assert_eq!(back(&mut owner, top, true).len(), 1);
}

#[cfg(feature = "keystore")]
#[test]
fn a_chosen_document_reaches_only_the_activity_that_asked() {
    use crate::{android::intent::HostRequest, platforms::window_actions::WindowActions};
    let mut id = [0; 16];
    crate::platforms::process::entropy(&mut id).unwrap();
    let path = std::env::temp_dir().join(format!("chosen-{:032x}.txt", u128::from_ne_bytes(id)));
    let target = path.to_str().unwrap();
    let file = [&[1], target.as_bytes()].concat();
    for (asked, answer, granted) in [
        (HostRequest::Open(vec!["text/*".into()]), vec![0], None),
        (HostRequest::Open(vec!["text/*".into()]), file.clone(), None), // no such file
        (
            HostRequest::Create("text/plain".into(), "a.txt".into()),
            file.clone(),
            Some(0x43),
        ),
        (
            HostRequest::Open(vec!["text/*".into()]),
            file.clone(),
            Some(0x43),
        ),
        (HostRequest::Content(vec!["*/*".into()]), file, Some(1)),
    ] {
        let recorder = Recorder::default();
        let mut owner = ActivityAuthority::new(&recorder, captured_start());
        let _drain = owner.arm_finish(Duration::from_secs(1)).unwrap();
        owner.state = State::Resumed;
        owner.thread = Some(THREAD);
        owner.window_drawn = true;
        let (actions, window) = WindowActions::pair().unwrap();
        owner.start.actions = Some(actions);
        let label = format!("{asked:?}");
        // Without a request there is nobody to answer, and no panel.
        if let HostRequest::Open(types) = &asked {
            let same = HostRequest::Open(types.clone());
            assert_eq!(owner.ask_host(same, None).ok(), Some(-91));
        }
        window.send(&[1]).unwrap();
        assert_eq!(owner.ask_host(asked, Some(9)).ok(), Some(0));
        let second = HostRequest::Content(Vec::new());
        assert_eq!(owner.ask_host(second, Some(9)).ok(), Some(102));
        assert!(recorder.sent.borrow().is_empty());
        window.send(&answer).unwrap();
        owner.event_source().unwrap();
        let sent = recorder.sent.borrow();
        let (_, _, parcel) = sent.last().unwrap();
        let bytes = String::from_utf8_lossy(&parcel.bytes);
        assert_eq!(
            bytes.contains("content://aether.documents/"),
            granted.is_some(),
            "{label}"
        );
        assert!(!bytes.contains(target));
        let data = granted.map(|flags| {
            let at = (parcel.bytes.windows(10))
                .position(|w| w == b"content://")
                .unwrap();
            // Every document has the same length of URI.
            let uri = String::from_utf8(parcel.bytes[at..at + 68].to_vec()).unwrap();
            Box::new(Intent {
                uri: Some((1, uri)),
                flags,
                content_user_hint: -2,
                ..Default::default()
            })
        });
        let result = crate::android::activity::transaction::ActivityResult {
            who: None,
            request: 9,
            code: if granted.is_some() { -1 } else { 0 },
            data,
        };
        let token = owner.token();
        let (expected, _) = transaction::schedule(&[Item::Result { token, result }]);
        assert!(
            parcel
                .bytes
                .ends_with(&expected[expected.len() - 200.min(expected.len())..])
        );
    }
    std::fs::remove_file(path).unwrap();
}

/// One call of the app to IActivityManager. `fill` writes the arguments.
fn manage(
    owner: &mut ActivityAuthority<'_, Recorder>,
    code: u32,
    fill: impl FnOnce(&mut Writer, &mut Vec<u64>),
) -> Vec<u8> {
    let mut w = Writer::default();
    let mut objects = Vec::new();
    w.interface(ACTIVITY_MANAGER);
    fill(&mut w, &mut objects);
    owner
        .answer(&Call {
            node: ACTIVITY_MANAGER_NODE,
            code,
            uid: UID,
            pid: PID,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &w.bytes,
            objects: &objects,
        })
        .bytes
        .clone()
}

/// Status and first result of a reply.
fn result(reply: &[u8]) -> (i32, i32) {
    let mut r = Reader::new(reply);
    let status = r.i32().unwrap();
    (status, r.i32().unwrap_or_default())
}

#[test]
fn a_service_of_the_app_starts_binds_and_stops_like_active_services() {
    const START: u32 = 34;
    const STOP: u32 = 35;
    const BIND: u32 = 37;
    const UNBIND: u32 = 39;
    const PUBLISH: u32 = 40;
    const STOP_TOKEN: u32 = 50;
    const FOREGROUND: u32 = 75;
    const CLASS: &str = "dev.app.Clock";
    const TOKEN: u64 = services::FIRST_SERVICE_NODE;

    let recorder = Recorder::default();
    let mut plan = captured_start();
    let package = plan.bind.package_name.clone();
    let installed = &mut plan.packages.as_mut().unwrap().packages[0];
    crate::android::package::permission_decl::test_service(&mut installed.manifest, CLASS, "tick");
    let mut owner = ActivityAuthority::new(&recorder, plan);
    owner.thread = Some(THREAD);
    owner.state = State::Resumed;
    let codes = |recorder: &Recorder| -> Vec<(u32, u32)> {
        (recorder.sent.borrow_mut().drain(..))
            .map(|(handle, code, _)| (handle, code))
            .collect()
    };
    let intent = |w: &mut Writer, package: &str, class: Option<&str>, action: Option<&str>| {
        w.i32(1);
        Intent {
            action: action.map(Into::into),
            package: class.is_none().then(|| package.into()),
            component: class.map(|class| (package.into(), class.into())),
            content_user_hint: -2,
            ..Default::default()
        }
        .write(w);
    };
    let start = |owner: &mut ActivityAuthority<'_, Recorder>, target: &str, class: &str| {
        manage(owner, START, |w, objects| {
            w.handle(objects, THREAD);
            intent(w, target, Some(class), None);
            w.i32(-1).i32(0).string(&package).i32(-1).i32(0);
        })
    };
    let bind = |owner: &mut ActivityAuthority<'_, Recorder>, connection: u32, flags: i64| {
        manage(owner, BIND, |w, objects| {
            w.handle(objects, THREAD);
            push_binder(w, objects, ACTIVITY_TOKEN);
            intent(w, &package, None, Some("tick"));
            w.i32(-1);
            w.handle(objects, connection);
            w.i64(flags).i32(-1).string(&package).i32(0);
        })
    };
    let unbind = |owner: &mut ActivityAuthority<'_, Recorder>, connection: u32| {
        manage(owner, UNBIND, |w, objects| w.handle(objects, connection))
    };

    // A service that is not in the package has no name to answer.
    assert_eq!(result(&start(&mut owner, "dev.other", CLASS)), (0, 0));
    assert_eq!(result(&start(&mut owner, &package, "dev.app.Gone")), (0, 0));
    assert!(codes(&recorder).is_empty());

    // Started twice: one creation, each Intent delivered with its own id.
    assert_eq!(result(&start(&mut owner, &package, CLASS)), (0, 1));
    assert_eq!(codes(&recorder), [(THREAD, 3), (THREAD, 8)]);
    assert_eq!(result(&start(&mut owner, &package, CLASS)), (0, 1));
    assert_eq!(codes(&recorder), [(THREAD, 8)]);

    // Bound by action. The connection hears of it once onBind returned.
    assert_eq!(result(&bind(&mut owner, 81, 1)), (0, 1));
    assert_eq!(codes(&recorder), [(THREAD, 11)]);
    let publish = manage(&mut owner, PUBLISH, |w, objects| {
        push_binder(w, objects, TOKEN);
        intent(w, &package, None, Some("tick"));
        w.handle(objects, 90);
    });
    assert_eq!(result(&publish), (0, 0));
    let sent = std::mem::take(&mut *recorder.sent.borrow_mut());
    assert_eq!((sent.len(), sent[0].0, sent[0].1), (1, 81, 1));
    let mut r = Reader::with_objects(&sent[0].2.bytes, &sent[0].2.offsets);
    r.interface("android.app.IServiceConnection").unwrap();
    assert_eq!(r.i32().unwrap(), 1);
    assert_eq!(
        (r.string().unwrap(), r.string().unwrap()),
        (package.clone(), CLASS.into())
    );
    assert_eq!((r.handle().unwrap(), r.i32().unwrap()), (90, 0));
    // The next one gets the same binder without another onBind.
    assert_eq!(result(&bind(&mut owner, 82, 1)), (0, 1));
    assert_eq!(codes(&recorder), [(82, 1)]);
    assert_eq!(*recorder.watched.borrow(), [81, 90, 82]);

    // An old start id does not stop it, and a connection keeps it alive.
    let stop = |owner: &mut ActivityAuthority<'_, Recorder>, id: i32| {
        manage(owner, STOP_TOKEN, |w, objects| {
            w.i32(1).string(&package).string(CLASS);
            push_binder(w, objects, TOKEN);
            w.i32(id);
        })
    };
    assert_eq!(result(&stop(&mut owner, 1)), (0, 0));
    assert_eq!(result(&stop(&mut owner, 2)), (0, 1));
    assert!(codes(&recorder).is_empty());

    // Without FOREGROUND_SERVICE, and without a notification.
    let foreground = |owner: &mut ActivityAuthority<'_, Recorder>, notification: i32| {
        manage(owner, FOREGROUND, |w, objects| {
            w.i32(1).string(&package).string(CLASS);
            push_binder(w, objects, TOKEN);
            w.i32(7).i32(notification).i32(0).i32(-1);
        })
    };
    assert_eq!(result(&foreground(&mut owner, 1)).0, EX_SECURITY);
    assert_eq!(result(&foreground(&mut owner, 0)).0, -3);

    // onUnbind and onDestroy follow the last connection.
    assert_eq!(result(&unbind(&mut owner, 81)), (0, 1));
    assert!(codes(&recorder).is_empty());
    assert_eq!(result(&unbind(&mut owner, 82)), (0, 1));
    assert_eq!(codes(&recorder), [(THREAD, 12), (THREAD, 4)]);
    assert_eq!(result(&unbind(&mut owner, 82)), (0, 0));
    assert_eq!(
        *recorder.forgotten.borrow(),
        [(81, false), (82, false), (90, false)]
    );

    // Without BIND_AUTO_CREATE it waits for somebody to start it, and a
    // stop reports the end to who is still connected.
    assert_eq!(result(&bind(&mut owner, 83, 0)), (0, 1));
    assert!(codes(&recorder).is_empty());
    assert_eq!(result(&start(&mut owner, &package, CLASS)), (0, 1));
    assert_eq!(codes(&recorder), [(THREAD, 3), (THREAD, 11), (THREAD, 8)]);
    let stopped = manage(&mut owner, STOP, |w, objects| {
        w.handle(objects, THREAD);
        intent(w, &package, Some(CLASS), None);
        w.i32(-1).i32(0);
    });
    assert_eq!(result(&stopped), (0, 1));
    assert_eq!(codes(&recorder), [(THREAD, 12), (83, 1), (THREAD, 4)]);
    // Another thread handle is not the app.
    let foreign = manage(&mut owner, START, |w, objects| {
        w.handle(objects, THREAD + 1);
    });
    assert_eq!(result(&foreign).0, EX_SECURITY);
}

#[test]
fn a_registered_receiver_gets_only_what_its_filter_accepts() {
    const REGISTER: u32 = 19;
    const UNREGISTER: u32 = 20;
    const SEND: u32 = 22;
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.thread = Some(THREAD);
    owner.state = State::Resumed;
    let package = owner.start.bind.package_name.clone();
    let register = |owner: &mut ActivityAuthority<'_, Recorder>,
                    receiver: Option<u32>,
                    action: &str,
                    permission: Option<&str>| {
        manage(owner, REGISTER, |w, objects| {
            w.handle(objects, THREAD);
            w.string(&package).i32(-1).i32(-1);
            match receiver {
                Some(handle) => w.handle(objects, handle),
                None => w.null_binder(),
            }
            w.i32(1).i32(1).string(action);
            for _ in 0..8 + 6 + 2 {
                w.i32(0);
            }
            match permission {
                Some(name) => w.string(name),
                None => w.i32(-1),
            };
            w.i32(0).i32(4);
        })
    };
    let send = |owner: &mut ActivityAuthority<'_, Recorder>,
                action: &str,
                to: Option<&str>,
                ordered: i32| {
        let reply = manage(owner, SEND, |w, objects| {
            w.handle(objects, THREAD);
            w.i32(-1).i32(1);
            Intent {
                action: Some(action.into()),
                package: to.map(Into::into),
                content_user_hint: -2,
                ..Default::default()
            }
            .write(w);
            w.i32(-1);
            w.null_binder();
            w.i32(-1).i32(-1).i32(0).i32(-1).i32(-1).i32(-1);
            w.i32(-1).i32(0).i32(ordered).i32(0).i32(0);
        });
        let sent: Vec<(u32, u32)> = (recorder.sent.borrow_mut().drain(..))
            .map(|(_, code, parcel)| {
                let mut r = Reader::with_objects(&parcel.bytes, &parcel.offsets);
                r.interface(bind::DESCRIPTOR).unwrap();
                (code, r.handle().unwrap())
            })
            .collect();
        (result(&reply).0, sent)
    };
    // A sticky query has no receiver and no answer.
    assert_eq!(result(&register(&mut owner, None, "battery", None)), (0, 0));
    assert_eq!(
        result(&register(&mut owner, Some(71), "tick", None)),
        (0, 0)
    );
    assert_eq!(
        result(&register(&mut owner, Some(72), "tock", None)),
        (0, 0)
    );
    let foreign = Some("dev.app.NOBODY_HOLDS_THIS");
    assert_eq!(
        result(&register(&mut owner, Some(73), "tick", foreign)),
        (0, 0)
    );
    assert_eq!(send(&mut owner, "tick", None, 0), (0, vec![(14, 71)]));
    assert_eq!(
        send(&mut owner, "tock", Some(&package), 0),
        (0, vec![(14, 72)])
    );
    assert_eq!(send(&mut owner, "tick", Some("dev.other"), 0), (0, vec![]));
    assert_eq!(send(&mut owner, "silence", None, 0), (0, vec![]));
    assert_eq!(send(&mut owner, "tick", None, 1), (0, vec![(14, 71)]));
    // The battery answers the registration, and a receiver also gets it.
    const BATTERY: &str = "android.intent.action.BATTERY_CHANGED";
    for (receiver, delivered) in [(None, 0), (Some(74), 1)] {
        let reply = register(&mut owner, receiver, BATTERY, None);
        let mut r = Reader::new(&reply);
        assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (0, 1));
        assert_eq!(r.string8().unwrap().as_deref(), Some(BATTERY));
        let sent = std::mem::take(&mut *recorder.sent.borrow_mut());
        assert_eq!(sent.len(), delivered);
        for (_, code, parcel) in &sent {
            let mut r = Reader::with_objects(&parcel.bytes, &parcel.offsets);
            r.interface(bind::DESCRIPTOR).unwrap();
            assert_eq!((*code, r.handle().unwrap()), (14, 74));
        }
    }
    manage(&mut owner, UNREGISTER, |w, objects| w.handle(objects, 71));
    assert_eq!(send(&mut owner, "tick", None, 0), (0, vec![]));
    assert_eq!(*recorder.forgotten.borrow(), [(71, false)]);
}

use crate::android::binder::bundle::PrivateExtras;

#[test]
fn the_device_configuration_follows_the_global_one() {
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.state = State::Resumed;
    for (keyboard, navigation, features) in [(1, 1, 0), (2, 1, 1), (0, 2, 2), (2, 3, 3)] {
        let config = &mut owner.start.bind.config;
        (config.touchscreen, config.keyboard, config.navigation) = (3, keyboard, navigation);
        let mut w = Writer::default();
        w.interface(ACTIVITY_TASK_MANAGER);
        let reply = owner.answer(&Call {
            node: ACTIVITY_TASK_MANAGER_NODE,
            code: 66,
            uid: UID,
            pid: PID,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &w.bytes,
            objects: &[],
        });
        let mut r = Reader::new(&reply.bytes);
        for expected in [0, 1, 3, keyboard, navigation, features, 0x3_0000] {
            assert_eq!(r.i32().unwrap(), expected);
        }
        assert!(r.is_empty());
    }
}

/// What a receiver is given: its handle, the result so far, whether it is
/// ordered, and whether it says when it finishes.
type Given = (u32, i32, Option<String>, Option<PrivateExtras>, bool, bool);

fn given(recorder: &Recorder) -> Vec<Given> {
    (recorder.sent.borrow_mut().drain(..))
        .map(|(_, code, parcel)| {
            assert_eq!(code, 14);
            let mut r = Reader::with_objects(&parcel.bytes, &parcel.offsets);
            r.interface(bind::DESCRIPTOR).unwrap();
            let receiver = r.handle().unwrap();
            assert_eq!(r.i32().unwrap(), 1);
            Intent::read(&mut r).unwrap();
            let (code, data) = (r.i32().unwrap(), r.nullable_string().unwrap());
            let extras = match r.i32().unwrap() {
                0 => None,
                _ => PrivateExtras::read(&mut r).unwrap(),
            };
            let ordered = r.i32().unwrap() == 1;
            assert_eq!(r.i32().unwrap(), 0); // not sticky
            (receiver, code, data, extras, ordered, r.i32().unwrap() == 0)
        })
        .collect()
}

#[test]
fn an_ordered_broadcast_carries_its_result_from_receiver_to_receiver() {
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.thread = Some(THREAD);
    owner.state = State::Resumed;
    let package = owner.start.bind.package_name.clone();
    for (receiver, priority) in [(71, 0), (72, 9), (73, 0)] {
        let reply = manage(&mut owner, 19, |w, objects| {
            w.handle(objects, THREAD);
            w.string(&package).i32(-1).i32(-1);
            w.handle(objects, receiver);
            w.i32(1).i32(1).string("tick");
            for _ in 0..8 {
                w.i32(0);
            }
            w.i32(priority);
            for _ in 0..5 + 2 {
                w.i32(0);
            }
            w.i32(-1).i32(0).i32(4);
        });
        assert_eq!(result(&reply), (0, 0));
    }
    let send = |owner: &mut ActivityAuthority<'_, Recorder>, flags, ordered, to: Option<u32>| {
        let reply = manage(owner, 22, |w, objects| {
            w.handle(objects, THREAD);
            w.i32(-1).i32(1);
            Intent {
                action: Some("tick".into()),
                flags,
                content_user_hint: -2,
                ..Default::default()
            }
            .write(w);
            w.i32(-1);
            match to {
                Some(handle) => w.handle(objects, handle),
                None => w.null_binder(),
            }
            w.i32(5).string("first").i32(0);
            w.i32(-1).i32(-1).i32(-1);
            w.i32(-1).i32(0).i32(ordered).i32(0).i32(0);
        });
        assert_eq!(result(&reply), (0, 0));
    };
    let mut extras = Writer::default();
    crate::android::binder::bundle::write(
        &mut extras,
        vec![("x", crate::android::binder::bundle::Reply::Integer(42))],
    );
    let extras = PrivateExtras::read(&mut Reader::new(&extras.bytes)).unwrap();
    let finish = |owner: &mut ActivityAuthority<'_, Recorder>, thread, uid, code, abort| {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(ACTIVITY_MANAGER);
        w.handle(&mut objects, thread);
        w.i32(code).string("next").i32(1);
        extras.as_ref().unwrap().write(&mut w);
        w.i32(i32::from(abort)).i32(0);
        owner.oneway(&Call {
            node: ACTIVITY_MANAGER_NODE,
            code: 24,
            uid,
            pid: 0,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &w.bytes,
            objects: &objects,
        });
    };
    let first = |receiver, ordered| (receiver, 5, Some("first".to_owned()), None, ordered, true);
    let next = |receiver, code, ordered| {
        let data = Some("next".to_owned());
        (receiver, code, data, extras.clone(), ordered, ordered)
    };
    // One at a time, by priority, and the last result goes to the sender.
    send(&mut owner, 0, 1, Some(80));
    assert_eq!(given(&recorder), [first(72, true)]);
    finish(&mut owner, THREAD + 1, UID, 6, false);
    finish(&mut owner, THREAD, UID + 1, 6, false);
    assert_eq!(given(&recorder), []);
    finish(&mut owner, THREAD, UID, 6, false);
    assert_eq!(given(&recorder), [next(71, 6, true)]);
    finish(&mut owner, THREAD, UID, 7, false);
    assert_eq!(given(&recorder), [next(73, 7, true)]);
    finish(&mut owner, THREAD, UID, 8, false);
    assert_eq!(given(&recorder), [next(80, 8, false)]);
    assert_eq!(*recorder.forgotten.borrow(), [(80, false)]);
    // Nobody waits any more, and an answer to nothing changes nothing.
    finish(&mut owner, THREAD, UID, 9, false);
    assert_eq!(given(&recorder), []);
    // An abort leaves the others out, unless the sender forbids it.
    const NO_ABORT: i32 = 0x0800_0000;
    send(&mut owner, 0, 1, Some(80));
    finish(&mut owner, THREAD, UID, 6, true);
    assert_eq!(given(&recorder), [first(72, true), next(80, 6, false)]);
    send(&mut owner, NO_ABORT, 1, None);
    finish(&mut owner, THREAD, UID, 6, true);
    assert_eq!(given(&recorder), [first(72, true), next(71, 6, true)]);
    // The next broadcast waits, and one that is not ordered keeps its result.
    send(&mut owner, 0, 0, Some(80));
    assert_eq!(given(&recorder), []);
    finish(&mut owner, THREAD, UID, 6, false);
    finish(&mut owner, THREAD, UID, 6, false);
    assert_eq!(given(&recorder), [next(73, 6, true), first(72, false)]);
    for _ in 0..3 {
        finish(&mut owner, THREAD, UID, 6, true);
    }
    let result = (80, 5, Some("first".to_owned()), None, false, false);
    assert_eq!(given(&recorder), [first(71, false), first(73, false), result]);
    // One that is late is passed over, and its answer is not the next one's.
    send(&mut owner, 0, 1, None);
    assert_eq!(given(&recorder), [first(72, true)]);
    assert!(owner.attend_broadcasts().is_some());
    owner.broadcasts.expire();
    owner.attend_broadcasts();
    assert_eq!(given(&recorder), [first(71, true)]);
    finish(&mut owner, THREAD, UID, 6, true);
    assert_eq!(given(&recorder), []);
    finish(&mut owner, THREAD, UID, 7, false);
    assert_eq!(given(&recorder), [next(73, 7, true)]);
    finish(&mut owner, THREAD, UID, 7, false);
    assert!(owner.attend_broadcasts().is_none());
}

#[test]
fn a_pending_intent_describes_its_creator_until_it_is_canceled() {
    const IMMUTABLE: i32 = 1 << 26;
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.thread = Some(THREAD);
    owner.state = State::Resumed;
    let package = owner.start.bind.package_name.clone();
    let made = manage(&mut owner, GET_INTENT_SENDER_WITH_FEATURE, |w, _| {
        w.i32(1).string(&package).i32(-1);
        w.null_binder();
        w.i32(-1).i32(9).i32(1).i32(1);
        Intent {
            action: Some("tick".into()),
            package: Some(package.clone()),
            content_user_hint: -2,
            ..Default::default()
        }
        .write(w);
        w.i32(1).i32(-1).i32(IMMUTABLE).i32(0).i32(0);
    });
    assert_eq!(result(&made).0, 0);
    let node = |w: &mut Writer, objects: &mut Vec<u64>| {
        push_binder(w, objects, FIRST_SENDER_NODE);
    };
    let info = manage(&mut owner, GET_INFO_FOR_INTENT_SENDER, node);
    let mut r = Reader::new(&info);
    assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (0, 1));
    assert_eq!(r.string().unwrap(), package);
    assert_eq!([(); 3].map(|()| r.i32().unwrap()), [UID as i32, 1, 1]);
    assert!(r.is_empty());
    assert_eq!(result(&manage(&mut owner, CANCEL_INTENT_SENDER, node)).0, 0);
    let info = manage(&mut owner, GET_INFO_FOR_INTENT_SENDER, node);
    assert_eq!(result(&info), (0, 0));
}

#[test]
fn a_pending_intent_reaches_the_receiver_or_service_it_names() {
    const RECEIVER: &str = "dev.app.AlarmReceiver";
    const SERVICE: &str = "dev.app.Ringer";
    const ONE_SHOT: i32 = 1 << 30;
    let recorder = Recorder::default();
    let mut plan = captured_start();
    let package = plan.bind.package_name.clone();
    let manifest = &mut plan.packages.as_mut().unwrap().packages[0].manifest;
    crate::android::package::permission_decl::test_receiver(manifest, RECEIVER, "ring");
    crate::android::package::permission_decl::test_service(manifest, SERVICE, "play");
    let mut owner = ActivityAuthority::new(&recorder, plan);
    owner.thread = Some(THREAD);
    owner.state = State::Resumed;
    let make = |owner: &mut ActivityAuthority<'_, Recorder>, kind, class: &str, flags| {
        let made = manage(owner, GET_INTENT_SENDER_WITH_FEATURE, |w, _| {
            w.i32(kind).string(&package).i32(-1);
            w.null_binder();
            w.i32(-1).i32(9).i32(1).i32(1);
            Intent {
                component: Some((package.clone(), class.into())),
                uri: Some((1, "alarm:7".into())),
                content_user_hint: -2,
                ..Default::default()
            }
            .write(w);
            w.i32(1).i32(-1).i32(flags).i32(0).i32(0);
        });
        assert_eq!(result(&made).0, 0);
    };
    let send = |owner: &mut ActivityAuthority<'_, Recorder>, node: u64| {
        let reply = manage(owner, SEND_INTENT_SENDER, |w, objects| {
            w.handle(objects, THREAD);
            push_binder(w, objects, node);
            w.null_binder();
            w.i32(0).i32(0).i32(-1);
            w.null_binder();
            w.i32(-1).i32(0);
        });
        let sent = std::mem::take(&mut *recorder.sent.borrow_mut());
        (result(&reply), sent)
    };
    make(&mut owner, 1, RECEIVER, ONE_SHOT);
    make(&mut owner, 5, SERVICE, 0);
    make(&mut owner, 2, "dev.app.Main", 0);
    let (reply, sent) = send(&mut owner, FIRST_SENDER_NODE);
    assert_eq!((reply, sent.len()), ((0, 0), 1));
    assert_eq!((sent[0].0, sent[0].1), (THREAD, 1));
    let mut r = Reader::new(&sent[0].2.bytes);
    r.interface(bind::DESCRIPTOR).unwrap();
    assert_eq!(r.i32().unwrap(), 1);
    let intent = Intent::read_activity(&mut r).unwrap();
    assert_eq!(intent.component, Some((package.clone(), RECEIVER.into())));
    assert_eq!(intent.uri, Some((1, "alarm:7".into())));
    assert_eq!(r.i32().unwrap(), 1);
    let info = ActivityInfo::read_from(&mut r).unwrap();
    assert_eq!(info.component.item.name.as_deref(), Some(RECEIVER));
    // It was good for a single use.
    assert_eq!(send(&mut owner, FIRST_SENDER_NODE).0, (0, -96));
    let (reply, sent) = send(&mut owner, FIRST_SENDER_NODE + 1);
    let codes: Vec<u32> = sent.iter().map(|(_, code, _)| *code).collect();
    assert_eq!((reply, codes), ((0, 0), vec![3, 8]));
    let (reply, sent) = send(&mut owner, FIRST_SENDER_NODE + 2);
    assert_eq!((reply.0, sent.len()), (EX_UNSUPPORTED_OPERATION, 0));
}

#[test]
fn the_type_of_a_uri_without_a_provider_is_answered_as_unknown() {
    const CALLBACK: u32 = 77;
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.thread = Some(THREAD);
    owner.state = State::Resumed;
    let mut ask = |uid, user| {
        let mut request = Writer::default();
        let mut objects = Vec::new();
        request.interface(ACTIVITY_MANAGER).i32(1);
        request
            .i32(1)
            .string8(Some("content://com.android.calendar/events"));
        request.i32(user).i32(1).handle(&mut objects, CALLBACK);
        owner.oneway(&Call {
            node: ACTIVITY_MANAGER_NODE,
            code: GET_MIME_TYPE_FILTER_ASYNC,
            uid,
            pid: 0,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &request.bytes,
            objects: &objects,
        });
        std::mem::take(&mut *recorder.sent.borrow_mut())
    };
    let sent = ask(UID, 0);
    assert_eq!(sent.len(), 1);
    assert_eq!((sent[0].0, sent[0].1), (CALLBACK, 1));
    assert!(sent[0].2.bytes.ends_with(&[1, 0, 0, 0, 0, 0, 0, 0]));
    assert!(ask(UID, 10).is_empty());
    assert!(ask(UID + 1, 0).is_empty());
}

/// `finish()` and then `startActivity()`, as an app that applies a theme.
#[test]
fn what_a_finishing_activity_opens_takes_its_place() {
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.thread = Some(THREAD);
    owner.state = State::Resumed;
    owner.window_drawn = true;
    let top = handoff::NEXT + 4;
    owner.next_token = top + 4;
    let launch = || Box::new(captured_start().launch);
    owner.handoff = handoff::Handoff::Visiting {
        parent: ACTIVITY_TOKEN,
        child: top,
        launch: launch(),
        phase: handoff::Visit::Stopped,
        request: Some(7),
    };
    assert_eq!(control(&mut owner, FINISH_ACTIVITY, top, &[3, 0, 0]), 0);
    // Without the flags of the launcher, which lead back to the first one.
    let mut other = launch();
    other.intent.flags = 0;
    (owner.task.deferred).push_back(handoff::Deferred::Start(other, None));
    recorder.sent.borrow_mut().clear();
    assert_eq!(control(&mut owner, ACTIVITY_PAUSED, top, &[]), 0);
    let next = owner.handoff.node();
    assert_ne!(next, top);
    assert_eq!(
        recorder.transfers.borrow().as_slice(),
        &[(WindowChange::Push, top, next)]
    );
    // The caller below keeps the result and does not resume.
    let sent = recorder.sent.borrow();
    let items = transaction::read_schedule(&sent.last().unwrap().2.bytes).unwrap();
    assert!(!items.iter().any(
        |item| matches!(item, Item::Resume { token, .. } if *token == Token::Node(ACTIVITY_TOKEN))
    ));
    drop(sent);
    // Every live one may still recreate itself. r1 lets go of the requests of
    // one that is already gone.
    for (token, status) in [(ACTIVITY_TOKEN, 0), (top, 0), (next, 0), (9999, 0)] {
        assert_eq!(control(&mut owner, GET_DISPLAY_ID, token, &[]), status);
        assert_eq!(
            control(&mut owner, SET_TASK_DESCRIPTION, token, &[0]),
            status
        );
        assert_eq!(
            control(&mut owner, WILL_ACTIVITY_BE_VISIBLE, token, &[]),
            status
        );
        assert_eq!(
            control(&mut owner, GET_CALLING_ACTIVITY, token, &[]),
            status
        );
        let transition = [0, 7, 8, 0];
        let code = OVERRIDE_PENDING_TRANSITION;
        assert_eq!(control(&mut owner, code, token, &transition), status);
    }
    // Each one keeps the orientation it asked for, or the one it declares.
    let mut orientation = |token: u64, asked: Option<i32>| {
        if let Some(asked) = asked {
            let code = SET_REQUESTED_ORIENTATION;
            assert_eq!(control(&mut owner, code, token, &[asked]), 0);
        }
        let (mut request, mut objects) = (Writer::default(), Vec::new());
        request.interface(CLIENT_CONTROLLER);
        push_binder(&mut request, &mut objects, token);
        let reply = owner.answer(&Call {
            node: CONTROLLER_NODE,
            pid: PID,
            uid: UID,
            code: GET_REQUESTED_ORIENTATION,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &request.bytes,
            objects: &objects,
        });
        let mut reader = Reader::new(&reply.bytes);
        assert_eq!(reader.i32().unwrap(), 0);
        reader.i32().unwrap()
    };
    let declared = orientation(next, None);
    assert_eq!(orientation(top, Some(6)), 6);
    assert_eq!(orientation(top, Some(4)), 4);
    assert_eq!(orientation(next, None), declared);
    assert_eq!(owner.task.finishing, [top]);
    assert!(matches!(
        owner.task.results.as_slice(),
        [(ACTIVITY_TOKEN, result)] if (result.request, result.code) == (7, 3)
    ));
}

/// A tapped notification opens an Activity that only opens the next one and
/// finishes, all in `onCreate`. No frame of it will ever come.
#[test]
fn an_activity_that_never_draws_gives_its_place_at_once() {
    const SINGLE_TOP: i32 = 0x2000_0000;
    const CLEAR_TOP: i32 = 0x0400_0000;
    let child = handoff::NEXT + 4;
    // What it opens, whether it finishes first, and what is seen after it.
    for (flags, first, opens) in [
        (Some(CLEAR_TOP | SINGLE_TOP), false, false),
        (Some(CLEAR_TOP | SINGLE_TOP), true, false),
        (Some(0), false, true),
        (Some(0), true, true),
        (None, true, false),
    ] {
        let recorder = Recorder::default();
        let mut owner = ActivityAuthority::new(&recorder, captured_start());
        owner.thread = Some(THREAD);
        owner.state = State::Resumed;
        owner.next_token = child + 4;
        let below = captured_start().launch;
        owner.start.launch.info.component.item.name = Some("Passage".into());
        owner.start.launch.info.target_activity = None;
        owner.handoff = handoff::Handoff::Visiting {
            parent: ACTIVITY_TOKEN,
            child,
            launch: Box::new(below.clone()),
            phase: handoff::Visit::Drawing,
            request: None,
        };
        if first {
            assert_eq!(control(&mut owner, FINISH_ACTIVITY, child, &[0, 0, 0]), 0);
        }
        if let Some(flags) = flags {
            let mut launch = Box::new(below);
            launch.intent.flags = flags;
            assert!(matches!(owner.open(launch, None), Ok(0)));
        }
        assert_eq!(control(&mut owner, FINISH_ACTIVITY, child, &[0, 0, 0]), 0);
        // The one below was hidden, so it stops before anything else.
        assert_eq!(owner.state, State::Resumed);
        control(&mut owner, ACTIVITY_STOPPED, ACTIVITY_TOKEN, &[0, 0, 0]);
        assert_eq!(owner.state, State::Pausing);
        assert_eq!(control(&mut owner, ACTIVITY_PAUSED, child, &[]), 0);
        assert_eq!(owner.state, State::Resumed);
        let change = recorder.transfers.borrow()[0];
        let sent = recorder.sent.borrow();
        let items: Vec<Item> = (sent.iter())
            .filter(|(_, code, _)| *code == transaction::SCHEDULE_TRANSACTION)
            .flat_map(|(_, _, parcel)| transaction::read_schedule(&parcel.bytes).unwrap())
            .collect();
        let main = Token::Node(ACTIVITY_TOKEN);
        assert!(matches!(&items[0], Item::Stop { token } if *token == main));
        let resumed =
            (items.iter()).any(|item| matches!(item, Item::Resume { token, .. } if *token == main));
        let told = (items.iter())
            .any(|item| matches!(item, Item::NewIntent { token, .. } if *token == main));
        assert_eq!((resumed, told), (!opens, !opens && flags.is_some()));
        if opens {
            assert_eq!(change, (WindowChange::Push, child, owner.handoff.node()));
        } else {
            assert_eq!(change, (WindowChange::Pop, child, ACTIVITY_TOKEN));
        }
    }
}

/// The same with nothing below: the second of a chain that opens an app.
#[test]
fn the_only_activity_may_leave_without_a_window() {
    for opens in [true, false] {
        let recorder = Recorder {
            chained: true,
            ..Default::default()
        };
        let mut owner = ActivityAuthority::new(&recorder, captured_start());
        owner.thread = Some(THREAD);
        owner.state = State::Resumed;
        // The first one is still going away.
        owner.handoff = handoff::Handoff::Retiring;
        let only = handoff::NEXT;
        if opens {
            let mut launch = Box::new(captured_start().launch);
            launch.info.component.item.name = Some("Other".into());
            launch.info.target_activity = None;
            assert!(matches!(owner.open(launch, None), Ok(0)));
        }
        assert_eq!(control(&mut owner, FINISH_ACTIVITY, only, &[0, 0, 0]), 0);
        assert_eq!(owner.state, State::Resumed);
        control(&mut owner, ACTIVITY_DESTROYED, ACTIVITY_TOKEN, &[]);
        assert_eq!(owner.state, State::Pausing);
        assert_eq!(control(&mut owner, ACTIVITY_PAUSED, only, &[]), 0);
        let changes = recorder.transfers.borrow().clone();
        if opens {
            let next = owner.handoff.node();
            assert_eq!(changes, [(WindowChange::Replace, only, next)]);
            assert_eq!(owner.state, State::Resumed);
        } else {
            assert!(changes.is_empty());
            assert_eq!(owner.state, State::Destroying);
        }
    }
}

/// The items of a transaction, with every token as the same node: another
/// process captured the reference.
fn without_token(bytes: &[u8]) -> Vec<Item> {
    let mut bytes = bytes.to_vec();
    for at in (0..bytes.len().saturating_sub(24)).step_by(4) {
        let word = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        if matches!(word, 0x7362_2a85 | 0x7368_2a85) {
            bytes[at + 8..at + 24].fill(0);
        }
    }
    transaction::read_schedule(&bytes).unwrap()
}

/// `ActivityStarter` in the one task: which live Activity a launch reaches.
#[test]
fn a_launch_reuses_the_activities_of_the_task_as_the_reference_does() {
    const NEW_TASK: i32 = 0x1000_0000;
    const SINGLE_TOP: i32 = 0x2000_0000;
    const CLEAR_TOP: i32 = 0x0400_0000;
    const CLEAR_TASK: i32 = 0x8000;
    const REORDER: i32 = 0x2_0000;
    let named = |class: &str, mode, flags| {
        let mut launch = Box::new(captured_start().launch);
        launch.info.component.item.name = Some(class.into());
        launch.info.launch_mode = mode;
        launch.intent.component = Some(("dev.app".into(), class.into()));
        launch.intent.action = Some("again".into());
        launch.intent.categories.clear();
        launch.intent.flags = flags;
        launch
    };
    // A, B and C from the bottom, with C on top. B asked A for a result.
    let (middle, top) = (handoff::NEXT + 4, handoff::NEXT + 8);
    let run = |launch: Box<LaunchActivity>, request| {
        let recorder = Recorder::default();
        let mut owner = ActivityAuthority::new(&recorder, captured_start());
        owner.thread = Some(THREAD);
        owner.start.launch = *named("A", 0, NEW_TASK);
        owner.opened();
        owner.start.launch = *named("C", 0, 0);
        owner.state = State::Resumed;
        owner.window_drawn = true;
        owner.next_token = top + 4;
        owner.ancestors = vec![(ACTIVITY_TOKEN, named("A", 0, 0), Some(7))];
        owner.handoff = handoff::Handoff::Visiting {
            parent: middle,
            child: top,
            launch: named("B", 0, 0),
            phase: handoff::Visit::Stopped,
            request: None,
        };
        (owner.task.deferred).push_back(handoff::Deferred::Start(launch, request));
        owner.settle();
        if owner.state == State::Pausing {
            assert_eq!(control(&mut owner, ACTIVITY_PAUSED, top, &[]), 0);
        }
        let mut seen = Vec::new();
        for (_, code, parcel) in recorder.sent.borrow().iter() {
            if *code != transaction::SCHEDULE_TRANSACTION {
                continue;
            }
            for item in transaction::read_schedule(&parcel.bytes).unwrap_or_default() {
                seen.push(match item {
                    Item::Launch(launch) => {
                        format!("open {}", launch.info.component.item.name.unwrap())
                    }
                    Item::NewIntent { token, intent, .. } => {
                        assert_eq!(intent.action.as_deref(), Some("again"));
                        format!("intent {}", token == Token::Node(top))
                    }
                    Item::Resume {
                        token: Token::Node(ACTIVITY_TOKEN),
                        ..
                    } => "resume A".into(),
                    _ => continue,
                });
            }
        }
        let mut finishing = owner.task.finishing.clone();
        finishing.sort_unstable();
        (seen.join(", "), finishing)
    };
    let all = vec![ACTIVITY_TOKEN, middle, top];
    let none = Vec::new;
    for (class, mode, flags, seen, finishing) in [
        // Another instance: nothing asks for the one that lives.
        ("C", 0, 0, "open C", none()),
        ("C", 0, NEW_TASK, "open C", none()),
        ("A", 1, 0, "open A", none()),
        ("A", 0, SINGLE_TOP, "open A", none()),
        ("D", 2, CLEAR_TOP, "open D", none()),
        // The one on top gets the Intent where it is.
        ("C", 0, SINGLE_TOP, "intent true", none()),
        ("C", 1, 0, "intent true", none()),
        ("C", 2, 0, "intent true", none()),
        ("C", 0, CLEAR_TOP | SINGLE_TOP, "intent true", none()),
        ("C", 0, REORDER, "intent true", none()),
        // It is recreated in the standard mode.
        ("C", 0, CLEAR_TOP, "open C", vec![top]),
        ("B", 0, CLEAR_TOP, "open B", vec![middle, top]),
        ("D", 0, NEW_TASK | CLEAR_TASK, "open D", all.clone()),
        // Without NEW_TASK, r1 ignores CLEAR_TASK.
        ("D", 0, CLEAR_TASK, "open D", none()),
        // The Intent that opened the task only brings it to the front.
        ("A", 0, NEW_TASK, "", none()),
        // Moving one from the middle is refused, and changes nothing.
        ("A", 0, REORDER, "", none()),
    ] {
        let label = format!("{class} mode={mode} flags={flags:#x}");
        let got = run(named(class, mode, flags), None);
        assert_eq!(got, (seen.to_owned(), finishing), "{label}");
    }
    // Everything above A finishes, and A gets the Intent before it resumes.
    for launch in [named("A", 0, CLEAR_TOP | SINGLE_TOP), named("A", 3, 0)] {
        let (seen, finishing) = run(launch, None);
        assert_eq!(seen, "intent false, resume A");
        assert!(finishing.is_empty());
    }
}

/// The root of the task changes only when the task is cleared.
#[test]
fn only_a_cleared_task_gets_another_root() {
    const NEW_TASK: i32 = 0x1000_0000;
    const CLEAR_TASK: i32 = 0x8000;
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.thread = Some(THREAD);
    owner.state = State::Resumed;
    let mut open = |action: &str, flags| {
        owner.start.launch.intent.action = Some(action.into());
        owner.start.launch.intent.flags = flags;
        owner.opened();
        // Asking for the same again finds the root, and anything else does not.
        let mut again = Box::new(owner.start.launch.clone());
        again.intent.flags = NEW_TASK;
        matches!(owner.open(again, None), Ok(3))
    };
    assert!(open("first", NEW_TASK));
    assert!(open("second", NEW_TASK | CLEAR_TASK));
    assert!(!open("third", CLEAR_TASK));
}

/// `Intent.createChooser` with the sender that learns what was chosen: the one
/// other object a launch may carry.
#[test]
fn a_chooser_may_carry_only_a_live_pending_intent_of_the_app() {
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    let package = owner.start.bind.package_name.clone();
    let mut request = Writer::default();
    request.i32(1).string(&package).i32(-1); // a broadcast, no feature
    // A null token.
    request.i32(0x7362_2a85).i32(0).i64(0).i64(0).i32(0);
    request.i32(-1).i32(7).i32(1).i32(1);
    Intent {
        component: Some((package.clone(), "Chosen".into())),
        content_user_hint: -2,
        ..Default::default()
    }
    .write(&mut request);
    request.i32(-1).i32(1 << 26).i32(0).i32(0);
    let mut reader = Reader::new(&request.bytes);
    let Ok(Some(live)) = owner.senders.get(&package, 35, &mut reader) else {
        panic!("no sender");
    };
    let chooser = |action: &str, key: &str, class: &str, node: u64| {
        let (mut value, mut at) = (Writer::default(), Vec::new());
        value.string(class);
        push_binder(&mut value, &mut at, node);
        let mut w = Writer::default();
        w.i32(1)
            .string(&format!("android.intent.extra.{key}"))
            .i32(4);
        w.i32(value.bytes.len() as i32);
        let object = w.bytes.len() as u64 + at[0];
        w.bytes.extend(value.bytes);
        let mut bundle = Writer::default();
        bundle.i32(w.bytes.len() as i32).i32(0x4c44_4e42);
        bundle.bytes.extend(&w.bytes);
        let intent = Intent {
            action: Some(format!("android.intent.action.{action}")),
            extras: crate::android::binder::bundle::PrivateExtras::read(&mut Reader::new(
                &bundle.bytes,
            ))
            .unwrap(),
            ..Default::default()
        };
        (intent, bundle.bytes, object + 8)
    };
    let admitted = |(intent, bytes, object): &(Intent, Vec<u8>, u64), at: u64| {
        let call = Call {
            node: ACTIVITY_TASK_MANAGER_NODE,
            code: START_ACTIVITY,
            uid: UID,
            pid: PID,
            security_context: b"\0",
            parcel: bytes,
            objects: &[],
        };
        owner.chooser_sender(&call, intent, object + at)
    };
    let (new, old) = (
        "CHOOSER_RESULT_INTENT_SENDER",
        "CHOSEN_COMPONENT_INTENT_SENDER",
    );
    let class = "android.content.IntentSender";
    for key in [new, old] {
        assert!(admitted(&chooser("CHOOSER", key, class, live), 0));
    }
    for other in [
        chooser("SEND", new, class, live),
        chooser("CHOOSER", "STREAM", class, live),
        chooser("CHOOSER", new, "android.os.Messenger", live),
        chooser("CHOOSER", new, class, live + 1),
        chooser("CHOOSER", new, class, ACTIVITY_TOKEN),
    ] {
        assert!(!admitted(&other, 0));
    }
    // An object anywhere else in the request.
    for at in [4, 1 << 40, u64::MAX - 400] {
        assert!(!admitted(&chooser("CHOOSER", new, class, live), at));
    }
}

/// A notification that the user tapped, or the app itself.
#[test]
fn a_pending_intent_opens_an_activity_of_the_app() {
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, calculator_plan());
    owner.thread = Some(THREAD);
    owner.window_drawn = true;
    let own = owner.start.launch.intent.component.clone();
    owner.opened();
    let intent = |component: Option<(String, String)>, flags| Intent {
        action: Some("note".into()),
        component,
        flags,
        ..Default::default()
    };
    let foreign = Some(("dev.other".into(), "dev.other.Main".into()));
    owner.state = State::Attached;
    assert!(owner.open_pending(intent(own.clone(), 0)).is_err());
    owner.state = State::Resumed;
    assert!(owner.open_pending(intent(foreign, 0)).is_err());
    assert!(owner.open_pending(intent(None, 0)).is_err());
    assert!(recorder.sent.borrow().is_empty());
    match owner.open_pending(intent(own.clone(), 0x2000_0000)) {
        Ok(code) => assert_eq!(code, 3),
        Err(Refusal::Exception(_, reason)) => panic!("{reason}"),
    }
    let sent = std::mem::take(&mut *recorder.sent.borrow_mut());
    let items = transaction::read_schedule(&sent[0].2.bytes).unwrap();
    let [Item::NewIntent { intent: got, .. }] = items.as_slice() else {
        panic!("{items:?}");
    };
    assert_eq!(
        (got.action.as_deref(), got.flags),
        (Some("note"), 0x3000_0000)
    );
    // The Intent that opened the task leads back to it. Another document or
    // a second copy would need a task that the session does not have.
    let mut first = owner.start.launch.intent.clone();
    first.flags = 0x0008_0000;
    assert_eq!(owner.open_pending(first.clone()).ok(), Some(3));
    let sent = std::mem::take(&mut *recorder.sent.borrow_mut());
    let items = transaction::read_schedule(&sent[0].2.bytes).unwrap();
    let [Item::NewIntent { intent: got, .. }] = items.as_slice() else {
        panic!("{items:?}");
    };
    // Nobody waits for a result, so r1 gives it a task, and finds this one.
    assert_eq!(got.flags, 0x1008_0000);
    let data = Some((1, "content://other/1".into()));
    for (flags, uri) in [(0x0808_0000, first.uri.clone()), (0x0008_0000, data)] {
        let mut other = first.clone();
        (other.flags, other.uri) = (flags, uri);
        assert!(owner.open_pending(other).is_err());
    }
    assert!(recorder.sent.borrow().is_empty());
    // Without SINGLE_TOP it is another instance, above this one.
    assert!(matches!(owner.open_pending(intent(own, 0)), Ok(0)));
    assert_eq!(owner.state, State::Pausing);
}

/// `LocaleManager`, as an app with its own list of languages uses it.
#[test]
fn an_app_reads_and_changes_only_its_own_language() {
    use std::sync::{Arc, Mutex};
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.state = State::Resumed;
    owner.window_drawn = true;
    owner.thread = Some(THREAD);
    let saved = Arc::new(Mutex::new(Vec::new()));
    let kept = saved.clone();
    owner.start.languages = Some(AppLanguages {
        selected: None,
        inherited: "en-US".into(),
        force_rtl: false,
        choices: Box::new(|| panic!("the app has its own list")),
        save: Box::new(move |tag| {
            kept.lock().unwrap().push(tag.to_owned());
            Ok(())
        }),
    });
    let own = owner.start.bind.package_name.clone();
    let ask = |owner: &mut ActivityAuthority<'_, Recorder>, code, package: &str, tags| {
        let mut request = Writer::default();
        request.interface(facades::LOCALE);
        if code != 3 {
            request.string(package).i32(0);
        }
        if let Some(tags) = tags {
            request.i32(1).string8(Some(tags)).i32(1);
        }
        let reply = owner.answer_locales(&Call {
            node: facades::LOCALE_NODE,
            pid: PID,
            uid: UID,
            code,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &request.bytes,
            objects: &[],
        });
        let mut reader = Reader::new(&reply.bytes);
        match reader.i32().unwrap() {
            0 if reader.is_empty() => Ok(None),
            0 => Ok((reader.i32().unwrap() == 1).then(|| reader.string8().unwrap().unwrap())),
            status => Err(status),
        }
    };
    let tags = |tags: &str| Ok(Some(tags.to_owned()));
    assert_eq!(ask(&mut owner, 3, &own, None), tags("en-US"));
    assert_eq!(ask(&mut owner, 2, &own, None), tags(""));
    assert_eq!(ask(&mut owner, 5, &own, None), Ok(None));
    assert_eq!(ask(&mut owner, 2, "other.app", None), Err(EX_SECURITY));
    let foreign = ask(&mut owner, 1, "other.app", Some("pt-BR"));
    assert_eq!(foreign, Err(EX_SECURITY));
    // It is applied after the call, and only to an Activity on screen.
    assert_eq!(ask(&mut owner, 1, &own, Some("pt-BR")), Ok(None));
    assert!(recorder.languages.borrow().is_empty());
    owner.state = State::Pausing;
    owner.apply_language();
    assert!(recorder.languages.borrow().is_empty());
    owner.state = State::Resumed;
    owner.apply_language();
    owner.apply_language();
    assert_eq!(recorder.languages.borrow().len(), 1);
    assert_eq!(recorder.languages.borrow()[0].1, "pt-BR,en-US");
    assert_eq!(ask(&mut owner, 2, &own, None), tags("pt-BR"));
    // The same one again, and one the runtime cannot bind, change nothing.
    for same in ["pt-BR", "xx"] {
        assert_eq!(ask(&mut owner, 1, &own, Some(same)), Ok(None));
        assert!(!owner.language_due);
    }
    assert_eq!(ask(&mut owner, 1, &own, Some("")), Ok(None));
    assert!(owner.language_due);
    assert_eq!(*saved.lock().unwrap(), ["pt-BR", ""]);

    // The memory of the Mac, its own process and the only user.
    let ask =
        |owner: &mut ActivityAuthority<'_, Recorder>, node, interface, code, words: &[i32]| {
            let mut request = Writer::default();
            request.interface(interface);
            for word in words {
                request.i32(*word);
            }
            owner.answer(&Call {
                node,
                pid: PID,
                uid: UID,
                code,
                security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
                parcel: &request.bytes,
                objects: &[],
            })
        };
    let node = ACTIVITY_MANAGER_NODE;
    let memory = ask(&mut owner, node, ACTIVITY_MANAGER, 78, &[]);
    let mut r = Reader::new(&memory.bytes);
    assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (0, 1));
    let sizes = [(); 4].map(|()| r.i64().unwrap());
    assert!(0 < sizes[1] && sizes[1] <= sizes[2] && sizes[0] == sizes[2]);
    assert_eq!(memory.bytes.len(), 8 + 4 * 8 + 4 + 4 * 8);
    let processes = ask(&mut owner, node, ACTIVITY_MANAGER, 87, &[]);
    let mut r = Reader::new(&processes.bytes);
    assert_eq!([(); 3].map(|()| r.i32().unwrap()), [0, 1, 1]);
    r.string().unwrap();
    assert_eq!(
        (r.i32().unwrap(), r.i32().unwrap()),
        (PID as i32, UID as i32)
    );
    assert_eq!((r.i32().unwrap(), r.string().unwrap()), (1, own.clone()));
    let bad = ask(&mut owner, node, ACTIVITY_MANAGER, 87, &[1]);
    assert_eq!(Reader::new(&bad.bytes).i32().unwrap(), EX_BAD_PARCELABLE);
    let ids = ask(&mut owner, USER_NODE, USER_MANAGER, 23, &[0, 1]);
    assert_eq!(ids.bytes, [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
    let other = ask(&mut owner, USER_NODE, USER_MANAGER, 23, &[10, 1]);
    assert_eq!(Reader::new(&other.bytes).i32().unwrap(), EX_SECURITY);

    // UiModeManager reads the night state of the same configuration.
    let ask = |owner: &ActivityAuthority<'_, Recorder>, code, argument: Option<i32>| {
        let mut request = Writer::default();
        request.interface(facades::UI_MODE);
        if let Some(argument) = argument {
            request.i32(argument);
        }
        let reply = owner.answer_ui_mode(&Call {
            node: facades::UI_MODE_NODE,
            pid: PID,
            uid: UID,
            code,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &request.bytes,
            objects: &[],
        });
        let mut reader = Reader::new(&reply.bytes);
        match reader.i32().unwrap() {
            0 if reader.is_empty() => Ok(None),
            0 => Ok(Some(reader.i32().unwrap())),
            status => Err(status),
        }
    };
    for (ui_mode, night) in [(0x11, 1), (0x21, 2)] {
        owner.start.bind.config.ui_mode = ui_mode;
        assert_eq!(ask(&owner, 7, None), Ok(Some(night)));
    }
    assert_eq!(ask(&owner, 5, None), Ok(Some(1)));
    // An app without the permission is ignored, not refused.
    assert_eq!(ask(&owner, 6, Some(1)), Ok(None));
    assert_eq!(ask(&owner, 7, None), Ok(Some(2)));
    assert_eq!(ask(&owner, 6, Some(9)), Err(EX_ILLEGAL_ARGUMENT));
    assert_eq!(ask(&owner, 7, Some(0)), Err(EX_BAD_PARCELABLE));
    assert_eq!(ask(&owner, 12, Some(1)), Err(EX_UNSUPPORTED_OPERATION));
}

#[cfg(feature = "keystore")]
#[test]
fn a_permission_prompt_answers_the_activity_that_asked_and_the_live_session() {
    use crate::{
        android::{
            package::permission_decl::test_manifest,
            permissions::decisions::{Decision, Decisions},
        },
        platforms::window_actions::WindowActions,
    };
    use std::sync::{Arc, Mutex};
    const POST: &str = "android.permission.POST_NOTIFICATIONS";

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Case {
        Answer(u8),
        /// The window cannot show it.
        Refused,
        /// The Activity never draws.
        Invisible,
        /// The Activity leaves before the user answers.
        Gone,
        /// The record cannot be written.
        Unsaved,
    }
    use Case::*;
    for (case, granted, saved) in [
        (Answer(1), true, Some(Decision::Allow)),
        (Answer(2), false, Some(Decision::DenyOnce)),
        (Answer(0), false, None),
        (Refused, false, None),
        (Invisible, false, None),
        (Gone, true, Some(Decision::Allow)),
        (Unsaved, true, None),
    ] {
        let recorder = Recorder::default();
        let mut owner = ActivityAuthority::new(&recorder, captured_start());
        let _drain = owner.arm_finish(Duration::from_secs(9)).unwrap();
        owner.state = State::Resumed;
        owner.thread = Some(THREAD);
        let package = owner.start.bind.package_name.clone();
        let mut permissions =
            Permissions::new(&test_manifest("android", 35, &[], &[(POST, 1)])).unwrap();
        permissions
            .install(
                UID,
                &test_manifest(&package, 35, &[POST], &[]),
                None,
                || Ok(vec![]),
            )
            .unwrap();
        owner.start.permissions = permissions;
        let record = Arc::new(Mutex::new(None));
        let (read, write) = (record.clone(), record.clone());
        owner.start.user_choices = UserChoices {
            name: "Clock".into(),
            store: Some(ChoiceStore {
                load: Box::new(move || {
                    let recorded = *read.lock().unwrap();
                    Ok(Decisions::of(
                        &recorded.map(|d| (POST, d)).into_iter().collect::<Vec<_>>(),
                    ))
                }),
                save: Box::new(move |names, decision| {
                    if case == Unsaved {
                        return Err(io::ErrorKind::PermissionDenied.into());
                    }
                    assert_eq!(names, [POST]);
                    *write.lock().unwrap() = Some(decision);
                    Ok(())
                }),
            }),
        };
        let (actions, window) = WindowActions::pair().unwrap();
        owner.start.actions = Some(actions);
        let who = "@android:requestPermissions:";
        let asked = owner.request_permissions(7, who.into(), vec![POST.into()]);
        assert_eq!(asked.ok(), Some(0));

        // Nothing is on screen yet, so the request waits and wakes later.
        let event = owner.event_source().unwrap();
        assert!(matches!(
            event,
            Some(HostEvent::DisconnectUntil(..) | HostEvent::Activity { .. })
        ));
        assert!(recorder.sent.borrow().is_empty(), "{case:?}");
        if case == Invisible {
            owner.requests.expire();
        } else {
            owner.window_presented = true;
            window.send(&[u8::from(case != Refused)]).unwrap();
        }
        owner.event_source().unwrap();
        if !matches!(case, Invisible | Refused) {
            let mut shown = [0; 64];
            let size = window.recv(&mut shown).unwrap();
            assert_eq!(
                &shown[..size],
                "\x0b1\nClock\nenvie notificações\n1".as_bytes()
            );
            assert!(recorder.sent.borrow().is_empty(), "{case:?}");
            if case == Gone {
                owner.handoff = handoff::Handoff::Complete(handoff::NEXT + 8);
            }
            let answer = if let Answer(answer) = case { answer } else { 1 };
            window.send(&[answer]).unwrap();
            owner.event_source().unwrap();
        }

        assert_eq!(*record.lock().unwrap(), saved, "{case:?}");
        let sent = recorder.sent.borrow();
        assert_eq!(sent.len(), usize::from(case != Gone), "{case:?}");
        if let Some((_, _, parcel)) = sent.last() {
            let result = transaction::ActivityResult {
                who: Some(who.into()),
                request: 7,
                code: -1,
                data: Some(Box::new(Intent {
                    action: Some("android.content.pm.action.REQUEST_PERMISSIONS".into()),
                    content_user_hint: -2,
                    extras: Some(crate::android::binder::bundle::PrivateExtras::answers(
                        (
                            "android.content.pm.extra.REQUEST_PERMISSIONS_NAMES",
                            &[POST.to_owned()],
                        ),
                        (
                            "android.content.pm.extra.REQUEST_PERMISSIONS_RESULTS",
                            &[if granted { 0 } else { -1 }],
                        ),
                    )),
                    ..Default::default()
                })),
            };
            let token = owner.token();
            let (expected, _) = transaction::schedule(&[Item::Result { token, result }]);
            assert_eq!(parcel.bytes, expected, "{case:?}");
        }
        drop(sent);

        // The rest of the session sees the same answer.
        assert_eq!(owner.notifications_allowed(), granted, "{case:?}");
        let ask = |owner: &mut ActivityAuthority<'_, Recorder>, code, package: &str| {
            let mut w = Writer::default();
            w.interface(facades::PERMISSION_MANAGER);
            w.string(package).string(POST);
            if code == 30 {
                w.string("default:0");
            } else {
                w.i32(0);
            }
            w.i32(0);
            let reply = owner.permission_manager(&Call {
                node: facades::PERMISSION_MANAGER_NODE,
                code,
                uid: UID,
                pid: PID,
                security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
                parcel: &w.bytes,
                objects: &[],
            });
            let mut reply = Reader::new(&reply.bytes);
            (reply.i32().unwrap() == 0).then(|| reply.i32().unwrap())
        };
        let state = if granted { 0 } else { -1 };
        assert_eq!(ask(&mut owner, 30, &package), Some(state));
        // shouldShowRequestPermissionRationale.
        let explain = i32::from(case == Answer(2));
        assert_eq!(ask(&mut owner, 18, &package), Some(explain), "{case:?}");
        assert_eq!(ask(&mut owner, 30, "org.example.other"), None);
        if case == Answer(0) {
            // The user allows it in Aether Settings with the app open.
            *record.lock().unwrap() = Some(Decision::Allow);
            assert!(owner.notifications_allowed());
        }
    }
}

#[test]
fn a_service_in_another_process_starts_it_waits_and_returns_after_its_death() {
    use std::sync::atomic::{AtomicU32, Ordering};
    const BIND: u32 = 37;
    const PUBLISH: u32 = 40;
    const CLASS: &str = "dev.app.Clock";
    const REMOTE: u32 = 500;
    let recorder = Recorder::default();
    let mut plan = captured_start();
    let package = plan.bind.package_name.clone();
    let installed = &mut plan.packages.as_mut().unwrap().packages[0];
    crate::android::package::permission_decl::test_service(&mut installed.manifest, CLASS, "tick");
    crate::android::package::permission_decl::test_process(&mut installed.manifest, ":remote");
    let spawned = Arc::new(AtomicU32::new(0));
    let count = spawned.clone();
    plan.spawn = Some(Box::new(move |sequence| {
        assert_eq!(sequence, 12 + u64::from(count.load(Ordering::Relaxed)));
        Ok(companions::StartedProcess {
            pid: REMOTE + count.fetch_add(1, Ordering::Relaxed),
            elapsed_millis: 5,
            uptime_millis: 4,
        })
    }));
    let mut owner = ActivityAuthority::new(&recorder, plan);
    owner.thread = Some(THREAD);
    owner.state = State::Resumed;
    let codes = |recorder: &Recorder| -> Vec<(u32, u32)> {
        (recorder.sent.borrow_mut().drain(..))
            .map(|(handle, code, _)| (handle, code))
            .collect()
    };
    let intent = |w: &mut Writer| {
        w.i32(1);
        Intent {
            component: Some((package.clone(), CLASS.into())),
            content_user_hint: -2,
            ..Default::default()
        }
        .write(w);
    };
    let from = |owner: &mut ActivityAuthority<'_, Recorder>,
                pid: u32,
                code: u32,
                body: &dyn Fn(&mut Writer, &mut Vec<u64>)| {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(ACTIVITY_MANAGER);
        body(&mut w, &mut objects);
        let reply = owner.answer(&Call {
            node: ACTIVITY_MANAGER_NODE,
            code,
            uid: UID,
            pid,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &w.bytes,
            objects: &objects,
        });
        result(&reply.bytes)
    };
    let bound = from(&mut owner, PID, BIND, &|w, objects| {
        w.handle(objects, THREAD);
        w.null_binder();
        intent(w);
        w.i32(-1);
        w.handle(objects, 81);
        w.i64(1).i32(-1).string(&package).i32(0);
    });
    assert_eq!((bound, spawned.load(Ordering::Relaxed)), ((0, 1), 1));
    // Nothing reaches the service before its process is ready.
    assert!(codes(&recorder).is_empty());

    let attach = |owner: &mut ActivityAuthority<'_, Recorder>, pid, thread, sequence| {
        from(owner, pid, ATTACH_APPLICATION, &|w, objects| {
            w.handle(objects, thread);
            w.i64(sequence);
        })
        .0
    };
    let ready = |owner: &mut ActivityAuthority<'_, Recorder>, pid, sequence| {
        from(owner, pid, FINISH_ATTACH_APPLICATION, &|w, _| {
            w.i64(sequence).i64(0);
        })
        .0
    };
    // Not a process of this session, another start, and out of order.
    assert_eq!(attach(&mut owner, REMOTE + 9, 700, 12), EX_SECURITY);
    assert_eq!(attach(&mut owner, REMOTE, 700, 11), EX_SECURITY);
    assert_eq!(ready(&mut owner, REMOTE, 12), EX_ILLEGAL_STATE);
    assert!(codes(&recorder).is_empty());
    assert_eq!(attach(&mut owner, REMOTE, 700, 12), 0);
    {
        let sent = recorder.sent.borrow();
        assert_eq!((sent[0].0, sent[0].1), (700, bind::BIND_APPLICATION));
        let mut r = Reader::with_objects(&sent[0].2.bytes, &sent[0].2.offsets);
        r.interface(bind::DESCRIPTOR).unwrap();
        assert_eq!(r.string().unwrap(), format!("{package}:remote"));
    }
    codes(&recorder);
    assert_eq!(attach(&mut owner, REMOTE, 700, 12), EX_ILLEGAL_STATE);
    assert_eq!(ready(&mut owner, REMOTE, 12), 0);
    assert_eq!(codes(&recorder), [(700, 3), (700, 11)]);
    let publish = |owner: &mut ActivityAuthority<'_, Recorder>, pid, binder| {
        from(owner, pid, PUBLISH, &|w, objects| {
            push_binder(w, objects, services::FIRST_SERVICE_NODE);
            intent(w);
            w.handle(objects, binder);
        })
        .0
    };
    assert_eq!(publish(&mut owner, REMOTE, 90), 0);
    assert_eq!(codes(&recorder), [(81, 1)]);
    // The thread of one process does not speak for the other.
    let borrowed = from(&mut owner, REMOTE, BIND, &|w, objects| {
        w.handle(objects, THREAD);
    });
    assert_eq!(borrowed.0, EX_SECURITY);

    // Its death leaves the app running, and the service returns later.
    owner.died(90);
    owner.died(700);
    assert_eq!(owner.state, State::Resumed);
    assert!(codes(&recorder).is_empty());
    assert_eq!(attach(&mut owner, REMOTE, 700, 12), EX_SECURITY);
    let due = owner.restart_services().unwrap();
    assert_eq!(spawned.load(Ordering::Relaxed), 1);
    std::thread::sleep(due.saturating_duration_since(Instant::now()));
    assert_eq!(owner.restart_services(), None);
    assert_eq!(spawned.load(Ordering::Relaxed), 2);
    assert_eq!(attach(&mut owner, REMOTE + 1, 701, 13), 0);
    codes(&recorder);
    assert_eq!(ready(&mut owner, REMOTE + 1, 13), 0);
    assert_eq!(codes(&recorder), [(701, 3), (701, 11)]);
    assert_eq!(publish(&mut owner, REMOTE + 1, 91), 0);
    assert_eq!(codes(&recorder), [(81, 1)]);
    assert_eq!(*recorder.forgotten.borrow(), [(90, true), (700, true)]);
    // Whoever was connected is gone: the service ends with it.
    owner.died(81);
    assert_eq!(codes(&recorder), [(701, 12), (701, 4)]);
}

#[test]
fn permission_info_and_exit_reasons_follow_android_15_contracts() {
    let recorder = Recorder::default();
    let mut owner = ActivityAuthority::new(&recorder, captured_start());
    owner.state = State::Resumed;
    owner.start.permissions = crate::android::permissions::Permissions::new(
        &crate::android::package::permission_decl::test_manifest(
            "android",
            35,
            &[],
            &[("android.permission.INTERNET", 0)],
        ),
    )
    .unwrap();
    let package = owner.start.bind.package_name.clone();
    let ctx = b"u:r:untrusted_app:s0:c9,c256,c512,c768\0";

    // Known permission returns non-null PermissionInfo; unknown returns null (0).
    let ask_perm = |owner: &mut ActivityAuthority<'_, Recorder>, name, pkg, flags| {
        let mut w = Writer::default();
        w.interface(facades::PERMISSION_MANAGER);
        w.string(name).string(pkg).i32(flags);
        owner.permission_manager(&Call {
            node: facades::PERMISSION_MANAGER_NODE,
            code: 3,
            uid: UID,
            pid: PID,
            security_context: ctx,
            parcel: &w.bytes,
            objects: &[],
        })
    };
    let known = ask_perm(&mut owner, "android.permission.INTERNET", &package, 0);
    let mut r = Reader::new(&known.bytes);
    assert_eq!(r.i32().unwrap(), 0); // no exception
    assert_eq!(r.i32().unwrap(), 1); // non-null PermissionInfo
    let unknown = ask_perm(&mut owner, "android.permission.FAKE_PACKAGE_SIGNATURE", &package, 0);
    assert_eq!(unknown.bytes, [0; 8]); // no exception, null parcelable
    let foreign = ask_perm(&mut owner, "android.permission.INTERNET", "org.other.app", 0);
    assert_ne!(Reader::new(&foreign.bytes).i32().unwrap(), 0);
    let bad_flags = ask_perm(&mut owner, "android.permission.INTERNET", &package, 1);
    assert_ne!(Reader::new(&bad_flags.bytes).i32().unwrap(), 0);

    // getHistoricalProcessExitReasons (code 228): empty ParceledListSlice for own pkg.
    let ask_exits = |owner: &mut ActivityAuthority<'_, Recorder>, pkg: Option<&str>, user| {
        let mut w = Writer::default();
        w.interface(ACTIVITY_MANAGER);
        match pkg {
            Some(p) => {
                w.string(p);
            }
            None => {
                w.i32(-1);
            }
        }
        w.i32(0).i32(16).i32(user);
        owner.answer(&Call {
            node: ACTIVITY_MANAGER_NODE,
            code: processes::GET_HISTORICAL_PROCESS_EXIT_REASONS,
            uid: UID,
            pid: PID,
            security_context: ctx,
            parcel: &w.bytes,
            objects: &[],
        })
    };
    let own = ask_exits(&mut owner, Some(&package), 0);
    assert_eq!(own.bytes, [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
    let all_own = ask_exits(&mut owner, None, 0);
    assert_eq!(all_own.bytes, own.bytes);
    let other_pkg = ask_exits(&mut owner, Some("org.other.app"), 0);
    assert_eq!(Reader::new(&other_pkg.bytes).i32().unwrap(), EX_SECURITY);
    let other_user = ask_exits(&mut owner, Some(&package), 10);
    assert_eq!(Reader::new(&other_user.bytes).i32().unwrap(), EX_SECURITY);

    // frozenBinderTransactionDetected (code 258, oneway): accepts 4 ints cleanly.
    let mut frozen = Writer::default();
    frozen.interface(ACTIVITY_MANAGER);
    frozen.i32(PID as i32).i32(228).i32(0).i32(-1);
    owner.oneway(&Call {
        node: ACTIVITY_MANAGER_NODE,
        code: processes::FROZEN_BINDER_TRANSACTION_DETECTED,
        uid: UID,
        pid: PID,
        security_context: ctx,
        parcel: &frozen.bytes,
        objects: &[],
    });
}

#[test]
fn a_scheduled_job_runs_with_the_app_open_and_ends_as_the_app_says() {
    const CLASS: &str = "dev.app.Downloads";
    const JOBS: &str = "android.app.job.IJobScheduler";
    const CALLBACK: &str = "android.app.job.IJobCallback";
    const SCHEDULE: u32 = 1;
    const CANCEL: u32 = 4;
    const IN_NAMESPACE: u32 = 8;
    const REASON: u32 = 10;
    let recorder = Recorder::default();
    let begin = |permission: Option<&str>, background: bool| {
        let mut plan = captured_start();
        plan.background = background;
        let installed = &mut plan.packages.as_mut().unwrap().packages[0];
        let manifest = &mut installed.manifest;
        crate::android::package::permission_decl::test_service(manifest, CLASS, "tick");
        crate::android::package::permission_decl::test_guard(manifest, CLASS, permission);
        let mut owner = ActivityAuthority::new(&recorder, plan);
        owner.thread = Some(THREAD);
        owner.state = State::Resumed;
        let profile = facades::Profile::default();
        owner.facades = Some(Facades::new(&recorder, 320, profile));
        owner
    };
    let package = captured_start().bind.package_name;
    let ask = |owner: &mut ActivityAuthority<'_, Recorder>, node, code, bytes: &[u8]| {
        owner.answer(&Call {
            node,
            code,
            uid: UID,
            pid: PID,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: bytes,
            objects: &[],
        })
    };
    // A job as `JobInfo.writeToParcel` has it, without a network.
    let info = |id: i32, class: &str, latency: i64, trigger: bool| {
        let mut w = Writer::default();
        w.i32(id).i32(0).i32(0).i32(0);
        w.string("android.content.ComponentName").string(&package).string(class);
        w.i32(0).i32(if trigger { 1 } else { -1 });
        w.i64(-1).i64(-1).i32(0).i64(-1).i64(-1).i64(-1);
        w.i64(latency).i64(0).i32(0).i32(0).i64(0).i64(0);
        w.i64(30_000).i32(1).i32(1).i32(0).i32(0).i32(300).i32(0).i32(0).i32(-1);
        w.bytes
    };
    let schedule = |owner: &mut ActivityAuthority<'_, Recorder>, info: &[u8]| {
        let mut w = Writer::default();
        w.interface(JOBS).string("work").i32(1).bytes.extend_from_slice(info);
        result(&ask(owner, facades::JOBS_NODE, SCHEDULE, &w.bytes).bytes)
    };
    let about = |owner: &mut ActivityAuthority<'_, Recorder>, code, id: Option<i32>| {
        let mut w = Writer::default();
        w.interface(JOBS).string("work");
        if let Some(id) = id {
            w.i32(id);
        }
        ask(owner, facades::JOBS_NODE, code, &w.bytes).bytes.clone()
    };
    let sent = || -> Vec<(u32, u32, Parcel)> { recorder.sent.borrow_mut().drain(..).collect() };
    let guard = Some("android.permission.BIND_JOB_SERVICE");

    // Refused: no such service, one without the guard, a trigger that nothing
    // follows, and a session without a window.
    let mut open = begin(None, false);
    assert_eq!(schedule(&mut open, &info(7, CLASS, 0, false)).0, EX_ILLEGAL_ARGUMENT);
    let mut hidden = begin(guard, true);
    assert_eq!(schedule(&mut hidden, &info(7, CLASS, 0, false)), (0, 0));
    let mut owner = begin(guard, false);
    assert_eq!(schedule(&mut owner, &info(7, "dev.app.None", 0, false)).0, EX_ILLEGAL_ARGUMENT);
    assert_eq!(schedule(&mut owner, &info(7, CLASS, 0, true)), (0, 0));
    assert_eq!(owner.attend_jobs(), None);

    // One is due, and the other waits for its delay.
    assert_eq!(schedule(&mut owner, &info(7, CLASS, 0, false)), (0, 1));
    assert_eq!(schedule(&mut owner, &info(8, CLASS, 60_000, false)), (0, 1));
    assert_eq!(result(&about(&mut owner, REASON, Some(8))), (0, 9));
    assert_eq!(result(&about(&mut owner, REASON, Some(9))), (0, -2));
    let left = owner.attend_jobs().unwrap() - Instant::now();
    assert!(left > Duration::from_secs(50) && left <= Duration::from_secs(60));
    assert_eq!(result(&about(&mut owner, REASON, Some(7))), (0, -1));
    let codes: Vec<_> = sent().iter().map(|(to, code, _)| (*to, *code)).collect();
    assert_eq!(codes, [(THREAD, 3), (THREAD, 11)], "the service, and its binding");

    let publish = |owner: &mut ActivityAuthority<'_, Recorder>, binder| {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(ACTIVITY_MANAGER);
        let token = services::FIRST_SERVICE_NODE + owner.services.last();
        push_binder(&mut w, &mut objects, token);
        w.i32(1);
        Intent {
            component: Some((package.clone(), CLASS.into())),
            content_user_hint: -2,
            ..Default::default()
        }
        .write(&mut w);
        w.handle(&mut objects, binder);
        let reply = owner.answer(&Call {
            node: ACTIVITY_MANAGER_NODE,
            code: 40,
            uid: UID,
            pid: PID,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &w.bytes,
            objects: &objects,
        });
        assert_eq!(result(&reply.bytes).0, 0);
    };
    publish(&mut owner, 90);
    owner.attend_jobs();
    let started = sent();
    assert_eq!((started[0].0, started[0].1), (90, 1));
    let mut r = Reader::with_objects(&started[0].2.bytes, &started[0].2.offsets);
    r.interface("android.app.job.IJobService").unwrap();
    assert_eq!([r.i32().unwrap(), r.i32().unwrap()], [1, 7]);
    assert_eq!(r.string().unwrap(), "work");
    assert_eq!([0; 3].map(|_| r.i32().unwrap()), [0; 3]);
    let run = r.nullable_local_binder().unwrap().unwrap();
    assert_eq!(run, jobs::FIRST_JOB_NODE);

    let tell = |owner: &mut ActivityAuthority<'_, Recorder>, node, code, id: i32, flag: i32| {
        let mut w = Writer::default();
        w.interface(CALLBACK).i32(id).i32(flag);
        let reply = ask(owner, node, code, &w.bytes);
        i32::from_le_bytes(reply.bytes[..4].try_into().unwrap())
    };
    assert_eq!(tell(&mut owner, run, 3, 7, 1), 0);
    // Another job, and a run that never was.
    assert_eq!(tell(&mut owner, run, 7, 8, 0), EX_SECURITY);
    assert_eq!(tell(&mut owner, run + 1, 7, 7, 0), EX_SECURITY);
    // It failed, so it comes back after its backoff, not at once.
    assert_eq!(tell(&mut owner, run, 7, 7, 1), 0);
    assert_eq!(result(&about(&mut owner, REASON, Some(7))), (0, 9));
    assert_eq!(result(&about(&mut owner, IN_NAMESPACE, None)), (0, 1));
    let left = owner.attend_jobs().unwrap() - Instant::now();
    assert!(left > Duration::from_secs(20) && left <= Duration::from_secs(30));

    // A new one with the same id replaces it. The app cancels while it runs.
    assert_eq!(schedule(&mut owner, &info(7, CLASS, 0, false)), (0, 1));
    owner.attend_jobs();
    publish(&mut owner, 91);
    sent();
    owner.attend_jobs();
    assert_eq!(sent().iter().map(|s| (s.0, s.1)).collect::<Vec<_>>(), [(91, 1)]);
    assert_eq!(result(&about(&mut owner, CANCEL, Some(7))).0, 0);
    assert_eq!(sent().iter().map(|s| (s.0, s.1)).collect::<Vec<_>>(), [(91, 2)]);
    assert_eq!(result(&about(&mut owner, REASON, Some(7))), (0, -2));
    // Asking to run again does not bring a cancelled one back.
    assert_eq!(tell(&mut owner, run + 1, 4, 7, 1), 0);
    owner.attend_jobs();
    assert_eq!(result(&about(&mut owner, REASON, Some(7))), (0, -2));
    // A late word about a run that ended changes nothing.
    assert_eq!(tell(&mut owner, run, 7, 7, 1), 0);
    assert_eq!(result(&about(&mut owner, CANCEL, Some(8))).0, 0);
    assert_eq!(owner.attend_jobs(), None);
}
