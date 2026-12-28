use super::*;
use crate::subsystems::android::activity::tests::{CAPTURES, field, hex, masked};
use std::cell::RefCell;

const UID: u32 = 10009;
const PACKAGE: &str = "org.fossify.math";
const PID: u32 = 4242;
const DENSITY_DPI: u32 = 420;
const TYPE_BINDER: u32 = 0x7362_2a85;
const TYPE_HANDLE: u32 = 0x7368_2a85;
/// The handles the broker gives the app's binders, from this one up.
const FIRST_HANDLE: u32 = 20;

#[derive(Default)]
pub(super) struct Recorder {
    pub(super) forgotten: RefCell<Vec<(u32, bool)>>,
    watched: RefCell<Vec<u32>>,
    refuse_watch: std::cell::Cell<bool>,
    pub(super) sent: RefCell<Vec<(u32, u32, Parcel)>>,
}

impl App for Recorder {
    fn watch(&self, handle: u32) -> io::Result<()> {
        if self.refuse_watch.get() {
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
        self.sent.borrow_mut().push((handle, code, parcel));
        Ok(())
    }
}

struct Captured {
    id: String,
    node: Option<u64>,
    code: u32,
    bytes: Vec<u8>,
    objects: Vec<u64>,
    reply: Option<Vec<u8>>,
}

fn objects(line: &str) -> Vec<u64> {
    match field(line, "objects").unwrap() {
        "-" => Vec::new(),
        list => list.split(',').map(|o| o.parse().unwrap()).collect(),
    }
}

fn node(interface: &str) -> Option<u64> {
    match interface {
        ACCESSIBILITY => Some(ACCESSIBILITY_NODE),
        INPUT_METHOD => Some(INPUT_METHOD_NODE),
        CONNECTIVITY => Some(CONNECTIVITY_NODE),
        NETWORK_MANAGEMENT => Some(NETWORK_MANAGEMENT_NODE),
        VOICE_INTERACTION => Some(VOICE_INTERACTION_NODE),
        _ => None,
    }
}

/// The captured requests to the facades and the client callback, in order.
fn conversation() -> Vec<Captured> {
    let lines: Vec<&str> = CAPTURES.lines().filter(|l| !l.starts_with('#')).collect();
    lines
        .iter()
        .filter(|line| field(line, "dir") == Some("request"))
        .filter(|line| {
            let interface = field(line, "interface").unwrap();
            node(interface).is_some() || interface == INPUT_METHOD_CLIENT
        })
        .map(|line| {
            let id = field(line, "id").unwrap();
            let reply = lines
                .iter()
                .find(|r| field(r, "dir") == Some("reply") && field(r, "id") == Some(id))
                .map(|r| hex(field(r, "hex").unwrap()));
            Captured {
                id: id.into(),
                node: node(field(line, "interface").unwrap()),
                code: field(line, "code").unwrap().parse().unwrap(),
                bytes: hex(field(line, "hex").unwrap()),
                objects: objects(line),
                reply,
            }
        })
        .collect()
}

/// The request as the broker hands it over: each binder of the app becomes
/// a handle, the same one for the same binder; handles stay handles.
fn received(bytes: &[u8], objects: &[u64], handles: &mut Vec<u64>) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    for &offset in objects {
        let at = offset as usize;
        let kind = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let handle = match kind {
            TYPE_BINDER => {
                let pointer = u64::from_le_bytes(bytes[at + 8..at + 16].try_into().unwrap());
                let index = handles
                    .iter()
                    .position(|&p| p == pointer)
                    .unwrap_or_else(|| {
                        handles.push(pointer);
                        handles.len() - 1
                    });
                FIRST_HANDLE + index as u32
            }
            TYPE_HANDLE => u32::from_le_bytes(bytes[at + 8..at + 12].try_into().unwrap()),
            other => panic!("object type {other:#x}"),
        };
        let mut object = Writer::default();
        object
            .i32(TYPE_HANDLE as i32)
            .i32(0)
            .i32(handle as i32)
            .i32(0)
            .i64(0);
        bytes[at..at + 24].copy_from_slice(&object.bytes);
    }
    bytes
}

fn call<'a>(node: u64, code: u32, uid: u32, parcel: &'a [u8], objects: &'a [u64]) -> Call<'a> {
    Call {
        node,
        pid: PID,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        code,
        uid,
        parcel,
        objects,
    }
}

#[test]
fn the_focus_stroke_width_follows_the_density() {
    assert_eq!(pixel_size(4.0, 420), 11);
    assert_eq!(pixel_size(4.0, 160), 4);
    assert_eq!(pixel_size(4.0, 480), 12);
    assert_eq!(pixel_size(4.0, 120), 3);
    assert_eq!(pixel_size(0.1, 160), 1);
    assert_eq!(pixel_size(0.0, 160), 0);
}

#[test]
fn the_captured_answers_are_reproduced() {
    let conversation = conversation();
    let app = Recorder::default();
    let mut facades = Facades::new(&app, DENSITY_DPI, Profile::default());
    let mut handles = Vec::new();
    let (mut answered, mut oneway) = (0, 0);
    let mut callbacks = Vec::new();
    for captured in &conversation {
        let Some(node) = captured.node else {
            callbacks.push(captured);
            continue;
        };
        let parcel = received(&captured.bytes, &captured.objects, &mut handles);
        let call = call(node, captured.code, UID, &parcel, &captured.objects);
        match &captured.reply {
            None => {
                facades.oneway(&call, "dev.aether.probes.counter");
                oneway += 1;
            }
            Some(expected) => {
                let reply = facades.answer(PACKAGE, None, &call);
                assert!(reply.offsets.is_empty(), "reply to {}", captured.id);
                assert_eq!(&reply.bytes, expected, "reply to {}", captured.id);
                answered += 1;
            }
        }
    }
    // Accessibility 3, 19, 25, 26; input method 1, 25, 13; connectivity 32;
    // network management 31; four voice interaction events.
    assert_eq!((answered, oneway), (9, 4));
    // The input method client, the first binder the app sent it.
    let client = FIRST_HANDLE + 1;
    assert_eq!(*app.watched.borrow(), [client]);
    facades.release().unwrap();
    facades.release().unwrap();
    assert_eq!(*app.forgotten.borrow(), [(client, false)]);
    let sent = app.sent.borrow();
    assert_eq!(sent.len(), callbacks.len());
    assert_eq!(callbacks.len(), 1);
    let (handle, code, parcel) = &sent[0];
    assert_eq!((*handle, *code), (client, callbacks[0].code));
    assert!(parcel.offsets.is_empty() && callbacks[0].objects.is_empty());
    assert_eq!(
        masked(&parcel.bytes, &[]),
        masked(&callbacks[0].bytes, &[]),
        "onStartInputResult {}",
        callbacks[0].id
    );
}

fn exception(reply: &Parcel) -> i32 {
    i32::from_le_bytes(reply.bytes[..4].try_into().unwrap())
}

#[test]
fn what_the_facades_cannot_answer_is_refused() {
    let conversation = conversation();
    let find = |node, code| {
        conversation
            .iter()
            .find(|c| c.node == Some(node) && c.code == code)
            .unwrap()
    };
    let app = Recorder::default();
    let mut facades = Facades::new(&app, DENSITY_DPI, Profile::default());
    let mut handles = Vec::new();
    let mut ask = |facades: &mut Facades<'_, Recorder>, captured: &Captured, uid| {
        let parcel = received(&captured.bytes, &captured.objects, &mut handles);
        facades.answer(
            PACKAGE,
            None,
            &call(
                captured.node.unwrap(),
                captured.code,
                uid,
                &parcel,
                &captured.objects,
            ),
        )
    };
    let add = find(INPUT_METHOD_NODE, ADD_INPUT_METHOD_CLIENT);
    let start = find(INPUT_METHOD_NODE, START_INPUT_OR_WINDOW_GAINED_FOCUS_ASYNC);
    let cleartext = find(NETWORK_MANAGEMENT_NODE, SET_UID_CLEARTEXT_NETWORK_POLICY);

    // A start before the client is added, or from another app.
    assert_eq!(
        exception(&ask(&mut facades, start, UID)),
        EX_UNSUPPORTED_OPERATION
    );
    assert_eq!(exception(&ask(&mut facades, add, UID)), 0);
    assert_eq!(
        exception(&ask(&mut facades, add, UID)),
        EX_UNSUPPORTED_OPERATION
    );
    assert_eq!(
        exception(&ask(&mut facades, start, UID + 1)),
        EX_UNSUPPORTED_OPERATION
    );
    assert!(app.sent.borrow().is_empty());
    // A client that died is forgotten.
    facades.died(u64::from(app.watched.borrow()[0]));
    facades.release().unwrap();
    assert_eq!(*app.forgotten.borrow(), [(app.watched.borrow()[0], true)]);
    assert_eq!(
        exception(&ask(&mut facades, start, UID)),
        EX_UNSUPPORTED_OPERATION
    );
    assert!(app.sent.borrow().is_empty());

    // Another app's cleartext policy, or a policy netd would have to apply.
    assert_eq!(
        exception(&ask(&mut facades, cleartext, UID + 1)),
        EX_UNSUPPORTED_OPERATION
    );
    let mut rejecting = cleartext.bytes.clone();
    let len = rejecting.len();
    rejecting[len - 4..].copy_from_slice(&1i32.to_le_bytes());
    let reply = facades.answer(
        PACKAGE,
        None,
        &call(
            NETWORK_MANAGEMENT_NODE,
            SET_UID_CLEARTEXT_NETWORK_POLICY,
            UID,
            &rejecting,
            &[],
        ),
    );
    assert_eq!(exception(&reply), EX_UNSUPPORTED_OPERATION);

    // Another interface on a facade's node.
    let timeout = find(ACCESSIBILITY_NODE, GET_RECOMMENDED_TIMEOUT_MILLIS);
    let reply = facades.answer(
        PACKAGE,
        None,
        &call(
            CONNECTIVITY_NODE,
            GET_PROXY_FOR_NETWORK,
            UID,
            &timeout.bytes,
            &[],
        ),
    );
    assert_eq!(exception(&reply), EX_SECURITY);
    // Codes outside the facades are unknown transactions.
    let reply = facades.answer(
        PACKAGE,
        None,
        &call(ACCESSIBILITY_NODE, 2, UID, &timeout.bytes, &[]),
    );
    assert_eq!(exception(&reply), UNKNOWN_TRANSACTION);
    assert_eq!(facades.reply_flags(9, GET_FOCUS_COLOR), STATUS_CODE);
    assert_eq!(facades.reply_flags(VOICE_INTERACTION_NODE, PING), 0);
}

#[test]
fn captured_ui_feedback_matches_the_query_and_four_oneway_requests() {
    let reference = include_str!("../../../../tests/fixtures/quickcore/facades/audio-feedback.txt");
    assert_eq!(
        crate::shared::algorithms::digest::sha256_hex(reference.as_bytes()),
        "14885f98bebd5bf6b3a1e1046b20619e4f2ea22ef8dc67c644e6c7472d080a33"
    );
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let mut lines = reference.lines();
    for code in [182, 51, 51, 51, 51] {
        let request = lines.next().unwrap();
        assert_eq!(field(request, "dir"), Some("request"));
        assert_eq!(field(request, "interface"), Some(AUDIO));
        assert_eq!(
            field(request, "code").unwrap().parse::<u32>().unwrap(),
            code
        );
        assert!(objects(request).is_empty());
        let bytes = hex(field(request, "hex").unwrap());
        let mut transaction = call(AUDIO_NODE, code, UID, &bytes, &[]);
        if code == audio::NAVIGATION_REPEAT_ENABLED {
            let reply = lines.next().unwrap();
            assert_eq!(field(reply, "dir"), Some("reply"));
            assert_eq!(field(reply, "id"), field(request, "id"));
            assert!(objects(reply).is_empty());
            let actual = owner.answer(PACKAGE, None, &transaction);
            assert_eq!(actual.bytes, hex(field(reply, "hex").unwrap()));
            assert!(actual.offsets.is_empty());
        } else {
            transaction.pid = 0;
            assert!(owner.sound_effect(&transaction).is_ok());
            owner.oneway(&transaction, "org.fossify.math");
        }
    }
    assert!(lines.next().is_none());
    assert!(app.sent.borrow().is_empty() && app.watched.borrow().is_empty());
}

#[test]
fn ui_feedback_exposes_only_the_read_and_the_one_way_effect() {
    let app = Recorder::default();
    for sound_effects in [true, false] {
        let profile = Profile {
            sound_effects,
            ..Profile::default()
        };
        let mut owner = Facades::new(&app, DENSITY_DPI, profile);
        assert!(profile.offers().any(|pair| pair == ("audio", AUDIO_NODE)));
        let mut w = Writer::default();
        w.interface(AUDIO);
        fn query(bytes: &[u8]) -> Call<'_> {
            call(AUDIO_NODE, 182, UID, bytes, &[])
        }
        assert_eq!(owner.answer(PACKAGE, None, &query(&w.bytes)).bytes, [0; 8]);
        for code in [51, 52, 53, 183] {
            assert_eq!(owner.reply_flags(AUDIO_NODE, code), STATUS_CODE);
        }
        w.i32(0);
        assert_eq!(
            exception(&owner.answer(PACKAGE, None, &query(&w.bytes))),
            EX_BAD_PARCELABLE
        );
        for (effect, user, ok) in [
            (0, -2, true),
            (15, 0, true),
            (-1, 0, false),
            (16, 0, false),
            (0, 1, false),
            (0, -1, false),
        ] {
            let mut args = Writer::default();
            args.interface(AUDIO).i32(effect).i32(user);
            fn play(bytes: &[u8]) -> Call<'_> {
                Call {
                    pid: 0,
                    ..call(AUDIO_NODE, 51, UID, bytes, &[])
                }
            }
            assert_eq!(owner.sound_effect(&play(&args.bytes)).is_ok(), ok);
            assert!(
                owner
                    .sound_effect(&Call {
                        objects: &[0],
                        ..play(&args.bytes)
                    })
                    .is_err()
            );
            args.i32(1);
            assert!(owner.sound_effect(&play(&args.bytes)).is_err());
        }
    }
    assert!(app.sent.borrow().is_empty());
}

#[test]
fn velocity_strategy_requires_an_exact_query_and_a_session_snapshot() {
    let app = Recorder::default();
    let profile = Profile::default();
    assert!(profile.offers().any(|pair| pair == ("input", INPUT_NODE)));
    let mut owner = Facades::new(&app, DENSITY_DPI, profile);
    let config = crate::android::settings::captured_provider();
    let mut args = Writer::default();
    args.interface(INPUT);
    let query = call(INPUT_NODE, 1, UID, &args.bytes, &[]);
    let reply = owner.answer(PACKAGE, Some(&config), &query);
    assert!(reply.offsets.is_empty());
    let mut reader = Reader::new(&reply.bytes);
    assert_eq!(reader.i32().unwrap(), 0);
    assert_eq!(reader.nullable_string().unwrap(), None);
    assert!(reader.is_empty());
    assert_eq!(
        exception(&owner.answer(PACKAGE, None, &query)),
        EX_UNSUPPORTED_OPERATION
    );
    assert_eq!(
        exception(&owner.answer(
            PACKAGE,
            Some(&config),
            &Call {
                objects: &[0],
                ..query
            }
        )),
        EX_BAD_PARCELABLE
    );
    // setPointerIcon carries the window token and applies nothing.
    let mut icon = Writer::default();
    icon.interface(INPUT).i32(1).i32(1000).i32(0).i32(-1).i32(0);
    let mut token = Vec::new();
    icon.handle(&mut token, 9);
    let ask = call(INPUT_NODE, SET_POINTER_ICON, UID, &icon.bytes, &token);
    assert_eq!(owner.answer(PACKAGE, None, &ask).bytes, [0; 8]);
    for code in [4, 5, 11, 12] {
        assert_eq!(owner.reply_flags(INPUT_NODE, code), STATUS_CODE);
        assert_eq!(
            exception(&owner.answer(PACKAGE, Some(&config), &Call { code, ..query })),
            UNKNOWN_TRANSACTION
        );
    }
    let mut other = Writer::default();
    other.interface(INPUT_METHOD);
    assert_eq!(
        exception(&owner.answer(
            PACKAGE,
            Some(&config),
            &Call {
                parcel: &other.bytes,
                ..query
            }
        )),
        EX_SECURITY
    );
    args.i32(1);
    assert_eq!(
        exception(&owner.answer(
            PACKAGE,
            Some(&config),
            &call(INPUT_NODE, 1, UID, &args.bytes, &[])
        )),
        EX_BAD_PARCELABLE
    );
}

#[test]
fn input_devices_listener_is_held_once_until_death_or_drain() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let mut w = Writer::default();
    let mut offsets = Vec::new();
    w.interface(INPUT);
    let mut null = Writer::default();
    null.interface(INPUT)
        .i32(TYPE_BINDER as i32)
        .i32(0)
        .i64(0)
        .i64(0)
        .i32(0);
    w.handle(&mut offsets, FIRST_HANDLE);
    let register = |owner: &mut Facades<'_, Recorder>, bytes: &[u8], offsets: &[u64]| {
        exception(&owner.answer(PACKAGE, None, &call(INPUT_NODE, 24, UID, bytes, offsets)))
    };
    assert_eq!(register(&mut owner, &null.bytes, &[]), EX_NULL_POINTER);
    assert_eq!(register(&mut owner, &w.bytes, &[]), EX_BAD_PARCELABLE);
    assert_eq!(
        register(&mut owner, &w.bytes, &[0, offsets[0]]),
        EX_BAD_PARCELABLE
    );
    let mut trailing = w.bytes.clone();
    trailing.extend_from_slice(&[0; 4]);
    assert_eq!(register(&mut owner, &trailing, &offsets), EX_BAD_PARCELABLE);
    app.refuse_watch.set(true);
    assert_eq!(
        register(&mut owner, &w.bytes, &offsets),
        EX_UNSUPPORTED_OPERATION
    );
    assert!(app.watched.borrow().is_empty());
    app.refuse_watch.set(false);
    assert_eq!(register(&mut owner, &w.bytes, &offsets), 0);
    owner.died(u64::from(FIRST_HANDLE) + 1);
    assert_eq!(register(&mut owner, &w.bytes, &offsets), EX_SECURITY);
    assert_eq!(*app.watched.borrow(), [FIRST_HANDLE]);
    owner.died(FIRST_HANDLE.into());
    owner.died(FIRST_HANDLE.into());
    assert_eq!(*app.forgotten.borrow(), [(FIRST_HANDLE, true)]);
    assert_eq!(register(&mut owner, &w.bytes, &offsets), 0);
    owner.release().unwrap();
    owner.release().unwrap();
    assert_eq!(
        *app.forgotten.borrow(),
        [(FIRST_HANDLE, true), (FIRST_HANDLE, false)]
    );
    assert!(app.sent.borrow().is_empty());
}

#[test]
fn device_config_observers_are_released_on_unregister_death_or_drain() {
    let app = Recorder::default();
    let settings = crate::android::settings::captured_provider();
    let profile = Profile::default();
    assert!(
        profile
            .offers()
            .any(|offer| offer == ("content", CONTENT_NODE))
    );
    let mut owner = Facades::new(&app, DENSITY_DPI, profile);
    let send = |owner: &mut Facades<'_, Recorder>, handle, register| {
        let mut writer = Writer::default();
        let mut offsets = vec![];
        writer.interface(content::DESCRIPTOR);
        if register {
            writer
                .i32(1)
                .i32(3)
                .string8(Some("content://settings/config/content_capture"))
                .i32(1);
        }
        writer.handle(&mut offsets, handle);
        if register {
            writer.i32(0).i32(35);
        }
        let query = call(
            CONTENT_NODE,
            if register { 2 } else { 1 },
            UID,
            &writer.bytes,
            &offsets,
        );
        let response = owner.answer(PACKAGE, Some(&settings), &query);
        assert!(response.offsets.is_empty());
        response.bytes.clone()
    };
    app.refuse_watch.set(true);
    assert_ne!(send(&mut owner, 20, true), [0; 4]);
    app.refuse_watch.set(false);
    for id in [20, 20, 21, 22] {
        assert_eq!(send(&mut owner, id, true), [0; 4]);
    }
    for _ in 0..2 {
        assert_eq!(send(&mut owner, 20, false), [0; 4]);
    }
    owner.died(20);
    owner.died(21);
    owner.died(21);
    owner.release().unwrap();
    owner.release().unwrap();
    assert_eq!(*app.watched.borrow(), [20, 21, 22]);
    assert_eq!(
        *app.forgotten.borrow(),
        [(20, false), (21, true), (22, false)]
    );
    assert!(app.sent.borrow().is_empty());
}

#[test]
fn config_observation_cannot_authorize_other_content_or_notify_writes() {
    let app = Recorder::default();
    let settings = crate::android::settings::captured_provider();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let request = |uri: &str, user, sdk| {
        let mut writer = Writer::default();
        let mut offsets = vec![];
        writer
            .interface(content::DESCRIPTOR)
            .i32(1)
            .i32(3)
            .string8(Some(uri))
            .i32(1);
        writer.handle(&mut offsets, FIRST_HANDLE);
        writer.i32(user).i32(sdk);
        (writer.bytes, offsets)
    };
    let valid = "content://settings/config/content_capture";
    for (uri, user, sdk) in [
        (valid, 1, 35),
        (valid, 0, 24),
        ("content://settings/config/input_native_boot", 0, 35),
        ("content://other/config/content_capture", 0, 35),
        ("content://settings/config/content_capture/extra", 0, 35),
        ("content://settings/config/content_capture?key=other", 0, 35),
        ("content://settings/config/device_config_overrides", 0, 35),
        ("content://settings", 0, 35),
        ("content://settings/", 0, 35),
        ("content://settings/system/", 0, 35),
        ("content://settings/system/a/b", 0, 35),
        ("content://settings/system?key=other", 0, 35),
        ("content://settings/other", 0, 35),
        ("content://other/system", 0, 35),
        ("content://settings/system", 1, 35),
    ] {
        let (bytes, offsets) = request(uri, user, sdk);
        let query = call(CONTENT_NODE, 2, UID, &bytes, &offsets);
        assert_eq!(
            exception(&owner.answer(PACKAGE, Some(&settings), &query)),
            EX_SECURITY
        );
    }
    let (bytes, offsets) = request(valid, 0, 35);
    let query = call(CONTENT_NODE, 2, UID, &bytes, &offsets);
    for bad in [
        Call {
            uid: UID + 1,
            ..query
        },
        Call {
            security_context: b"",
            ..query
        },
    ] {
        assert_eq!(
            exception(&owner.answer(PACKAGE, Some(&settings), &bad)),
            EX_SECURITY
        );
    }
    assert_eq!(exception(&owner.answer(PACKAGE, None, &query)), EX_SECURITY);
    assert_eq!(
        exception(&owner.answer(
            PACKAGE,
            Some(&settings),
            &Call {
                objects: &[],
                ..query
            }
        )),
        EX_BAD_PARCELABLE
    );
    let mut extra = bytes.clone();
    extra.extend([0; 4]);
    assert_eq!(
        exception(&owner.answer(
            PACKAGE,
            Some(&settings),
            &Call {
                parcel: &extra,
                ..query
            }
        )),
        EX_BAD_PARCELABLE
    );
    // The settings of the session change only by their own provider.
    let mut w = Writer::default();
    w.interface(content::DESCRIPTOR).i32(1).i32(1).i32(1);
    w.string8(Some("content://settings/system/font_scale"));
    w.null_binder();
    w.i32(0).i32(1).i32(0).i32(35).string(PACKAGE);
    let notice = call(CONTENT_NODE, content::NOTIFY, UID, &w.bytes, &[]);
    assert_eq!(
        exception(&owner.answer(PACKAGE, Some(&settings), &notice)),
        EX_SECURITY
    );
    assert!(app.watched.borrow().is_empty());
}

#[test]
fn an_app_observes_the_settings_tables() {
    let app = Recorder::default();
    let settings = crate::android::settings::captured_provider();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    for (handle, kind, uri, descendants) in [
        // What TextKeyListener registers on the first key.
        (20, 1, "content://settings/system", 1),
        (21, 3, "content://settings/secure/accessibility_enabled", 0),
        (22, 3, "content://settings/system/font_scale", 1),
    ] {
        let mut writer = Writer::default();
        let mut offsets = vec![];
        writer
            .interface(content::DESCRIPTOR)
            .i32(1)
            .i32(kind)
            .string8(Some(uri))
            .i32(descendants);
        writer.handle(&mut offsets, handle);
        writer.i32(0).i32(35);
        let query = call(CONTENT_NODE, 2, UID, &writer.bytes, &offsets);
        assert_eq!(
            exception(&owner.answer(PACKAGE, Some(&settings), &query)),
            0,
            "{uri}"
        );
    }
    assert_eq!(*app.watched.borrow(), [20, 21, 22]);
}

#[test]
fn tracker_absence_is_scoped_to_the_no_ime_profile() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let mut args = Writer::default();
    args.interface(INPUT_METHOD);
    let query = call(INPUT_METHOD_NODE, 36, UID, &args.bytes, &[]);
    let reply = owner.answer(PACKAGE, None, &query);
    assert!(reply.offsets.is_empty());
    let mut reader = Reader::new(&reply.bytes);
    assert_eq!(reader.i32().unwrap(), 0);
    assert_eq!(reader.nullable_local_binder().unwrap(), None);
    assert!(reader.is_empty());
    assert_eq!(
        exception(&owner.answer(
            PACKAGE,
            None,
            &Call {
                security_context: b"",
                ..query
            }
        )),
        EX_SECURITY
    );
    assert_eq!(
        exception(&owner.answer(
            PACKAGE,
            None,
            &Call {
                objects: &[0],
                ..query
            }
        )),
        EX_BAD_PARCELABLE
    );
    assert_eq!(owner.reply_flags(INPUT_METHOD_NODE, 35), STATUS_CODE);
    owner.profile.ime_selected = true;
    assert_eq!(owner.reply_flags(INPUT_METHOD_NODE, 36), STATUS_CODE);
    owner.profile.ime_selected = false;
    args.i32(1);
    assert_eq!(
        exception(&owner.answer(
            PACKAGE,
            None,
            &call(INPUT_METHOD_NODE, 36, UID, &args.bytes, &[])
        )),
        EX_BAD_PARCELABLE
    );
    assert!(app.sent.borrow().is_empty());
}

#[test]
fn virtual_keyboard_is_the_only_input_device_and_preserves_key_behaviors() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let mut request = Writer::default();
    request.interface(INPUT);
    let ids = owner.answer(
        PACKAGE,
        None,
        &call(INPUT_NODE, 3, UID, &request.bytes, &[]),
    );
    assert!(ids.offsets.is_empty());
    let mut r = Reader::new(&ids.bytes);
    assert_eq!(r.i32().unwrap(), 0);
    assert_eq!(r.i32().unwrap(), 1);
    let id = r.i32().unwrap();
    assert_eq!(id, -1);
    assert!(r.is_empty());

    request.i32(id);
    let result = owner.answer(
        PACKAGE,
        None,
        &call(INPUT_NODE, 2, UID, &request.bytes, &[]),
    );
    assert!(result.offsets.is_empty());
    let mut r = Reader::new(&result.bytes);
    fn words<const N: usize>(r: &mut Reader<'_>) -> [i32; N] {
        std::array::from_fn(|_| r.i32().unwrap())
    }
    assert_eq!(words(&mut r), [0, 1, id, 1]);
    let path = b"/system/usr/keychars/Virtual.kcm\0";
    assert_eq!(r.take(path.len()).unwrap(), path);
    assert_eq!(words(&mut r), [4, 0, 107]);
    let mut last = 0;
    let mut checked = 0;
    for _ in 0..107 {
        let [code, label, number] = words(&mut r);
        assert!(code > last);
        last = code;
        let mut behaviors = Vec::new();
        loop {
            match r.i32().unwrap() {
                0 => break,
                1 => behaviors.push(words::<4>(&mut r)),
                _ => panic!("invalid behavior tag"),
            }
        }
        match code {
            29 => {
                assert_eq!((label, number), (65, 0));
                assert_eq!(
                    behaviors,
                    [
                        [0x100001, 97, 0, 0],
                        [0x100000, 65, 0, 0],
                        [1, 65, 0, 0],
                        [0, 97, 0, 0]
                    ]
                );
            }
            144 => {
                assert_eq!((label, number), (48, 48));
                assert_eq!(behaviors, [[0x200000, 48, 0, 0], [0, 0, 124, 0]]);
            }
            _ => continue,
        }
        checked += 1;
    }
    assert_eq!(checked, 2);
    assert_eq!(words(&mut r), [0, 0, 0, id, 1, 0]);
    assert_eq!(r.string().unwrap(), "Virtual");
    assert_eq!(words(&mut r), [0, 0, 0]);
    assert_eq!(
        r.string().unwrap(),
        "a718a782d34bc767f4689c232d64d527998ea7fd"
    );
    assert_eq!(words(&mut r), [0, 0x301, 2]);
    assert_eq!(r.string8().unwrap(), None);
    assert_eq!(r.string8().unwrap(), None);
    assert_eq!(words(&mut r), [0, 0, 0, 0, 0, -1, -1, -1, 1, 0, 0]);
    assert!(r.is_empty());
    assert!(app.watched.borrow().is_empty());
}

#[test]
fn querying_input_devices_cannot_acquire_a_host_device_or_change_the_set() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let mut args = Writer::default();
    args.interface(INPUT);
    let short = call(INPUT_NODE, 2, UID, &args.bytes, &[]);
    assert_eq!(
        exception(&owner.answer(PACKAGE, None, &short)),
        EX_BAD_PARCELABLE
    );
    for code in [2, 3] {
        assert_eq!(
            exception(&owner.answer(
                PACKAGE,
                None,
                &Call {
                    code,
                    security_context: b"",
                    ..short
                }
            )),
            EX_SECURITY
        );
        assert_eq!(
            exception(&owner.answer(
                PACKAGE,
                None,
                &Call {
                    code,
                    objects: &[0],
                    ..short
                }
            )),
            EX_BAD_PARCELABLE
        );
    }
    args.i32(0);
    let query = call(INPUT_NODE, 2, UID, &args.bytes, &[]);
    assert_eq!(owner.answer(PACKAGE, None, &query).bytes, [0; 8]);
    assert_eq!(
        exception(&owner.answer(PACKAGE, None, &Call { code: 3, ..query })),
        EX_BAD_PARCELABLE
    );
    args.i32(-1);
    assert_eq!(
        exception(&owner.answer(PACKAGE, None, &call(INPUT_NODE, 2, UID, &args.bytes, &[]))),
        EX_BAD_PARCELABLE
    );
    assert!(app.watched.borrow().is_empty());
    assert!(app.sent.borrow().is_empty());
}

#[test]
fn captured_virtual_keyboard_differs_only_in_its_session_generation() {
    let reference =
        include_bytes!("../../../../tests/fixtures/quickcore/facades/virtual-keyboard.parcel");
    assert_eq!(
        crate::shared::algorithms::digest::sha256_hex(reference),
        "bcd1f981b6f2b9ac2bf18007090381dfc361ebdf81e10313b48a268dd6026b01"
    );
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let mut args = Writer::default();
    args.interface(INPUT).i32(-1);
    let actual = owner.answer(PACKAGE, None, &call(INPUT_NODE, 2, UID, &args.bytes, &[]));
    assert!(actual.offsets.is_empty());
    assert_eq!(actual.bytes.len(), reference.len());
    // InputDevice.writeToParcel puts generation after KCM and id.
    // Compare every original byte and explicitly retain the observed delta.
    let differences: Vec<_> = actual
        .bytes
        .iter()
        .zip(reference)
        .enumerate()
        .filter_map(|(offset, (&a, &b))| (a != b).then_some((offset, a, b)))
        .collect();
    assert_eq!(differences, [(6552, 1, 3)]);
}

#[test]
fn an_app_learns_which_keys_the_window_sends() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let mut ask = |id: i32, mask: i32, keys: &[i32], room: i32| {
        let mut args = Writer::default();
        args.interface(INPUT).i32(id).i32(mask).i32(keys.len() as i32);
        for key in keys {
            args.i32(*key);
        }
        args.i32(room);
        owner.answer(PACKAGE, None, &call(INPUT_NODE, 6, UID, &args.bytes, &[]))
    };
    let words = |parcel: Parcel| -> Vec<i32> {
        (parcel.bytes.chunks_exact(4))
            .map(|word| i32::from_le_bytes(word.try_into().unwrap()))
            .collect()
    };
    // Any source: A, Enter, a camera button and the up arrow.
    let any = -256;
    let keys = [29, 66, 27, 19];
    assert_eq!(words(ask(-1, any, &keys, 4)), [0, 1, 4, 1, 1, 0, 1]);
    assert_eq!(words(ask(-1, any, &[27], 1)), [0, 0, 1, 0]);
    // A touch screen has no keys, and there is no other device.
    assert_eq!(words(ask(-1, 0x1002, &keys, 4)), [0, 0, 4, 0, 0, 0, 0]);
    assert_eq!(words(ask(3, any, &keys, 4)), [0, 0, 4, 0, 0, 0, 0]);
    assert_eq!(exception(&ask(-1, any, &keys, 3)), EX_BAD_PARCELABLE);
}

#[test]
fn virtual_key_feedback_is_scoped_to_the_session_without_an_actuator() {
    let profile = Profile::default();
    assert!(
        profile
            .offers()
            .any(|pair| pair == ("vibrator_manager", VIBRATOR_MANAGER_NODE))
    );
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, profile);
    let mut args = Writer::default();
    args.interface(VIBRATOR_MANAGER);
    let uid_offset = args.bytes.len();
    args.i32(UID as i32).i32(0).string("example.app");
    let effect_offset = args.bytes.len();
    args.i32(1).i32(1).i32(-1).i32(0);
    fn feedback<'a>(bytes: &'a [u8], objects: &'a [u64]) -> Call<'a> {
        Call {
            pid: 0,
            ..call(VIBRATOR_MANAGER_NODE, 9, UID, bytes, objects)
        }
    }
    let request = feedback(&args.bytes, &[]);
    assert!(virtual_key_feedback(&request, "example.app").unwrap());
    owner.oneway(&request, "example.app");
    assert!(app.sent.borrow().is_empty() && app.watched.borrow().is_empty());
    assert!(!virtual_key_feedback(&request, "another.app").unwrap());
    assert!(!virtual_key_feedback(&feedback(&args.bytes, &[0]), "example.app").unwrap());
    assert_eq!(owner.reply_flags(VIBRATOR_MANAGER_NODE, 9), STATUS_CODE);
    for (at, value) in [
        (uid_offset, -1_i32),
        (uid_offset, UID as i32 + 1),
        (uid_offset + 4, 1),
        (effect_offset, 10004),
        (effect_offset + 4, 2),
        (effect_offset + 12, 1),
    ] {
        let mut changed = args.bytes.clone();
        changed[at..at + 4].copy_from_slice(&value.to_le_bytes());
        assert!(!virtual_key_feedback(&feedback(&changed, &[]), "example.app").unwrap());
    }
    for end in 0..args.bytes.len() {
        assert!(!matches!(
            virtual_key_feedback(&feedback(&args.bytes[..end], &[]), "example.app"),
            Ok(true)
        ));
    }
    args.i32(0);
    assert!(!virtual_key_feedback(&feedback(&args.bytes, &[]), "example.app").unwrap());
}

#[test]
fn captured_virtual_key_feedback() {
    let reference =
        include_str!("../../../../tests/fixtures/quickcore/facades/virtual-key-feedback.txt");
    assert_eq!(
        crate::shared::algorithms::digest::sha256_hex(reference.as_bytes()),
        "87ae3bdeb261d22c4168ea86e831fb62f5cd89accfc75a6a1ef10b6a6d774707"
    );
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    assert_eq!(reference.lines().count(), 4);
    for line in reference.lines() {
        assert_eq!(field(line, "dir"), Some("request"));
        assert_eq!(field(line, "sender"), Some("org.fossify.math"));
        assert_eq!(field(line, "target"), Some("system_server"));
        assert_eq!(field(line, "interface"), Some(VIBRATOR_MANAGER));
        assert_eq!(field(line, "code"), Some("9"));
        assert!(objects(line).is_empty());
        let bytes = hex(field(line, "hex").unwrap());
        let request = Call {
            pid: 0,
            ..call(VIBRATOR_MANAGER_NODE, 9, UID, &bytes, &[])
        };
        assert!(virtual_key_feedback(&request, "org.fossify.math").unwrap());
        owner.oneway(&request, "org.fossify.math");
    }
    assert!(app.sent.borrow().is_empty() && app.watched.borrow().is_empty());
}

#[test]
fn enabled_accessibility_list_respects_the_profile_and_user() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    for user in [0, USER_CURRENT, USER_CURRENT_OR_SELF, 1, -1] {
        let mut writer = Writer::default();
        writer.interface(ACCESSIBILITY).i32(-1).i32(user);
        let request = call(
            ACCESSIBILITY_NODE,
            GET_ENABLED_ACCESSIBILITY_SERVICE_LIST,
            UID,
            &writer.bytes,
            &[],
        );
        let result = owner.answer(PACKAGE, None, &request);
        if matches!(user, 0 | USER_CURRENT | USER_CURRENT_OR_SELF) {
            assert_eq!(result.bytes, [0; 8]);
            assert!(result.offsets.is_empty());
        } else {
            assert_ne!(exception(&result), 0);
        }
        let extra_object = Call {
            objects: &[0],
            ..request
        };
        assert_ne!(exception(&owner.answer(PACKAGE, None, &extra_object)), 0);
        writer.i32(0);
        assert_ne!(
            exception(&owner.answer(
                PACKAGE,
                None,
                &call(
                    ACCESSIBILITY_NODE,
                    GET_ENABLED_ACCESSIBILITY_SERVICE_LIST,
                    UID,
                    &writer.bytes,
                    &[]
                )
            )),
            0
        );
    }
    let custom = Profile {
        custom_accessibility: true,
        ..Profile::default()
    };
    assert!(!custom.offers().any(|(name, _)| name == "accessibility"));
    assert_eq!(
        Facades::new(&app, DENSITY_DPI, custom)
            .reply_flags(ACCESSIBILITY_NODE, GET_ENABLED_ACCESSIBILITY_SERVICE_LIST),
        STATUS_CODE
    );
}

#[test]
fn clipboard_reads_return_the_empty_session_without_acquiring_content() {
    let app = Recorder::default();
    let profile = Profile::default();
    assert!(
        profile
            .offers()
            .any(|pair| pair == ("clipboard", CLIPBOARD_NODE))
    );
    let mut owner = Facades::new(&app, DENSITY_DPI, profile);
    let mut request = Writer::default();
    request
        .interface(clipboard::DESCRIPTOR)
        .string(PACKAGE)
        .i32(-1)
        .i32(0)
        .i32(0);
    for code in [clipboard::GET, clipboard::DESCRIPTION] {
        let query = call(CLIPBOARD_NODE, code, UID, &request.bytes, &[]);
        let response = owner.answer(PACKAGE, None, &query);
        assert_eq!(response.bytes, [0; 8]);
        assert!(response.offsets.is_empty());
    }
    // Clip sources and access notifications belong to system callers.
    for code in [2, 10, 11, 12] {
        assert_eq!(owner.reply_flags(CLIPBOARD_NODE, code), STATUS_CODE);
        let query = call(CLIPBOARD_NODE, code, UID, &request.bytes, &[]);
        assert_eq!(
            exception(&owner.answer(PACKAGE, None, &query)),
            UNKNOWN_TRANSACTION
        );
    }
    assert_eq!(owner.reply_flags(CLIPBOARD_NODE, PING), 0);
    assert_eq!(owner.reply_flags(CLIPBOARD_NODE, INTERFACE), 0);
    owner.release().unwrap();
    assert!(app.watched.borrow().is_empty());
    assert!(app.forgotten.borrow().is_empty());
    assert!(app.sent.borrow().is_empty());
}

#[test]
fn clipboard_does_not_accept_another_identity_or_malformed_request() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    for (package, attribution, user, device) in [
        ("org.other.app", None, 0, 0),
        (PACKAGE, Some("ungranted"), 0, 0),
        (PACKAGE, Some(""), 0, 0),
        (PACKAGE, None, 1, 0),
        (PACKAGE, None, -2, 0),
        (PACKAGE, None, 0, 1),
    ] {
        let mut request = Writer::default();
        request.interface(clipboard::DESCRIPTOR).string(package);
        match attribution {
            Some(tag) => request.string(tag),
            None => request.i32(-1),
        };
        request.i32(user).i32(device);
        for code in [clipboard::GET, clipboard::DESCRIPTION] {
            let query = call(CLIPBOARD_NODE, code, UID, &request.bytes, &[]);
            assert_eq!(exception(&owner.answer(PACKAGE, None, &query)), EX_SECURITY);
        }
    }
    let mut request = Writer::default();
    request
        .interface(clipboard::DESCRIPTOR)
        .string(PACKAGE)
        .i32(-1)
        .i32(0)
        .i32(0);
    let query = call(
        CLIPBOARD_NODE,
        clipboard::DESCRIPTION,
        UID,
        &request.bytes,
        &[],
    );
    assert_eq!(
        exception(&owner.answer(
            PACKAGE,
            None,
            &Call {
                security_context: b"",
                ..query
            }
        )),
        EX_SECURITY
    );
    assert_eq!(
        exception(&owner.answer(
            PACKAGE,
            None,
            &Call {
                objects: &[0],
                ..query
            }
        )),
        EX_BAD_PARCELABLE
    );
    assert_eq!(
        exception(&owner.answer(
            PACKAGE,
            None,
            &Call {
                parcel: &request.bytes[..request.bytes.len() - 4],
                ..query
            }
        )),
        EX_BAD_PARCELABLE
    );
    let mut extra = request.bytes.clone();
    extra.extend([0; 4]);
    assert_eq!(
        exception(&owner.answer(
            PACKAGE,
            None,
            &Call {
                parcel: &extra,
                ..query
            }
        )),
        EX_BAD_PARCELABLE
    );
    let mut wrong = Writer::default();
    wrong.interface(ACCESSIBILITY);
    assert_eq!(
        exception(&owner.answer(
            PACKAGE,
            None,
            &Call {
                parcel: &wrong.bytes,
                ..query
            }
        )),
        EX_SECURITY
    );
    assert!(app.watched.borrow().is_empty());
    assert!(app.sent.borrow().is_empty());
}

#[test]
fn only_a_known_readable_key_can_be_observed_in_global_settings() {
    let app = Recorder::default();
    let settings = crate::android::settings::captured_provider();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    fn request(uri: &str, descendants: bool, user: i32, sdk: i32) -> (Vec<u8>, Vec<u64>) {
        let mut w = Writer::default();
        let mut offsets = Vec::new();
        w.interface(content::DESCRIPTOR)
            .i32(1)
            .i32(3)
            .string8(Some(uri))
            .i32(i32::from(descendants));
        w.handle(&mut offsets, FIRST_HANDLE);
        w.i32(user).i32(sdk);
        (w.bytes, offsets)
    }
    let key_uri = "content://settings/global/animator_duration_scale";
    for (uri, descendants, user, sdk) in [
        ("content://settings/global", false, 0, 35),
        (
            "content://settings/global/animator_duration_scale/other",
            false,
            0,
            35,
        ),
        (
            "content://settings/global/animator_duration_scale?other=1",
            false,
            0,
            35,
        ),
        (key_uri, true, 0, 35),
        (key_uri, false, 1, 35),
        (key_uri, false, 0, 24),
    ] {
        let (bytes, offsets) = request(uri, descendants, user, sdk);
        assert_eq!(
            exception(&owner.answer(
                PACKAGE,
                Some(&settings),
                &call(CONTENT_NODE, content::REGISTER, UID, &bytes, &offsets)
            )),
            EX_SECURITY
        );
    }
    let (bytes, offsets) = request(key_uri, false, 0, 35);
    let query = call(CONTENT_NODE, content::REGISTER, UID, &bytes, &offsets);
    for bad in [
        Call {
            uid: UID + 1,
            ..query
        },
        Call {
            security_context: b"",
            ..query
        },
    ] {
        assert_eq!(
            exception(&owner.answer(PACKAGE, Some(&settings), &bad)),
            EX_SECURITY
        );
    }
    assert_eq!(owner.answer(PACKAGE, Some(&settings), &query).bytes, [0; 4]);
    assert_eq!(*app.watched.borrow(), [FIRST_HANDLE]);
    // Flutter watches another animation scale, with the same observer here.
    let other = "content://settings/global/transition_animation_scale";
    let (bytes, offsets) = request(other, false, 0, 35);
    let query = call(CONTENT_NODE, content::REGISTER, UID, &bytes, &offsets);
    assert_eq!(owner.answer(PACKAGE, Some(&settings), &query).bytes, [0; 4]);
    owner.release().unwrap();
    assert_eq!(*app.forgotten.borrow(), [(FIRST_HANDLE, false)]);
}

#[test]
fn media_observers_hear_what_r1_would_tell_them() {
    let app = Recorder::default();
    let settings = crate::android::settings::captured_provider();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let images = "content://media/external/images/media";
    for (step, (uri, descendants)) in [
        (images, true),
        (images, false),
        ("content://media/external/images/media/5", false),
        ("content://media/external/video/media", true),
        ("content://media", true),
    ]
    .into_iter()
    .enumerate()
    {
        let mut offsets = Vec::new();
        let mut w = Writer::default();
        w.interface(content::DESCRIPTOR)
            .i32(1)
            .i32(3)
            .string8(Some(uri))
            .i32(i32::from(descendants));
        w.handle(&mut offsets, FIRST_HANDLE + step as u32);
        w.i32(0).i32(35);
        let query = call(CONTENT_NODE, content::REGISTER, UID, &w.bytes, &offsets);
        assert_eq!(owner.answer(PACKAGE, Some(&settings), &query).bytes, [0; 4]);
    }
    assert!(owner.observes_media());
    let told = |owner: &Facades<'_, Recorder>, uri: &str| {
        app.sent.borrow_mut().clear();
        owner.changed(5, &[uri.to_owned()], None);
        let sent = app.sent.borrow();
        sent.iter()
            .map(|one| one.0 - FIRST_HANDLE)
            .collect::<Vec<_>>()
    };
    // Its own row, whoever wants descendants, and never a similar name.
    assert_eq!(told(&owner, &format!("{images}/5")), [0, 2, 4]);
    assert_eq!(told(&owner, &format!("{images}/55")), [0, 4]);
    // The whole collection reaches the observers above and below it.
    assert_eq!(told(&owner, images), [0, 1, 2, 4]);
    owner.died(u64::from(FIRST_HANDLE + 4));
    assert_eq!(told(&owner, &format!("{images}/55")), [0]);
    owner.release().unwrap();
    assert!(!owner.observes_media());
}

#[test]
fn a_provider_is_observed_and_announced_only_where_it_is_known() {
    let app = Recorder::default();
    let settings = crate::android::settings::captured_provider();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let notes = "content://dev.other.notes/notes";
    let watch = |owner: &mut Facades<'_, Recorder>, uri: &str, handle: u32| {
        let (mut w, mut offsets) = (Writer::default(), Vec::new());
        w.interface(content::DESCRIPTOR).i32(1).i32(1);
        w.string8(Some(uri)).i32(1);
        w.handle(&mut offsets, handle);
        w.i32(0).i32(35);
        let query = call(CONTENT_NODE, content::REGISTER, UID, &w.bytes, &offsets);
        owner.answer(PACKAGE, Some(&settings), &query).bytes == [0; 4]
    };
    // The change that `handle` made, and who hears it as its own or not.
    let notify = |owner: &mut Facades<'_, Recorder>, uri: &str, from: Option<u32>, own, flags| {
        app.sent.borrow_mut().clear();
        let (mut w, mut offsets) = (Writer::default(), Vec::new());
        w.interface(content::DESCRIPTOR).i32(1).i32(1).i32(1);
        w.string8(Some(uri));
        match from {
            Some(handle) => w.handle(&mut offsets, handle),
            None => w.null_binder(),
        }
        w.i32(own).i32(flags).i32(0).i32(35).string(PACKAGE);
        let query = call(CONTENT_NODE, content::NOTIFY, UID, &w.bytes, &offsets);
        let done = owner.answer(PACKAGE, Some(&settings), &query).bytes == [0; 4];
        let heard = Vec::from_iter(app.sent.borrow().iter().map(|one| one.0));
        done.then_some(heard)
    };
    assert!(!watch(&mut owner, notes, 70));
    assert_eq!(notify(&mut owner, notes, None, 0, 1), None);
    owner.admit_authority(notes);
    assert!(watch(&mut owner, notes, 70) && watch(&mut owner, "content://dev.other.notes", 71));
    assert!(!owner.observes_media());
    assert!(!watch(&mut owner, "content://dev.other.notes2/notes", 72));
    assert_eq!(notify(&mut owner, notes, None, 0, 1), Some(vec![70, 71]));
    assert_eq!(notify(&mut owner, notes, Some(70), 0, 1), Some(vec![71]));
    assert_eq!(
        notify(&mut owner, notes, Some(70), 1, 1),
        Some(vec![70, 71])
    );
    // Those that want descendants are left out of the exact URI.
    assert_eq!(notify(&mut owner, notes, None, 0, 2), Some(vec![71]));
    owner.release().unwrap();
}

#[test]
fn android_reference_ui_mode_and_search_read_parcels_match_wire_codec() {
    let captured = include_str!("../../../../tests/fixtures/quickcore/r1-ui-search-read.tsv");
    let package = "dev.aether.probes.parcelread";
    let component = "dev.aether.probes.parcelread.ParcelReadProbe$PlainActivity";
    let mut rows = captured.lines().filter(|line| !line.starts_with('#'));
    assert_eq!(rows.next(), Some("name\tcode\trequest_hex\treply_hex"));
    for (name, code, descriptor) in [
        ("ui5", "5", "android.app.IUiModeManager"),
        ("ui7", "7", "android.app.IUiModeManager"),
        ("ui27", "27", "android.app.IUiModeManager"),
        ("searchOwn", "1", "android.app.ISearchManager"),
        ("searchNull", "1", "android.app.ISearchManager"),
    ] {
        let fields: Vec<_> = rows.next().unwrap().split('\t').collect();
        assert_eq!(fields.len(), 4);
        assert_eq!(&fields[..2], &[name, code]);
        let request = hex(fields[2]);
        let reply = hex(fields[3]);
        let mut reader = Reader::new(&request);
        reader.interface(descriptor).unwrap();
        let mut writer = Writer::default();
        writer.interface(descriptor);
        match name {
            "searchOwn" => {
                assert_eq!(reader.i32().unwrap(), 1);
                assert_eq!(reader.string().unwrap(), package);
                assert_eq!(reader.string().unwrap(), component);
                writer.i32(1).string(package).string(component);
            }
            "searchNull" => {
                assert_eq!(reader.i32().unwrap(), 0);
                writer.i32(0);
            }
            _ => (),
        }
        assert!(reader.is_empty());
        assert_eq!(writer.bytes, request);
        let mut expected = Writer::default();
        expected.i32(0);
        if name == "ui27" {
            expected.f32(0.0);
        } else {
            expected.i32(i32::from(matches!(name, "ui5" | "ui7")));
        }
        assert_eq!(expected.bytes, reply);
    }
    assert!(rows.next().is_none());
}

#[test]
fn android_reference_ui_mode_callback_matches_translated_wire_codec() {
    let captured = include_str!("../../../../tests/fixtures/quickcore/r1-uimode-callback.tsv");
    let mut rows = captured.lines().filter(|line| !line.starts_with('#'));
    assert_eq!(
        rows.next(),
        Some(
            "objectOffset\trequestSize\theaderHex\treplyHex\trawCalls\trawCode\trawFlags\tcallerUid\trawBits\tcallbackHex"
        )
    );
    let fields: Vec<_> = rows.next().unwrap().split('\t').collect();
    assert_eq!(fields.len(), 10);
    assert!(rows.next().is_none());
    let offset = fields[0].parse::<u64>().unwrap();
    let size = fields[1].parse::<usize>().unwrap();
    let header = hex(fields[2]);
    let reply = hex(fields[3]);
    assert_eq!(&fields[4..9], &["1", "1", "17", "1000", "1056964608"]);
    assert!(crate::subsystems::android::binder::valid_transaction_flags(
        17, false
    ));
    let mut request = Writer::default();
    request.interface("android.app.IUiModeManager");
    assert_eq!(request.bytes, header);
    // Only the observable header and object span were captured on Android.
    // The broker supplies the translated handle here; no pointer from the
    // reference process is recreated or accepted as a live identity.
    let mut objects = Vec::new();
    request.handle(&mut objects, FIRST_HANDLE);
    assert_eq!(objects, [offset]);
    assert_eq!(request.bytes.len(), size);
    let mut reader = Reader::with_objects(&request.bytes, &objects);
    reader.interface("android.app.IUiModeManager").unwrap();
    assert_eq!(reader.handle().unwrap(), FIRST_HANDLE);
    assert!(reader.is_empty());
    let mut unlisted = Reader::new(&request.bytes);
    unlisted.interface("android.app.IUiModeManager").unwrap();
    assert!(unlisted.handle().is_err());
    let mut expected = Writer::default();
    expected.i32(0);
    assert_eq!(expected.bytes, reply);
    let callback = hex(fields[9]);
    let mut reader = Reader::new(&callback);
    reader
        .interface("android.app.IUiModeManagerCallback")
        .unwrap();
    assert_eq!(reader.i32().unwrap() as u32, 0.5f32.to_bits());
    assert!(reader.is_empty());
    let mut encoded = Writer::default();
    encoded
        .interface("android.app.IUiModeManagerCallback")
        .f32(0.5);
    // WorkSource 2000 belongs to the AVD shell's setting mutation. The
    // callback descriptor and float have exactly the same wire layout.
    assert_eq!(&encoded.bytes[8..], &callback[8..]);
}

fn enqueue(
    package: &str,
    token: u32,
    callback: Option<u32>,
    duration: i32,
    display: i32,
) -> Parcel {
    let mut w = Writer::default();
    let mut offsets = vec![];
    w.interface(toast::DESCRIPTOR).string(package);
    w.handle(&mut offsets, token);
    w.i32(1)
        .i32(1)
        .string8(Some("Ação"))
        .i32(duration)
        .i32(1)
        .i32(display);
    match callback {
        Some(h) => w.handle(&mut offsets, h),
        None => w.null_binder(),
    }
    Parcel::new(w.bytes, offsets)
}

fn toast_call(data: &Parcel) -> Call<'_> {
    call(
        NOTIFICATION_NODE,
        toast::ENQUEUE,
        UID,
        &data.bytes,
        &data.offsets,
    )
}

#[test]
fn toast_callbacks_follow_receipts_and_expire_without_polling() {
    use std::time::{Duration, Instant};
    for (duration, delay) in [(0, 2000), (1, 3500)] {
        let app = Recorder::default();
        let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
        let data = enqueue(PACKAGE, 31, Some(32), duration, 0);
        let before = Instant::now();
        let reply = owner.answer_with_toast(PACKAGE, None, &toast_call(&data), |action| {
            assert!(matches!(action, ToastAction::Show("Ação", long) if long == (duration == 1)));
            Ok(true)
        });
        assert_eq!(reply.bytes, [0, 0, 0, 0, 1, 0, 0, 0]);
        let after = Instant::now();
        let expiry = owner
            .toast_deadline(before, || unreachable!())
            .unwrap()
            .unwrap();
        assert!(expiry >= before + Duration::from_millis(delay));
        assert!(expiry <= after + Duration::from_millis(delay));
        assert_eq!(*app.watched.borrow(), [31, 32]);
        assert_eq!(app.sent.borrow().len(), 1);
        assert!(app.forgotten.borrow().is_empty());
        assert_eq!(
            owner
                .answer_with_toast(PACKAGE, None, &toast_call(&data), |_| unreachable!())
                .bytes,
            [0; 8]
        );
        assert!(owner.toast_deadline(expiry, || Ok(true)).unwrap().is_none());
        assert!(
            owner
                .toast_deadline(expiry, || unreachable!())
                .unwrap()
                .is_none()
        );
        let mut callback = Writer::default();
        callback.interface("android.app.ITransientNotificationCallback");
        let sent = app.sent.borrow();
        assert_eq!(sent.len(), 2);
        for (index, (handle, code, parcel)) in sent.iter().enumerate() {
            assert_eq!((*handle, *code), (32, index as u32 + 1));
            assert_eq!(parcel.bytes, callback.bytes);
            assert!(parcel.offsets.is_empty());
        }
        owner.release().unwrap();
        assert_eq!(*app.forgotten.borrow(), [(31, false), (32, false)]);
    }
}

#[test]
fn refused_or_dead_toast_never_reports_a_false_receipt() {
    for refused in [true, false] {
        let app = Recorder::default();
        let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
        let data = enqueue(PACKAGE, 31, Some(32), 0, 0);
        let reply = owner.answer_with_toast(PACKAGE, None, &toast_call(&data), |_| Ok(!refused));
        if refused {
            assert_eq!(reply.bytes, [0; 8]);
            assert!(app.sent.borrow().is_empty());
            assert_eq!(*app.forgotten.borrow(), [(31, false), (32, false)]);
        } else {
            owner.died(32);
            assert!(
                owner
                    .toast_deadline(std::time::Instant::now(), || Ok(true))
                    .unwrap()
                    .is_none()
            );
            assert_eq!(app.sent.borrow().len(), 1);
            assert_eq!(*app.forgotten.borrow(), [(32, true), (31, false)]);
        }
        owner.release().unwrap();
        assert_eq!(app.forgotten.borrow().len(), 2);
    }
}

#[test]
fn toast_cancel_requires_the_active_token() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let data = enqueue(PACKAGE, 31, None, 0, 0);
    let reply = owner.answer_with_toast(PACKAGE, None, &toast_call(&data), |_| Ok(true));
    assert_eq!(reply.bytes, [0, 0, 0, 0, 1, 0, 0, 0]);
    let mut count = 0;
    for (token, expected) in [(30, 0), (31, 1), (31, 1)] {
        let mut w = Writer::default();
        let mut offsets = vec![];
        w.interface(toast::DESCRIPTOR).string(PACKAGE);
        w.handle(&mut offsets, token);
        let query = call(NOTIFICATION_NODE, toast::CANCEL, UID, &w.bytes, &offsets);
        let reply = owner.answer_with_toast(PACKAGE, None, &query, |action| {
            assert!(matches!(action, ToastAction::Hide));
            count += 1;
            Ok(true)
        });
        assert_eq!(reply.bytes, [0; 4]);
        assert_eq!(count, expected);
    }
    assert_eq!(*app.forgotten.borrow(), [(31, false)]);
    assert!(app.sent.borrow().is_empty());
}

#[test]
fn malformed_toasts_and_other_session_identities_never_reach_the_window() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let mut trailing = enqueue(PACKAGE, 31, None, 0, 0);
    trailing.bytes.push(0);
    let mut forwarded = enqueue(PACKAGE, 31, Some(32), 0, 0);
    forwarded.offsets.pop();
    let mut extra = enqueue(PACKAGE, 31, Some(32), 0, 0);
    extra.offsets.push(0);
    for bad in [
        trailing,
        forwarded,
        extra,
        enqueue(PACKAGE, 0, None, 0, 0),
        enqueue(PACKAGE, 31, Some(31), 0, 0),
        enqueue(PACKAGE, 31, None, 2, 0),
    ] {
        let reply = owner.answer_with_toast(PACKAGE, None, &toast_call(&bad), |_| unreachable!());
        assert_eq!(exception(&reply), EX_BAD_PARCELABLE);
    }
    let target = enqueue(PACKAGE, 31, None, 0, 1);
    assert_eq!(
        owner
            .answer_with_toast(PACKAGE, None, &toast_call(&target), |_| unreachable!())
            .bytes,
        [0; 8]
    );
    let foreign = enqueue("another.app", 31, None, 0, 0);
    for query in [
        toast_call(&foreign),
        Call {
            security_context: b"",
            ..toast_call(&target)
        },
    ] {
        let reply = owner.answer_with_toast(PACKAGE, None, &query, |_| unreachable!());
        assert_eq!(exception(&reply), EX_SECURITY);
    }
    assert!(app.watched.borrow().is_empty());
    assert_eq!(owner.reply_flags(NOTIFICATION_NODE, 4), STATUS_CODE);
}

#[test]
fn toast_releases_the_two_exported_objects_on_drain_or_lost_receipt() {
    for drain in [true, false] {
        let app = Recorder::default();
        let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
        let data = enqueue(PACKAGE, 31, Some(32), 0, 0);
        let reply = owner.answer_with_toast(PACKAGE, None, &toast_call(&data), |_| Ok(true));
        assert_eq!(reply.bytes, [0, 0, 0, 0, 1, 0, 0, 0]);
        if !drain {
            let expiry = std::time::Instant::now() + std::time::Duration::from_secs(5);
            assert!(
                owner
                    .toast_deadline(expiry, || Ok(false))
                    .unwrap()
                    .is_none()
            );
        }
        owner.release().unwrap();
        assert_eq!(app.sent.borrow().len(), 1);
        assert_eq!(*app.forgotten.borrow(), [(31, false), (32, false)]);
    }
}

/// `NotificationChannel.writeToParcel` with a sound, a vibration pattern and
/// the effect r1 derives from it.
fn channel(w: &mut Writer, id: &str, name: &str, importance: i32, group: Option<&str>) {
    w.i32(1).string(id).i32(1).string(name).i32(0);
    w.i32(importance).i32(1).i32(1);
    w.i32(1)
        .i32(1)
        .string8(Some("content://settings/system/notification_sound"));
    w.i32(1).i32(1).i64(250);
    w.i32(1).i32(1).i32(4).i32(8).i32(7).i32(9).i32(-1);
    w.i32(4).i32(0).i32(1).i32(1).i32(0);
    w.i32(i32::from(group.is_some()));
    if let Some(group) = group {
        w.string(group);
    }
    w.i32(1).i32(5).i32(4).i32(0).i32(0).i32(0);
    w.i32(1).string("tag").i32(-1977).i32(0);
    w.i32(0).i32(-1).i32(-1000).i32(-1).i32(-1);
    w.i32(0).i32(0).i64(-1).i32(0);
}

fn ask(
    owner: &mut Facades<'_, Recorder>,
    node: u64,
    code: u32,
    objects: &[u64],
    fields: impl FnOnce(&mut Writer),
) -> Vec<u8> {
    let mut w = Writer::default();
    w.interface(descriptor(node).unwrap());
    fields(&mut w);
    let query = call(node, code, UID, &w.bytes, objects);
    let reply = owner.answer(PACKAGE, None, &query);
    reply.bytes.clone()
}

fn status(reply: &[u8]) -> i32 {
    Reader::new(reply).i32().unwrap()
}

#[test]
fn channels_follow_the_r1_rules_and_belong_to_the_package() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let create =
        |owner: &mut Facades<'_, Recorder>, id: &str, name: &str, level, group: Option<&str>| {
            status(&ask(owner, NOTIFICATION_NODE, channels::CREATE, &[], |w| {
                w.string(PACKAGE).i32(1).i32(1);
                w.string("android.app.NotificationChannel").i32(1);
                channel(w, id, name, level, group);
            }))
        };
    let list = |owner: &mut Facades<'_, Recorder>, package: &str| {
        ask(owner, NOTIFICATION_NODE, channels::LIST, &[], |w| {
            w.string(PACKAGE).string(package).i32(0);
        })
    };
    let count = |reply: &[u8]| {
        let mut r = Reader::new(reply);
        assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (0, 1));
        r.i32().unwrap()
    };
    assert_eq!(
        list(&mut owner, PACKAGE),
        [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(status(&list(&mut owner, "another.app")), EX_SECURITY);
    for (id, name, level, group) in [
        ("a", "", 3, None),
        ("a", "A", 6, None),
        ("a", "A", -1, None),
        ("a", "A", 3, Some("missing")),
        ("miscellaneous", "A", 3, None),
    ] {
        assert_eq!(
            create(&mut owner, id, name, level, group),
            EX_ILLEGAL_ARGUMENT
        );
    }
    assert_eq!(count(&list(&mut owner, PACKAGE)), 0);
    assert_eq!(create(&mut owner, "a", "A", 3, None), 0);
    let get = |owner: &mut Facades<'_, Recorder>| {
        ask(owner, NOTIFICATION_NODE, channels::GET, &[], |w| {
            w.string(PACKAGE).i32(0).string(PACKAGE).string("a");
        })
    };
    // The answer is what r1 stores: no DND bypass, the package's lock screen
    // visibility, the original importance and no field locked by the user.
    let mut stored = Writer::default();
    channel(&mut stored, "a", "A", 3, None);
    let reply = get(&mut owner);
    assert_eq!(status(&reply), 0);
    assert_eq!(reply.len(), stored.bytes.len() + 8);
    let changed: Vec<(i32, i32)> = reply[8..]
        .chunks_exact(4)
        .zip(stored.bytes.chunks_exact(4))
        .filter(|(a, b)| a != b)
        .map(|(a, b)| (status(b), status(a)))
        .collect();
    assert_eq!(changed, [(1, 0), (1, -1000), (4, 0), (-1000, 3)]);
    // An app can rename and lower its channel, not raise it.
    assert_eq!(create(&mut owner, "a", "B", 5, None), 0);
    let raised = get(&mut owner);
    assert_ne!(raised, reply);
    assert_eq!(create(&mut owner, "a", "B", 3, None), 0);
    assert_eq!(get(&mut owner), raised);
    assert_eq!(count(&list(&mut owner, PACKAGE)), 1);
    let delete = |owner: &mut Facades<'_, Recorder>, id: &str| {
        status(&ask(owner, NOTIFICATION_NODE, channels::DELETE, &[], |w| {
            w.string(PACKAGE).string(id);
        }))
    };
    assert_eq!(delete(&mut owner, "miscellaneous"), EX_ILLEGAL_ARGUMENT);
    assert_eq!(delete(&mut owner, "a"), 0);
    assert_eq!(get(&mut owner), [0; 8]);
    assert_eq!(count(&list(&mut owner, PACKAGE)), 0);
    // Recreating it brings back what it was.
    assert_eq!(create(&mut owner, "a", "B", 5, None), 0);
    assert_eq!(get(&mut owner), raised);
    // Notifications are off and nothing is active.
    let enabled = ask(&mut owner, NOTIFICATION_NODE, channels::ENABLED, &[], |w| {
        w.string(PACKAGE);
    });
    assert_eq!(enabled, [0; 8]);
    // The user allows them in the middle of the session.
    owner.allow_notifications(true);
    let enabled = ask(&mut owner, NOTIFICATION_NODE, channels::ENABLED, &[], |w| {
        w.string(PACKAGE);
    });
    assert_eq!(enabled, [0, 0, 0, 0, 1, 0, 0, 0]);
}

#[test]
fn full_screen_intents_follow_the_installed_permission_of_the_caller() {
    let app = Recorder::default();
    for allowed in [false, true] {
        let mut owner =
            Facades::new(&app, DENSITY_DPI, Profile::default()).with_full_screen_intents(allowed);
        let mut asked = |uid: u32, package: &str| {
            ask(
                &mut owner,
                NOTIFICATION_NODE,
                channels::FULL_SCREEN,
                &[],
                |w| {
                    w.i32(1).i32(64).i32(PID as i32).i32(uid as i32).i32(0);
                    w.string(package).i32(-1);
                },
            )
        };
        assert_eq!(
            asked(UID, PACKAGE),
            [0, 0, 0, 0, u8::from(allowed), 0, 0, 0]
        );
        assert_eq!(status(&asked(UID + 1, PACKAGE)), EX_SECURITY);
        assert_eq!(status(&asked(UID, "dev.other")), EX_SECURITY);
    }
}

#[test]
fn app_active_notifications_and_notification_delegates_match_r1_contracts() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());

    let active = ask(&mut owner, NOTIFICATION_NODE, channels::APP_ACTIVE, &[], |w| {
        w.string(PACKAGE).i32(0);
    });
    assert_eq!(active, [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
    let foreign_pkg = ask(&mut owner, NOTIFICATION_NODE, channels::APP_ACTIVE, &[], |w| {
        w.string("dev.other").i32(0);
    });
    assert_eq!(status(&foreign_pkg), EX_SECURITY);
    let foreign_user = ask(&mut owner, NOTIFICATION_NODE, channels::APP_ACTIVE, &[], |w| {
        w.string(PACKAGE).i32(10);
    });
    assert_eq!(status(&foreign_user), EX_SECURITY);

    let delegate = ask(&mut owner, NOTIFICATION_NODE, channels::GET_DELEGATE, &[], |w| {
        w.string(PACKAGE);
    });
    assert_eq!(delegate, [0, 0, 0, 0, 255, 255, 255, 255]);
    let foreign_delegate = ask(&mut owner, NOTIFICATION_NODE, channels::GET_DELEGATE, &[], |w| {
        w.string("dev.other");
    });
    assert_eq!(status(&foreign_delegate), EX_SECURITY);

    let clear = ask(&mut owner, NOTIFICATION_NODE, channels::SET_DELEGATE, &[], |w| {
        w.string(PACKAGE).i32(-1);
    });
    assert_eq!(clear, [0, 0, 0, 0]);
    let set_other = ask(&mut owner, NOTIFICATION_NODE, channels::SET_DELEGATE, &[], |w| {
        w.string(PACKAGE).string("dev.other");
    });
    assert_eq!(status(&set_other), EX_SECURITY);
    let set_foreign_caller = ask(&mut owner, NOTIFICATION_NODE, channels::SET_DELEGATE, &[], |w| {
        w.string("dev.other").i32(-1);
    });
    assert_eq!(status(&set_foreign_caller), EX_SECURITY);
}

/// What reaches the Mac: `+number alert title|text` or `-number`.
fn post(
    owner: &mut Facades<'_, Recorder>,
    code: u32,
    fields: impl FnOnce(&mut Writer, &mut Vec<u64>),
) -> (i32, Vec<String>) {
    let (mut w, mut offsets, mut told) = (Writer::default(), Vec::new(), Vec::new());
    w.interface(toast::DESCRIPTOR);
    fields(&mut w, &mut offsets);
    let query = call(NOTIFICATION_NODE, code, UID, &w.bytes, &offsets);
    let reply = owner.answer_with_toast(PACKAGE, None, &query, |action| {
        told.push(match action {
            ToastAction::Notify(number, notice, alert) => {
                format!("+{number} {alert} {}|{}", notice.title, notice.text)
            }
            ToastAction::Withdraw(number) => format!("-{number}"),
            _ => panic!("no toast"),
        });
        Ok(true)
    });
    (status(&reply.bytes), told)
}

fn own_sender(w: &mut Writer, offsets: &mut Vec<u64>, node: i64) {
    w.i32(1);
    offsets.push(w.bytes.len() as u64);
    w.i32(0x7362_2a85).i32(0).i64(node).i64(node).i32(0);
}

/// The timer of the Fossify Clock: icon, two senders, extras, one button.
fn timer(w: &mut Writer, offsets: &mut Vec<u64>, flags: i32, channel: &str, text: &str) {
    timer_with(w, offsets, flags, channel, text, 0);
}

/// `public` is how many versions for a locked screen lie one inside another.
fn timer_with(
    w: &mut Writer,
    offsets: &mut Vec<u64>,
    flags: i32,
    channel: &str,
    text: &str,
    public: u8,
) {
    w.i32(1).null_binder();
    w.i64(5).i64(5);
    let icon = |w: &mut Writer| {
        w.i32(1).i32(2).string(PACKAGE).i32(7).i32(0).i32(0);
        w.i32(0).i32(5);
    };
    icon(w);
    w.i32(0);
    own_sender(w, offsets, 900);
    own_sender(w, offsets, 901);
    w.i32(0).i32(0).i32(0).i32(0);
    w.i32(4).i32(flags).i32(0).i32(-1);
    w.i32(1)
        .i32(4)
        .i32(4)
        .i32(0)
        .i32(0)
        .i32(0)
        .i32(0)
        .i32(-1977);
    w.i32(2).i64(500).i64(500);
    w.i32(0).i32(0).i32(0).i32(0).i32(0).i32(1);
    w.string8(None).string8(None).string8(None);
    let mut extras = Writer::default();
    extras.i32(4);
    extras.string("android.title").i32(0).string("Timer");
    extras.string("android.appInfo").i32(4).i32(8).i64(-1);
    extras
        .string("android.text")
        .i32(10)
        .i32(1)
        .string8(Some(text));
    extras
        .string("spans")
        .i32(10)
        .i32(0)
        .string8(Some("x"))
        .i32(9);
    w.i32(extras.bytes.len() as i32).i32(0x4C44_4E42);
    w.bytes.extend(extras.bytes);
    w.i32(1).i32(1);
    icon(w);
    w.i32(1).string8(Some("Dismiss"));
    own_sender(w, offsets, 902);
    w.i32(-1).i32(-1).i32(1).i32(0).i32(0).i32(0);
    w.i32(0).i32(0).i32(1);
    if public == 0 {
        w.i32(0);
    } else {
        w.i32(1);
        timer_with(w, offsets, 0, "public", "hidden", public - 1);
        w.i32(1).string8(Some("shortcut")).i32(1).string("locus");
        w.i32(0).i32(1).i32(1).string8(Some("settings")).i32(0);
        w.i32(1).i32(0).i32(0).i32(600).i32(0).i32(0).i32(0).i32(0);
        w.i32(1).i32(0).i32(1).i32(4).i32(8).i64(9);
    }
    w.i32(0);
    w.i32(1).string8(Some(channel));
    w.i64(0);
}

#[test]
fn a_notification_reaches_the_mac_once_and_leaves_with_its_cancel() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    for (id, level) in [("loud", 4), ("quiet", 2), ("off", 0)] {
        ask(&mut owner, NOTIFICATION_NODE, channels::CREATE, &[], |w| {
            w.string(PACKAGE).i32(1).i32(1);
            w.string("android.app.NotificationChannel").i32(1);
            channel(w, id, id, level, None);
        });
    }
    let enqueue = |owner: &mut Facades<'_, Recorder>, id: i32, flags, channel: &str, text: &str| {
        post(owner, channels::ENQUEUE, |w, offsets| {
            w.string(PACKAGE).string(PACKAGE).i32(-1).i32(id).i32(1);
            timer(w, offsets, flags, channel, text);
            w.i32(0);
        })
    };
    let nothing = (0, Vec::new());
    assert_eq!(
        enqueue(&mut owner, 1, 0, "loud", "a"),
        nothing,
        "not allowed"
    );
    owner.allow_notifications(true);
    let told = |line: &str| (0, vec![line.to_owned()]);
    assert_eq!(
        enqueue(&mut owner, 1, 0, "loud", "a\u{1b}b"),
        told("+1 true Timer|a b")
    );
    assert_eq!(
        enqueue(&mut owner, 1, 0x2, "loud", "c"),
        told("+1 false Timer|c")
    );
    assert_eq!(
        enqueue(&mut owner, 1, 0x2, "loud", "c"),
        nothing,
        "unchanged"
    );
    assert_eq!(
        enqueue(&mut owner, 2, 0, "quiet", "d"),
        told("+2 false Timer|d")
    );
    assert_eq!(enqueue(&mut owner, 3, 0, "off", "e"), nothing);
    assert_eq!(enqueue(&mut owner, 3, 0, "missing", "e"), nothing);
    let long = "é".repeat(5000);
    let (_, lines) = enqueue(&mut owner, 4, 0x40, "loud", &long);
    assert!(lines[0].len() < 2100 && lines[0].ends_with('…'));
    let cancel = |owner: &mut Facades<'_, Recorder>, package: &str, id: i32| {
        post(owner, 8, |w, _| {
            w.string(PACKAGE).string(package).i32(-1).i32(id).i32(0);
        })
    };
    assert_eq!(cancel(&mut owner, "another.app", 1).0, EX_SECURITY);
    use crate::platforms::window_actions::Reply;
    assert_eq!(owner.notice_answered(Reply::Tapped(1)), Some(900));
    assert_eq!(owner.notice_answered(Reply::Button(1, 0)), Some(902));
    assert_eq!(owner.notice_answered(Reply::Button(1, 1)), None);
    assert_eq!(owner.notice_answered(Reply::Tapped(77)), None);
    assert_eq!(enqueue(&mut owner, 9, 0x10, "loud", "auto").0, 0);
    assert_eq!(owner.notice_answered(Reply::Tapped(4)), Some(900));
    assert_eq!(owner.notice_answered(Reply::Tapped(4)), None, "auto cancel");
    assert_eq!(enqueue(&mut owner, 9, 0, "loud", "x").0, 0);
    assert_eq!(owner.notice_answered(Reply::Dismissed(5)), Some(901));
    assert_eq!(cancel(&mut owner, PACKAGE, 9), nothing, "dismissed");
    assert_eq!(cancel(&mut owner, PACKAGE, 1), told("-1"));
    assert_eq!(cancel(&mut owner, PACKAGE, 1), nothing);
    assert_eq!(owner.notice_answered(Reply::Tapped(1)), None, "canceled");
    // Everything goes, even what claims to be of a service.
    let all = post(&mut owner, 1, |w, _| {
        w.string(PACKAGE).i32(0);
    });
    assert_eq!(all, (0, vec!["-2".to_owned(), "-3".to_owned()]));
    assert_eq!(
        enqueue(&mut owner, 1, 0, "loud", "f"),
        told("+6 true Timer|f")
    );
}

/// A reminder of the Fossify Calendar carries what a locked screen shows.
#[test]
fn a_version_for_the_locked_screen_does_not_hide_the_channel() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    owner.allow_notifications(true);
    ask(&mut owner, NOTIFICATION_NODE, channels::CREATE, &[], |w| {
        w.string(PACKAGE).i32(1).i32(1);
        w.string("android.app.NotificationChannel").i32(1);
        channel(w, "loud", "loud", 4, None);
    });
    // One inside another is not read, and is shown without a sound.
    for (public, line) in [(1, "+1 true Timer|event"), (2, "+2 false Timer|event")] {
        let told = post(&mut owner, channels::ENQUEUE, |w, offsets| {
            w.string(PACKAGE).string(PACKAGE).i32(-1);
            w.i32(i32::from(public)).i32(1);
            timer_with(w, offsets, 0, "loud", "event", public);
            w.i32(0);
        });
        assert_eq!(told, (0, vec![line.to_owned()]));
    }
}

#[test]
fn the_notification_of_a_service_leaves_with_the_service() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    owner.allow_notifications(true);
    ask(&mut owner, NOTIFICATION_NODE, channels::CREATE, &[], |w| {
        w.string(PACKAGE).i32(1).i32(1);
        w.string("android.app.NotificationChannel").i32(1);
        channel(w, "loud", "loud", 4, None);
    });
    let mut told = Vec::new();
    let mut tell = |action: ToastAction<'_>| {
        told.push(match action {
            ToastAction::Notify(number, notice, alert) => {
                format!("+{number} {alert} {} {}", notice.sticky(), notice.text)
            }
            ToastAction::Withdraw(number) => format!("-{number}"),
            _ => panic!("no toast"),
        });
        Ok(true)
    };
    let (mut w, mut offsets) = (Writer::default(), Vec::new());
    timer(&mut w, &mut offsets, 0, "loud", "alarm");
    for id in [7, 8] {
        let mut request = Reader::with_objects(&w.bytes, &offsets);
        assert!(owner.post_service(id, &mut request, &mut tell).is_ok());
    }
    // One is let go and stays, the other leaves at once.
    owner.end_service(7, false, &mut tell);
    assert_eq!(told, ["+1 true true alarm", "+2 true true alarm"]);
    let cancel = |owner: &mut Facades<'_, Recorder>, id: i32| {
        post(owner, 8, |w, _| {
            w.string(PACKAGE).string(PACKAGE).i32(-1).i32(id).i32(0);
        })
    };
    // The app cannot take away what its service still holds.
    assert_eq!(cancel(&mut owner, 8), (0, Vec::new()));
    assert_eq!(cancel(&mut owner, 7), (0, vec!["-1".to_owned()]));
    // An update by the app keeps it as the one of the service.
    let update = post(&mut owner, channels::ENQUEUE, |w, offsets| {
        w.string(PACKAGE).string(PACKAGE).i32(-1).i32(8).i32(1);
        timer(w, offsets, 0, "loud", "ringing");
        w.i32(0);
    });
    assert_eq!(update, (0, vec!["+2 false Timer|ringing".to_owned()]));
    assert_eq!(cancel(&mut owner, 8), (0, Vec::new()));
    let mut gone = Vec::new();
    owner.end_service(8, true, |action| {
        if let ToastAction::Withdraw(number) = action {
            gone.push(number);
        }
        Ok(true)
    });
    assert_eq!(gone, [2]);
}

#[test]
fn a_notification_is_bounded_and_an_unknown_form_does_not_reach_the_app() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    owner.allow_notifications(true);
    let start = |w: &mut Writer, caller: &str| {
        w.string(PACKAGE).string(caller).i32(-1).i32(1);
    };
    for (caller, user) in [("another.app", 0), (PACKAGE, 10)] {
        let refused = post(&mut owner, channels::ENQUEUE, |w, offsets| {
            start(w, caller);
            w.i32(1);
            timer(w, offsets, 0, "a", "b");
            w.i32(user);
        });
        assert_eq!(refused, (EX_SECURITY, Vec::new()));
    }
    let null = post(&mut owner, channels::ENQUEUE, |w, _| {
        start(w, PACKAGE);
        w.i32(0).i32(0);
    });
    assert_eq!(null.0, EX_ILLEGAL_ARGUMENT);
    // Cut anywhere, it is shown or not, and never fails the app.
    let (mut whole, mut offsets) = (Writer::default(), Vec::new());
    timer(&mut whole, &mut offsets, 0, "a", "b");
    for end in (0..whole.bytes.len()).step_by(4) {
        let (code, _) = post(&mut owner, channels::ENQUEUE, |w, objects| {
            start(w, PACKAGE);
            w.i32(1);
            let base = w.bytes.len() as u64;
            w.bytes.extend_from_slice(&whole.bytes[..end]);
            w.i32(0);
            objects.extend(
                offsets
                    .iter()
                    .filter(|at| **at + 24 <= end as u64)
                    .map(|at| at + base),
            );
        });
        assert_eq!(code, 0, "{end}");
    }
}

#[test]
fn channel_groups_carry_their_live_channels() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let reply = ask(&mut owner, NOTIFICATION_NODE, 30, &[], |w| {
        w.string(PACKAGE).i32(1).i32(1);
        w.string("android.app.NotificationChannelGroup").i32(1);
        w.i32(1).string("g").i32(1).string("G").i32(0);
        w.i32(1)
            .string("android.content.pm.ParceledListSlice")
            .i32(0);
        w.i32(0).i32(0);
    });
    assert_eq!(status(&reply), 0);
    let reply = ask(&mut owner, NOTIFICATION_NODE, channels::CREATE, &[], |w| {
        w.string(PACKAGE).i32(1).i32(1);
        w.string("android.app.NotificationChannel").i32(1);
        channel(w, "a", "A", 3, Some("g"));
    });
    assert_eq!(status(&reply), 0);
    let groups = |owner: &mut Facades<'_, Recorder>| {
        ask(owner, NOTIFICATION_NODE, channels::LIST_GROUPS, &[], |w| {
            w.string(PACKAGE);
        })
    };
    let reply = groups(&mut owner);
    let mut r = Reader::new(&reply);
    assert_eq!(
        [r.i32().unwrap(), r.i32().unwrap(), r.i32().unwrap()],
        [0, 1, 1]
    );
    assert_eq!(r.string().unwrap(), "android.app.NotificationChannelGroup");
    assert_eq!([r.i32().unwrap(), r.i32().unwrap()], [1, 1]);
    assert_eq!(r.string().unwrap(), "g");
    assert_eq!(r.i32().unwrap(), 1);
    assert_eq!(r.string().unwrap(), "G");
    assert_eq!([r.i32().unwrap(), r.i32().unwrap()], [0, 1]);
    assert_eq!(r.string().unwrap(), "android.content.pm.ParceledListSlice");
    assert_eq!(r.i32().unwrap(), 1);
    // Deleting the group deletes its channels.
    let reply = ask(&mut owner, NOTIFICATION_NODE, 53, &[], |w| {
        w.string(PACKAGE).string("g");
    });
    assert_eq!(status(&reply), 0);
    assert_eq!(groups(&mut owner).len(), 12);
    let reply = ask(&mut owner, NOTIFICATION_NODE, channels::LIST, &[], |w| {
        w.string(PACKAGE).string(PACKAGE).i32(0);
    });
    assert_eq!(reply.len(), 12);
}

#[test]
fn channel_requests_are_bounded_and_stay_in_the_session() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let mut w = Writer::default();
    w.interface(toast::DESCRIPTOR);
    let body = w.bytes.len();
    w.string(PACKAGE).i32(1).i32(1);
    w.string("android.app.NotificationChannel").i32(1);
    channel(&mut w, "a", "A", 3, None);
    for end in (body..w.bytes.len()).step_by(4) {
        let query = call(
            NOTIFICATION_NODE,
            channels::CREATE,
            UID,
            &w.bytes[..end],
            &[],
        );
        assert_ne!(
            status(&owner.answer(PACKAGE, None, &query).bytes),
            0,
            "{end}"
        );
    }
    let query = call(NOTIFICATION_NODE, channels::CREATE, UID, &w.bytes, &[8]);
    assert_ne!(status(&owner.answer(PACKAGE, None, &query).bytes), 0);
    let query = call(NOTIFICATION_NODE, channels::CREATE, UID, &w.bytes, &[]);
    assert_eq!(
        status(&owner.answer("another.app", None, &query).bytes),
        EX_SECURITY
    );
    let reply = ask(&mut owner, NOTIFICATION_NODE, channels::LIST, &[], |w| {
        w.string(PACKAGE).string(PACKAGE).i32(0);
    });
    assert_eq!(reply.len(), 12);
}

#[test]
fn app_ops_answer_the_initial_modes_of_the_caller_only() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let check = |owner: &mut Facades<'_, Recorder>, op, uid: u32, package: &str| {
        ask(owner, APP_OPS_NODE, app_ops::CHECK, &[], |w| {
            w.i32(op).i32(uid as i32).string(package);
        })
    };
    // MANAGE_EXTERNAL_STORAGE is MODE_DEFAULT, CAMERA is not granted.
    for (op, mode) in [(92, 3), (26, 1), (3, 0)] {
        let reply = check(&mut owner, op, UID, PACKAGE);
        assert_eq!((status(&reply), status(&reply[4..])), (0, mode));
    }
    let mut manager = Facades::new(&app, DENSITY_DPI, Profile::default()).with_all_files(true);
    for (op, mode) in [(92, 0), (26, 1)] {
        assert_eq!(status(&check(&mut manager, op, UID, PACKAGE)[4..]), mode);
    }
    for (op, uid, package, expected) in [
        (3, UID + 1, PACKAGE, EX_SECURITY),
        (3, UID, "another.app", EX_SECURITY),
        (149, UID, PACKAGE, EX_ILLEGAL_ARGUMENT),
        (-1, UID, PACKAGE, EX_ILLEGAL_ARGUMENT),
    ] {
        assert_eq!(status(&check(&mut owner, op, uid, package)), expected);
    }
    // SyncNotedAppOp with a package and no attribution tag.
    let reply = ask(&mut owner, APP_OPS_NODE, 2, &[], |w| {
        w.i32(3).i32(UID as i32).string(PACKAGE).i32(-1);
        w.i32(0).i32(-1).i32(0);
    });
    let mut r = Reader::new(&reply);
    let head: Vec<i32> = (0..5).map(|_| r.i32().unwrap()).collect();
    assert_eq!(head, [0, 1, 8, 0, 3]);
    assert_eq!(r.string().unwrap(), PACKAGE);
    assert!(r.is_empty());
    for (package, mode) in [(PACKAGE, 0), ("another.app", 2)] {
        let reply = ask(&mut owner, APP_OPS_NODE, 15, &[], |w| {
            w.i32(UID as i32).string(package);
        });
        assert_eq!(status(&reply[4..]), mode);
    }
    // A watcher is accepted and not kept.
    let mut w = Writer::default();
    let mut offsets = Vec::new();
    w.interface(app_ops::DESCRIPTOR).i32(3).string(PACKAGE);
    w.handle(&mut offsets, FIRST_HANDLE);
    let query = call(APP_OPS_NODE, 5, UID, &w.bytes, &offsets);
    assert_eq!(status(&owner.answer(PACKAGE, None, &query).bytes), 0);
    let query = call(APP_OPS_NODE, 5, UID, &w.bytes, &[]);
    assert_ne!(status(&owner.answer(PACKAGE, None, &query).bytes), 0);
    assert!(app.watched.borrow().is_empty() && app.sent.borrow().is_empty());
    // Changing a mode is not offered.
    assert_eq!(owner.reply_flags(APP_OPS_NODE, 17), STATUS_CODE);
}

#[test]
fn alarms_pass_the_r1_checks() {
    use crate::android::activity::authority::FIRST_SENDER_NODE;
    let app = Recorder::default();
    let restricted = ExactAlarms {
        restricted: true,
        granted: false,
    };
    let owner =
        |exact| Facades::new(&app, DENSITY_DPI, Profile::default()).with_grants(exact, false);
    // type, window, interval, flags, operation, listener
    let set =
        |exact, package: &str, kind, window, interval, flags, node: Option<u64>, tail: i32| {
            let mut w = Writer::default();
            let mut objects = Vec::new();
            w.interface(alarm::DESCRIPTOR);
            w.string(package).i32(kind).i64(1).i64(window).i64(interval);
            w.i32(flags).i32(i32::from(node.is_some()));
            if let Some(node) = node {
                crate::android::binder::host_service::push_binder(&mut w, &mut objects, node);
            } else {
                w.handle(&mut objects, 9);
            }
            if node.is_some() {
                w.null_binder();
            }
            w.i32(-1).i32(tail).i32(0);
            let query = call(ALARM_NODE, alarm::SET, UID, &w.bytes, &objects);
            status(&owner(exact).answer(PACKAGE, None, &query).bytes)
        };
    let own = Some(FIRST_SENDER_NODE);
    let free = ExactAlarms::default();
    let granted = ExactAlarms {
        granted: true,
        ..restricted
    };
    assert_eq!(set(restricted, PACKAGE, 0, -1, 0, 0, own, 0), 0);
    assert_eq!(set(restricted, PACKAGE, 0, 0, 0, 0, own, 0), EX_SECURITY);
    assert_eq!(set(granted, PACKAGE, 0, 0, 0, 0, own, 0), 0);
    assert_eq!(set(free, PACKAGE, 0, 0, 0, 0, own, 0), 0);
    // An exact alarm to a listener needs no permission, but cannot repeat.
    assert_eq!(set(restricted, PACKAGE, 3, 0, 0, 0, None, 0), 0);
    assert_eq!(
        set(free, PACKAGE, 3, 0, 60_000, 0, None, 0),
        EX_ILLEGAL_ARGUMENT
    );
    assert_eq!(set(free, "another.app", 0, -1, 0, 0, own, 0), EX_SECURITY);
    assert_eq!(set(free, PACKAGE, 4, -1, 0, 0, own, 0), EX_ILLEGAL_ARGUMENT);
    assert_eq!(set(free, PACKAGE, 0, -1, 0, 64, own, 0), EX_SECURITY);
    assert_eq!(set(free, PACKAGE, 0, -1, 0, 0, own, 1), EX_SECURITY);
    // Only the session creates the target of a PendingIntent.
    assert_eq!(
        set(free, PACKAGE, 0, -1, 0, 0, Some(ALARM_NODE), 0),
        EX_BAD_PARCELABLE
    );
    for (exact, expected) in [(free, 1), (restricted, 0), (granted, 1)] {
        let reply = ask(
            &mut owner(exact),
            ALARM_NODE,
            alarm::CAN_SCHEDULE_EXACT,
            &[],
            |w| {
                w.string(PACKAGE);
            },
        );
        assert_eq!(reply, [0, 0, 0, 0, expected, 0, 0, 0]);
    }
    let mut owner = owner(free);
    let mut query = |code, value: i32| {
        ask(&mut owner, ALARM_NODE, code, &[], |w| {
            w.i32(value);
        })
    };
    assert_eq!(query(alarm::GET_NEXT_ALARM_CLOCK, 0), [0; 8]);
    assert_eq!(status(&query(alarm::GET_NEXT_ALARM_CLOCK, 10)), EX_SECURITY);
    assert_eq!(status(&query(3, 0)), EX_SECURITY);
    assert_eq!(status(&query(alarm::REMOVE, 0)), EX_BAD_PARCELABLE);
    assert_eq!(owner.reply_flags(ALARM_NODE, 10), STATUS_CODE);
}

#[test]
fn services_of_absent_features_answer_what_r1_gives_without_them() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let node = |name: &str| {
        let mut offers = Profile::default().offers();
        offers.find(|(offered, _)| *offered == name).unwrap().1
    };
    let names: Vec<_> = Profile::default().offers().map(|(name, _)| name).collect();
    let mut unique = names.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), names.len());
    let mut words = |name, code| {
        let reply = ask(&mut owner, node(name), code, &[], |w| {
            w.i32(0);
        });
        let words = reply.chunks_exact(4);
        words
            .map(|word| i32::from_le_bytes(word.try_into().unwrap()))
            .collect::<Vec<_>>()
    };
    // The replies of the reference to the same codes.
    assert_eq!(words("trust", 11), [0, 0]);
    assert_eq!(words("batteryproperties", 1), [0, 0, 1, 100, 0, -1]);
    assert_eq!(words("device_policy", 65), [0, -1]);
    assert_eq!(words("restrictions", 1), [0, 1, 0]);
    assert_eq!(words("usb", 1), [0, 1, 0]);
    assert_eq!(words("search", 1), [0, 0]);
    // Both forms of the list of input methods, without any.
    assert_eq!(words("input_method", 4), [0, 1, -1]);
    assert_eq!(words("input_method", 6), [0, 0]);
    // Its own answer: the reference has a sensor and no enrolled finger.
    assert_eq!(words("auth", 6), [0, 12]);
    // Wi-Fi is off: its state, no scan result and an empty DhcpInfo.
    assert_eq!(words("wifi", 44), [0, 1]);
    assert_eq!(words("wifi", 36), [0, 1, 0]);
    assert_eq!(words("wifi", 58), [0, 1, 0, 0, 0, 0, 0, 0, 0]);
    // A `WifiInfo` without a connection, as `WifiInfo.writeToParcel` orders it.
    let info = words("wifi", 42);
    assert_eq!(info[..12], [0, 1, -1, -127, -1, 0, 0, -1, 0, 0, -1, 17]);
    // The MAC address, seven flags, usable and the counters.
    assert_eq!(info[21..29], [0, 0, 0, 0, 0, 0, 0, 1]);
    assert_eq!(info[29..45], [0; 16]);
    assert_eq!(info[45], 13);
    assert_eq!(
        info[53..],
        [
            0, -1, -1, -1, 0, 0, 0, -1, -1, -1, 0, -1, 0, -1, -1, -1, 0, 0, 0
        ]
    );
    // The locks ask for the permission that the manifest did not declare.
    assert_eq!(words("wifi", 61)[0], EX_SECURITY);
    assert_eq!(words("wifi", 63)[0], EX_SECURITY);
    // What is not in the table stays an unknown transaction.
    assert_eq!(words("usb", 40), [UNKNOWN_TRANSACTION]);
    assert_eq!(words("netstats", 1), [UNKNOWN_TRANSACTION]);
    // Published for every app, and answers none of them.
    for code in 1..=3 {
        assert_eq!(words("rollback", code)[0], EX_SECURITY);
    }
    assert_eq!(words("rollback", 4), [UNKNOWN_TRANSACTION]);
    let mut declared = Facades::new(&app, DENSITY_DPI, Profile::default())
        .with_grants(ExactAlarms::default(), true);
    for code in [61, 63] {
        let reply = ask(&mut declared, node("wifi"), code, &[], |_| {});
        assert_eq!(reply, [0, 0, 0, 0, 1, 0, 0, 0]);
    }
    assert!(absent::descriptor(FIRST_ABSENT_NODE - 1).is_none());
    assert!(absent::descriptor(FIRST_ABSENT_NODE + 18).is_none());
    // Single-profile host: crossprofileapps reports no target profiles and false.
    assert_eq!(words("crossprofileapps", 3), [0, 0]);
    for code in [4, 5, 7, 8] {
        assert_eq!(words("crossprofileapps", code), [0, 0]);
    }
    for mutating in [1, 2, 6, 9, 10] {
        assert_eq!(words("crossprofileapps", mutating), [UNKNOWN_TRANSACTION]);
    }
    // No cellular modem: telephony.registry accepts listener registration as no-op.
    for code in [1, 2, 3, 4] {
        assert_eq!(words("telephony.registry", code), [0]);
    }
    assert_eq!(words("telephony.registry", 10), [UNKNOWN_TRANSACTION]);
    // No sensors: the native reply is the count alone.
    for (code, device) in [(1, false), (4, false), (7, true)] {
        let reply = ask(&mut owner, SENSOR_NODE, code, &[], |w| {
            w.string(PACKAGE);
            if device {
                w.i32(0);
            }
        });
        assert_eq!(reply, [0; 4]);
    }
}

#[test]
fn text_services_have_no_spell_checker() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let mut value = |code, user, locale: bool, flag: bool| {
        let reply = ask(&mut owner, SPELLING_NODE, code, &[], |w| {
            w.i32(user);
            if locale {
                w.i32(-1);
            }
            if flag {
                w.i32(1);
            }
        });
        let mut r = Reader::new(&reply);
        match r.i32().unwrap() {
            0 => Ok(r.i32().unwrap()),
            status => Err(status),
        }
    };
    let current = spelling::GET_CURRENT_SPELL_CHECKER;
    assert_eq!(value(current, 0, true, false), Ok(0));
    let subtype = spelling::GET_CURRENT_SPELL_CHECKER_SUBTYPE;
    assert_eq!(value(subtype, 0, false, true), Ok(0));
    let list = spelling::GET_ENABLED_SPELL_CHECKERS;
    assert_eq!(value(list, 0, false, false), Ok(0));
    let enabled = spelling::IS_SPELL_CHECKER_ENABLED;
    assert_eq!(value(enabled, 0, false, false), Ok(1));
    assert!(value(enabled, 10, false, false).is_err());
    assert!(value(enabled, 0, false, true).is_err());
}

#[test]
fn power_reports_an_interactive_session_and_checks_wake_locks() {
    let app = Recorder::default();
    let ask_with = |wake_lock, node, code, objects: &[u64], bytes: &dyn Fn(&mut Writer)| {
        let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default())
            .with_grants(ExactAlarms::default(), wake_lock);
        ask(&mut owner, node, code, objects, |w| bytes(w))
    };
    let value = |node, code, argument: Option<i32>| {
        let reply = ask_with(false, node, code, &[], &|w| {
            if let Some(argument) = argument {
                w.i32(argument);
            }
        });
        let mut r = Reader::new(&reply);
        assert_eq!(r.i32().unwrap(), 0);
        r.i32().unwrap()
    };
    assert_eq!(value(POWER_NODE, power::IS_INTERACTIVE, None), 1);
    assert_eq!(value(POWER_NODE, power::IS_POWER_SAVE_MODE, None), 0);
    let level = power::IS_WAKE_LOCK_LEVEL_SUPPORTED;
    assert_eq!(value(POWER_NODE, level, Some(1)), 1);
    assert_eq!(value(POWER_NODE, level, Some(32)), 0);
    assert_eq!(value(THERMAL_NODE, power::GET_THERMAL_STATUS, None), 0);
    let exempt = ask_with(false, DEVICE_IDLE_NODE, power::IS_WHITELISTED, &[], &|w| {
        w.string(PACKAGE);
    });
    assert_eq!(exempt, [0; 8]);
    // With explicit battery exemption enabled, only the calling package reads true.
    let mut exempted =
        Facades::new(&app, DENSITY_DPI, Profile::default()).with_battery_optimization(true);
    let own = ask(&mut exempted, DEVICE_IDLE_NODE, power::IS_WHITELISTED, &[], |w| {
        w.string(PACKAGE);
    });
    let mut r = Reader::new(&own);
    assert_eq!(r.i32().unwrap(), 0);
    assert_eq!(r.i32().unwrap(), 1);
    let other = ask(&mut exempted, DEVICE_IDLE_NODE, power::IS_WHITELISTED, &[], |w| {
        w.string("org.example.other");
    });
    assert_eq!(other, [0; 8]);

    let start = {
        let mut w = Writer::default();
        w.interface(power::DESCRIPTOR);
        w.bytes.len() as u64
    };
    let acquire = |allowed, name: &str, source| {
        status(&ask_with(
            allowed,
            POWER_NODE,
            power::ACQUIRE_WAKE_LOCK,
            &[start],
            &|w| {
                w.handle(&mut Vec::new(), 9);
                w.i32(1).string("tag").string(name).i32(source);
                w.i32(-1).i32(-1);
                w.null_binder();
            },
        ))
    };
    assert_eq!(acquire(true, PACKAGE, 0), 0);
    assert_eq!(acquire(false, PACKAGE, 0), EX_SECURITY);
    assert_eq!(acquire(true, "another.app", 0), EX_SECURITY);
    assert_eq!(acquire(true, PACKAGE, 1), EX_SECURITY);
    let owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    // reboot and shutdown are not offered.
    for code in [48, 50] {
        assert_eq!(owner.reply_flags(POWER_NODE, code), STATUS_CODE);
    }
}

#[test]
fn a_copied_clip_can_be_pasted_described_and_cleared() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let caller = |request: &mut Writer, package: &str| {
        request.string(package).i32(-1).i32(0).i32(0);
    };
    let ask = |owner: &mut Facades<'_, Recorder>, code| {
        let mut request = Writer::default();
        request.interface(clipboard::DESCRIPTOR);
        caller(&mut request, PACKAGE);
        let query = call(CLIPBOARD_NODE, code, UID, &request.bytes, &[]);
        owner.answer(PACKAGE, None, &query).bytes.clone()
    };
    // ClipData.newPlainText(null, "um") as writeToParcel leaves it.
    let mut description = Writer::default();
    description.i32(1).string8(None).i32(1).string("text/plain");
    description.i32(-1).i64(0).i32(0).i32(1).i32(0);
    let clip = |items: i32| {
        let mut clip = Writer::default();
        clip.bytes.clone_from(&description.bytes);
        clip.i32(0).i32(items);
        if items > 0 {
            clip.i32(1).string8(Some("um")).string8(None);
            clip.i32(0).i32(0).i32(0).i32(0).i32(0);
        }
        clip.bytes
    };
    let set = |owner: &mut Facades<'_, Recorder>, data: &[u8], package: &str| {
        let mut request = Writer::default();
        request.interface(clipboard::DESCRIPTOR).i32(1);
        request.bytes.extend_from_slice(data);
        caller(&mut request, package);
        let query = call(CLIPBOARD_NODE, 1, UID, &request.bytes, &[]);
        exception(&owner.answer(PACKAGE, None, &query))
    };
    // A listener hears each change once.
    let mut listener = Writer::default();
    listener.interface(clipboard::DESCRIPTOR);
    let mut offsets = Vec::new();
    listener.handle(&mut offsets, 77);
    caller(&mut listener, PACKAGE);
    let add = call(CLIPBOARD_NODE, 7, UID, &listener.bytes, &offsets);
    assert_eq!(exception(&owner.answer(PACKAGE, None, &add)), 0);

    assert_eq!(set(&mut owner, &clip(0), PACKAGE), EX_ILLEGAL_ARGUMENT);
    assert_eq!(set(&mut owner, &clip(1), "org.other.app"), EX_SECURITY);
    assert_eq!(ask(&mut owner, 6), [0; 8]);
    assert!(app.sent.borrow().is_empty());

    assert_eq!(set(&mut owner, &clip(1), PACKAGE), 0);
    assert_eq!(app.sent.borrow().len(), 1);
    assert_eq!(ask(&mut owner, 6), [0, 0, 0, 0, 1, 0, 0, 0]);
    assert_eq!(ask(&mut owner, 9), [0, 0, 0, 0, 1, 0, 0, 0]);
    let mut pasted = ask(&mut owner, clipboard::GET);
    let stamp = 8 + description.bytes.len() - 20;
    assert_ne!(pasted[stamp..stamp + 8], [0; 8]);
    pasted[stamp..stamp + 8].fill(0);
    assert_eq!(pasted[..8], [0, 0, 0, 0, 1, 0, 0, 0]);
    assert_eq!(pasted[8..], clip(1));
    let described = ask(&mut owner, clipboard::DESCRIPTION);
    assert_eq!(described.len(), 8 + description.bytes.len());

    assert_eq!(ask(&mut owner, 3), [0; 4]);
    assert_eq!(ask(&mut owner, 6), [0; 8]);
    assert_eq!(ask(&mut owner, 3), [0; 4]);
    assert_eq!(app.sent.borrow().len(), 2);
    owner.died(77);
    owner.release().unwrap();
}

#[test]
fn an_alarm_is_replaced_removed_and_shown_as_the_next_clock() {
    use crate::android::{
        activity::authority::FIRST_SENDER_NODE, binder::host_service::push_binder,
    };
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let mut send = |code, write: &dyn Fn(&mut Writer, &mut Vec<u64>)| {
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(alarm::DESCRIPTOR);
        write(&mut w, &mut objects);
        let query = call(ALARM_NODE, code, UID, &w.bytes, &objects);
        owner.answer(PACKAGE, None, &query)
    };
    let listen = |w: &mut Writer, objects: &mut Vec<u64>| {
        w.string(PACKAGE).i32(3).i64(1).i64(0).i64(0).i32(0).i32(0);
        w.handle(objects, 9);
        w.i32(-1).i32(0).i32(0);
    };
    for _ in 0..2 {
        assert_eq!(status(&send(alarm::SET, &listen).bytes), 0);
    }
    assert_eq!(*app.watched.borrow(), [9]);
    let wake = |time: i64| {
        move |w: &mut Writer, objects: &mut Vec<u64>| {
            w.string(PACKAGE).i32(0).i64(time).i64(0).i64(0).i32(0);
            w.i32(1);
            push_binder(w, objects, FIRST_SENDER_NODE);
            w.null_binder();
            w.i32(-1).i32(0).i32(1).i64(time);
            w.string("android.app.PendingIntent");
            push_binder(w, objects, FIRST_SENDER_NODE + 1);
        }
    };
    for time in [i64::MAX - 1, i64::MAX] {
        assert_eq!(status(&send(alarm::SET, &wake(time)).bytes), 0);
    }
    let user = |w: &mut Writer, _: &mut Vec<u64>| {
        w.i32(0);
    };
    let next = send(alarm::GET_NEXT_ALARM_CLOCK, &user);
    let mut r = Reader::with_objects(&next.bytes, &next.offsets);
    assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (0, 1));
    assert_eq!(r.i64().unwrap(), i64::MAX);
    assert_eq!(r.string().unwrap(), "android.app.PendingIntent");
    assert_eq!(
        r.nullable_local_binder().unwrap(),
        Some(FIRST_SENDER_NODE + 1)
    );
    let stop = |w: &mut Writer, objects: &mut Vec<u64>| {
        w.i32(1);
        push_binder(w, objects, FIRST_SENDER_NODE);
        w.null_binder();
    };
    assert_eq!(status(&send(alarm::REMOVE, &stop).bytes), 0);
    assert_eq!(send(alarm::GET_NEXT_ALARM_CLOCK, &user).bytes, [0; 8]);
    assert!(app.forgotten.borrow().is_empty());
    owner.release().unwrap();
    assert_eq!(*app.forgotten.borrow(), [(9, false)]);
}

#[test]
fn a_provider_has_no_widget_and_answers_only_for_itself() {
    let app = Recorder::default();
    let mut owner = Facades::new(&app, DENSITY_DPI, Profile::default());
    let mut provider = |code, package: &str| {
        ask(&mut owner, APP_WIDGET_NODE, code, &[], |w| {
            w.i32(1).string(package).string("dev.app.Widget");
        })
    };
    assert_eq!(provider(widgets::GET_IDS, PACKAGE), [0; 8]);
    assert_eq!(
        status(&provider(widgets::GET_IDS, "another.app")),
        EX_SECURITY
    );
    let pin = ask(
        &mut owner,
        APP_WIDGET_NODE,
        widgets::IS_REQUEST_PIN_SUPPORTED,
        &[],
        |_| {},
    );
    assert_eq!(pin, [0; 8]);
    // Hosting one is not offered.
    assert_eq!(owner.reply_flags(APP_WIDGET_NODE, 3), STATUS_CODE);
}
