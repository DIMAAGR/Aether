//! The sessions of an authenticator, in the same app and between two.
use super::*;
use crate::android::{
    activity::authority::accounts::FIRST_ACCOUNT_NODE,
    binder::bundle::{Extra, PrivateExtras},
    package::authenticator::{ACTION, Authenticator},
};

const TYPE: &str = "dev.type";
const RESPONSE: u32 = 70;
const AUTHENTICATOR: u32 = 90;
const HAS_FEATURES: u32 = 7;
const REMOVE_ACCOUNT: u32 = 11;
const GET_AUTH_TOKEN: u32 = 21;
const GET_ACCOUNT_BY_FEATURES: u32 = 8;
const GET_ACCOUNTS_BY_FEATURES: u32 = 9;
const RENAME: u32 = 30;
const ADD_ACCOUNT: u32 = 22;
const CONFIRM: u32 = 26;

struct Scratch(std::path::PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch() -> Scratch {
    let mut id = [0u8; 8];
    crate::platforms::process::entropy(&mut id).unwrap();
    let id = u64::from_le_bytes(id);
    Scratch(std::env::temp_dir().join(format!("aether-account-session-{id:x}")))
}

/// `package` declares the authenticator, and `managed` says that this app has
/// the signature of it.
fn world(package: &str, managed: bool, custom_tokens: bool) -> World {
    World {
        authenticators: vec![Registered {
            authenticator: Authenticator {
                account_type: TYPE.into(),
                package: package.into(),
                class: CLASS.into(),
                custom_tokens,
                ..Default::default()
            },
            managed,
            visible: true,
        }],
        ..Default::default()
    }
}

fn open<'a>(
    recorder: &'a Recorder,
    home: &Scratch,
    world: World,
) -> ActivityAuthority<'a, Recorder> {
    let mut owner = session(recorder, world);
    let packages = owner.start.packages.as_mut().unwrap();
    let manifest = &mut packages.packages[0].manifest;
    crate::android::package::permission_decl::test_service(manifest, CLASS, "tick");
    owner.facades = Some(
        Facades::new(recorder, 420, Default::default()).with_accounts_in(home.0.join("accounts")),
    );
    owner
}

/// The exception of a call that names the account `someone`.
fn call(
    owner: &mut ActivityAuthority<'_, Recorder>,
    code: u32,
    body: impl FnOnce(&mut Writer),
) -> i32 {
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface(facades::accounts::DESCRIPTOR);
    w.handle(&mut objects, RESPONSE);
    if [
        ADD_ACCOUNT,
        GET_ACCOUNT_BY_FEATURES,
        GET_ACCOUNTS_BY_FEATURES,
    ]
    .contains(&code)
    {
        w.string(TYPE);
    } else {
        w.i32(1).string("someone").string(TYPE).i32(-1);
    }
    body(&mut w);
    let reply = owner.answer(&Call {
        node: facades::ACCOUNT_NODE,
        code,
        uid: owner.start.uid,
        pid: owner.start.pid,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &w.bytes,
        objects: &objects,
    });
    Reader::new(&reply.bytes).i32().unwrap()
}

fn options(entries: &[(&str, Extra<'_>)]) -> PrivateExtras {
    PrivateExtras::default().with(&[], entries).unwrap()
}

fn text(value: &str) -> Extra<'static> {
    Extra::Text(value.into())
}

fn get_token(owner: &mut ActivityAuthority<'_, Recorder>, caller: &str) -> i32 {
    call(owner, GET_AUTH_TOKEN, |w| {
        w.string("kind").i32(0).i32(1).i32(1);
        options(&[("androidPackageName", text(caller))]).write(w);
    })
}

fn publish(owner: &mut ActivityAuthority<'_, Recorder>, opened: u64) {
    let mut target = intent(&owner.start.bind.package_name, CLASS);
    target.action = Some(ACTION.into());
    // Each service that opens gets a token of its own.
    let service = services::FIRST_SERVICE_NODE + opened;
    ask(owner, PUBLISH, |w, objects| {
        push_binder(w, objects, service);
        put_intent(w, &target);
        w.handle(objects, AUTHENTICATOR);
    });
    owner.attend_accounts();
}

fn answer(owner: &mut ActivityAuthority<'_, Recorder>, session: u64, result: &PrivateExtras) {
    let mut w = Writer::default();
    w.interface("android.accounts.IAccountAuthenticatorResponse")
        .i32(1);
    result.write(&mut w);
    let uid = owner.start.uid;
    owner.oneway(&Call {
        node: FIRST_ACCOUNT_NODE + session,
        code: 1,
        uid,
        // The driver does not tell the process of a oneway call.
        pid: 0,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &w.bytes,
        objects: &[],
    });
}

type Told = Result<Vec<(String, String)>, i32>;

/// What the response of the app heard since the last time.
fn heard(recorder: &Recorder) -> Vec<Told> {
    let sent = std::mem::take(&mut *recorder.sent.borrow_mut());
    (sent.iter())
        .filter(|(handle, ..)| *handle == RESPONSE)
        .map(|(_, code, parcel)| {
            let mut r = Reader::new(&parcel.bytes);
            r.interface("android.accounts.IAccountManagerResponse")
                .unwrap();
            let word = r.i32().unwrap();
            if *code == 2 {
                return Err(word);
            }
            let result = PrivateExtras::read(&mut r).unwrap().unwrap();
            let entries = result.whole_entries().unwrap().into_iter();
            let mut entries: Vec<_> = entries
                .map(|(key, value)| {
                    let value = match value {
                        Extra::Text(text) => text,
                        other => format!("{other:?}"),
                    };
                    (key, value)
                })
                .collect();
            entries.sort();
            Ok(entries)
        })
        .collect()
}

fn pair(key: &str, value: &str) -> (String, String) {
    (key.into(), value.into())
}

#[test]
fn the_authenticator_of_this_app_answers_and_is_left() {
    let (recorder, home) = (Recorder::default(), scratch());
    let mut owner = open(&recorder, &home, World::default());
    let package = owner.start.bind.package_name.clone();
    owner.start.others = Some(Box::new(world(&package, true, true)));

    let added = call(&mut owner, ADD_ACCOUNT, |w| {
        w.string("kind").i32(-1).i32(1).i32(0);
    });
    assert_eq!(added, 0);
    assert_eq!(recorder.codes(), [(THREAD, 3), (THREAD, 11)]);
    publish(&mut owner, 0);
    {
        let sent = recorder.sent.borrow();
        let [(AUTHENTICATOR, 1, parcel)] = sent.as_slice() else {
            panic!("not one call: {}", sent.len())
        };
        // Who asks is told by the system, whatever the options say.
        let mut r = Reader::with_objects(&parcel.bytes, &parcel.offsets);
        r.interface("android.accounts.IAccountAuthenticator")
            .unwrap();
        assert_eq!(
            r.nullable_local_binder().unwrap(),
            Some(FIRST_ACCOUNT_NODE + 1)
        );
        assert_eq!(r.string().unwrap(), TYPE);
        assert_eq!(r.string().unwrap(), "kind");
        assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (-1, 1));
        let options = PrivateExtras::read(&mut r).unwrap().unwrap();
        let uid = (
            "callerUid".to_owned(),
            Extra::Integer(owner.start.uid as i32),
        );
        assert!(options.whole_entries().unwrap().contains(&uid));
    }
    let result = [
        ("authAccount", text("someone")),
        ("accountType", text(TYPE)),
        ("authtoken", text("not for this")),
    ];
    answer(&mut owner, 1, &options(&result));
    let given = vec![pair("accountType", TYPE), pair("authAccount", "someone")];
    assert_eq!(heard(&recorder), [Ok(given)]);
    assert!(
        recorder.watched.borrow().is_empty(),
        "nothing is held after it"
    );
    // The session is over, and nobody hears of a second answer.
    answer(&mut owner, 1, &options(&result));
    assert!(heard(&recorder).is_empty());
}

#[test]
fn a_call_that_android_refuses_never_reaches_the_authenticator() {
    let (recorder, home) = (Recorder::default(), scratch());
    let mut owner = open(&recorder, &home, world("dev.other", false, true));
    // Another app would get the token in the name of this one.
    assert_eq!(get_token(&mut owner, "dev.other"), EX_SECURITY);
    let removed = call(&mut owner, REMOVE_ACCOUNT, |w| {
        w.i32(1).i32(0);
    });
    assert_eq!(removed, EX_SECURITY);
    assert!(recorder.codes().is_empty() && recorder.watched.borrow().is_empty());

    // A type that nobody declares is an answer, not an exception.
    owner.start.others = Some(Box::new(World::default()));
    let features = call(&mut owner, HAS_FEATURES, |w| {
        w.i32(1).string("one").i32(0).string("dev.app");
    });
    assert_eq!(features, EX_SECURITY);
    let added = call(&mut owner, ADD_ACCOUNT, |w| {
        w.i32(-1).i32(-1).i32(1).i32(0);
    });
    assert_eq!((added, heard(&recorder)), (0, vec![Err(1)]));
    assert!(recorder.watched.borrow().is_empty());
}

#[test]
fn a_screen_must_belong_to_the_authenticator_and_the_session_ends_with_it() {
    let (recorder, home) = (Recorder::default(), scratch());
    let mut owner = open(&recorder, &home, World::default());
    let package = owner.start.bind.package_name.clone();
    owner.start.others = Some(Box::new(world(&package, true, true)));
    // Another package, a lent URI and no component at all.
    let mut lends = intent(&package, "dev.app.Login");
    lends.flags = 1;
    let nowhere = Intent {
        action: Some("dev.app.LOGIN".into()),
        content_user_hint: -2,
        ..Default::default()
    };
    let screens = [intent("dev.other", "dev.app.Login"), lends, nowhere];
    for (at, screen) in screens.iter().enumerate() {
        call(&mut owner, CONFIRM, |w| {
            w.i32(0).i32(1).i32(0);
        });
        publish(&mut owner, at as u64);
        recorder.codes();
        let mut object = Writer::default();
        object.string("android.content.Intent");
        let mut whole = Writer::default();
        put_intent(&mut whole, screen);
        // `put_intent` writes a typed object, and a Bundle has the class.
        object.bytes.extend_from_slice(&whole.bytes[4..]);
        let mut w = Writer::default();
        w.i32(1)
            .string("intent")
            .i32(4)
            .i32(object.bytes.len() as i32);
        w.bytes.extend(object.bytes);
        answer(&mut owner, at as u64 + 1, &PrivateExtras::of(w.bytes));
        assert_eq!(heard(&recorder), [Err(5)], "{at}");
        assert!(recorder.watched.borrow().is_empty());
    }
    // An app that dies leaves no session behind.
    call(&mut owner, CONFIRM, |w| {
        w.i32(0).i32(1).i32(0);
    });
    assert!(!recorder.watched.borrow().is_empty());
    owner.died(RESPONSE.into());
    recorder.codes();
    answer(
        &mut owner,
        4,
        &options(&[("booleanResult", Extra::Boolean(true))]),
    );
    assert!(heard(&recorder).is_empty());
}

#[test]
fn a_token_that_android_would_ask_the_user_for_is_refused_without_him() {
    let (recorder, home) = (Recorder::default(), scratch());
    let mut owner = open(&recorder, &home, World::default());
    let package = owner.start.bind.package_name.clone();
    owner.start.others = Some(Box::new(world(&package, false, false)));
    assert_eq!(get_token(&mut owner, &package), 0);
    assert_eq!(heard(&recorder), [Err(6)]);
}

/// The parcel that one session sent to the root of the other.
fn carried(recorder: &Recorder, code: u32) -> Parcel {
    let sent = std::mem::take(&mut *recorder.sent.borrow_mut());
    let mut found = sent.into_iter().filter(|(_, sent, _)| *sent == code);
    let (.., parcel) = found.next().expect("nothing was sent");
    assert!(found.next().is_none());
    parcel
}

/// The broker gives each object a handle of the one who receives it.
fn received(parcel: &Parcel, handle: u32) -> Parcel {
    let mut moved = Parcel::new(parcel.bytes.clone(), parcel.offsets.clone());
    for &at in &parcel.offsets {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.handle(&mut objects, handle);
        moved.bytes[at as usize..][..w.bytes.len()].copy_from_slice(&w.bytes);
    }
    moved
}

#[test]
fn the_authenticator_of_another_app_is_asked_in_the_session_of_that_app() {
    let (here, there, home) = (Recorder::default(), Recorder::default(), scratch());
    let mut asker = open(&here, &home, world("dev.other", false, true));
    let package = asker.start.bind.package_name.clone();
    assert_eq!(get_token(&mut asker, &package), 0);
    // It waits for the other session.
    assert!(here.codes().is_empty());
    arrive(&mut asker, OTHER_UID, ROOT);
    let request = received(&carried(&here, ACCOUNT), 71);

    // On the other side the asker is `dev.other`, by the UID it has there.
    let mut owner = open(&there, &home, World::default());
    let own = owner.start.bind.package_name.clone();
    owner.start.others = Some(Box::new(world(&own, true, true)));
    link(&mut owner, OTHER_UID, ACCOUNT, &request);
    // The name in the options is not the one of the app with this UID.
    let refused = carried(&there, ACCOUNT_DONE);
    assert!(there.watched.borrow().is_empty());
    link(&mut asker, OTHER_UID + 1, ACCOUNT_DONE, &refused);
    assert!(heard(&here).is_empty(), "a stranger answered");
    link(&mut asker, OTHER_UID, ACCOUNT_DONE, &refused);
    assert_eq!(heard(&here), [Err(1)]);
    assert!(here.watched.borrow().is_empty() && asker.neighbors.known.is_empty());
}

#[test]
fn a_session_that_opens_keeps_the_request_and_its_end_is_told() {
    let (here, there, home) = (Recorder::default(), Recorder::default(), scratch());
    let mut asker = open(&here, &home, world("dev.other", false, true));
    let add = |owner: &mut _| {
        call(owner, ADD_ACCOUNT, |w| {
            w.i32(-1).i32(-1).i32(1).i32(0);
        })
    };
    assert_eq!(add(&mut asker), 0);
    arrive(&mut asker, OTHER_UID, ROOT);
    let request = received(&carried(&here, ACCOUNT), 71);

    let mut owner = open(&there, &home, World::default());
    let own = owner.start.bind.package_name.clone();
    owner.start.others = Some(Box::new(world(&own, true, true)));
    owner.neighbors.ready = false;
    link(&mut owner, OTHER_UID, ACCOUNT, &request);
    assert!(there.codes().is_empty());
    owner.admit_neighbors();
    assert_eq!(there.codes(), [(THREAD, 3), (THREAD, 11)]);
    publish(&mut owner, 0);
    there.codes();
    let result = [("authAccount", text("new")), ("accountType", text(TYPE))];
    answer(&mut owner, 1, &options(&result));
    let done = carried(&there, ACCOUNT_DONE);
    link(&mut asker, OTHER_UID, ACCOUNT_DONE, &done);
    let given = vec![pair("accountType", TYPE), pair("authAccount", "new")];
    assert_eq!(heard(&here), [Ok(given)]);

    // The other session ends before it answers.
    assert_eq!(add(&mut asker), 0);
    arrive(&mut asker, OTHER_UID, ROOT);
    here.codes();
    asker.died(ROOT.into());
    assert_eq!(heard(&here), [Err(1)]);
    assert!(here.watched.borrow().is_empty());
}

/// What an authenticator answers when it needs a screen. The screen gets the
/// response that it will use, as `KEY_ACCOUNT_AUTHENTICATOR_RESPONSE`.
fn needs_screen(package: &str, response: u64) -> Parcel {
    let (mut inside, mut binders) = (Writer::default(), Vec::new());
    inside.i32(1).string("response").i32(4);
    let length = inside.bytes.len();
    inside.i32(0);
    inside.string("android.accounts.AccountAuthenticatorResponse");
    push_binder(&mut inside, &mut binders, response);
    let size = (inside.bytes.len() - length - 4) as i32;
    inside.bytes[length..][..4].copy_from_slice(&size.to_le_bytes());

    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface("android.accounts.IAccountAuthenticatorResponse")
        .i32(1);
    let mut screen = Writer::default();
    screen.string("android.content.Intent");
    let mut target = intent(package, "dev.app.Login");
    target.extras = Some(PrivateExtras::of(inside.bytes.clone()));
    let mut whole = Writer::default();
    put_intent(&mut whole, &target);
    screen.bytes.extend_from_slice(&whole.bytes[4..]);
    let body_at = screen
        .bytes
        .windows(inside.bytes.len())
        .position(|part| part == inside.bytes)
        .expect("the extras are in the Intent");
    let mut body = Writer::default();
    body.i32(1).string("intent").i32(4);
    body.i32(screen.bytes.len() as i32);
    let screen_at = body.bytes.len();
    body.bytes.extend(screen.bytes);
    w.i32(body.bytes.len() as i32)
        .i32(i32::from_le_bytes(*b"BNDL"));
    let start = w.bytes.len();
    w.bytes.extend(body.bytes);
    objects.extend(
        (binders.iter()).map(|at| start as u64 + screen_at as u64 + body_at as u64 + at),
    );
    Parcel::new(w.bytes, objects)
}

#[test]
fn a_screen_reaches_another_app_with_its_response_and_the_result_follows() {
    let (here, there, home) = (Recorder::default(), Recorder::default(), scratch());
    let mut asker = open(&here, &home, world("dev.other", false, true));
    let added = call(&mut asker, ADD_ACCOUNT, |w| {
        w.i32(-1).i32(-1).i32(1).i32(0);
    });
    assert_eq!(added, 0);
    arrive(&mut asker, OTHER_UID, ROOT);
    let request = received(&carried(&here, ACCOUNT), 71);

    let mut owner = open(&there, &home, World::default());
    let own = owner.start.bind.package_name.clone();
    owner.start.others = Some(Box::new(world(&own, true, true)));
    link(&mut owner, OTHER_UID, ACCOUNT, &request);
    publish(&mut owner, 0);
    there.codes();
    let node = FIRST_ACCOUNT_NODE + 1;
    let needs = needs_screen(&own, node);
    owner.oneway(&Call {
        node,
        code: 1,
        uid: owner.start.uid,
        pid: 0,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &needs.bytes,
        objects: &needs.offsets,
    });
    let shown = carried(&there, ACCOUNT_DONE);
    assert_eq!(shown.offsets.len(), 1, "the response goes along");
    assert!(owner.accounts.waits(node), "the session waits for the screen");

    // The object may come back in the request for the screen, while the
    // session waits.
    let mut back = intent(&own, "dev.app.Login");
    back.extras = Some({
        let mut r = Reader::with_objects(&needs.bytes, &needs.offsets);
        r.interface("android.accounts.IAccountAuthenticatorResponse")
            .unwrap();
        r.i32().unwrap();
        PrivateExtras::read(&mut r).unwrap().unwrap()
    });
    assert!(!owner.strange_extras(&back, 1));

    // The other app gets it as a reference, and keeps its request open.
    link(&mut asker, OTHER_UID, ACCOUNT_DONE, &received(&shown, 72));
    let sent = std::mem::take(&mut *here.sent.borrow_mut());
    let [(RESPONSE, 1, parcel)] = sent.as_slice() else {
        panic!("not one answer: {}", sent.len())
    };
    assert_eq!(parcel.offsets.len(), 1);
    let mut r = Reader::new(&parcel.bytes[parcel.offsets[0] as usize..]);
    let (kind, _flags) = (r.i32().unwrap(), r.i32().unwrap());
    assert_eq!((kind, r.i32().unwrap()), (0x7368_2a85, 72));
    assert_eq!(asker.neighbors.known[0].accounts.len(), 1);

    // The screen answers through that object, and only then it is over.
    let result = [("authAccount", text("new")), ("accountType", text(TYPE))];
    answer(&mut owner, 1, &options(&result));
    assert!(!owner.accounts.waits(node) && owner.strange_extras(&back, 1));
    let done = carried(&there, ACCOUNT_DONE);
    link(&mut asker, OTHER_UID, ACCOUNT_DONE, &done);
    let given = vec![pair("accountType", TYPE), pair("authAccount", "new")];
    assert_eq!(heard(&here), [Ok(given)]);
    assert!(asker.neighbors.known.is_empty());
}

/// Without a key store there is no account to look through.
#[cfg(feature = "keystore")]
#[test]
fn a_search_asks_about_one_account_after_the_other_and_a_change_is_told() {
    let (recorder, home) = (Recorder::default(), scratch());
    let mut owner = open(&recorder, &home, World::default());
    let package = owner.start.bind.package_name.clone();
    owner.start.others = Some(Box::new(world(&package, true, true)));
    let add = |owner: &mut ActivityAuthority<'_, Recorder>, name: &str| {
        let mut w = Writer::default();
        w.interface(facades::accounts::DESCRIPTOR);
        w.i32(1).string(name).string(TYPE).i32(-1);
        w.i32(-1).i32(0).string(&package);
        let reply = owner.answer(&Call {
            node: facades::ACCOUNT_NODE,
            code: 10,
            uid: owner.start.uid,
            pid: owner.start.pid,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &w.bytes,
            objects: &[],
        });
        assert_eq!(&reply.bytes[..8], [0, 0, 0, 0, 1, 0, 0, 0]);
    };
    let search = |owner: &mut _, code, features: &[&str]| {
        call(owner, code, |w| {
            w.i32(features.len() as i32);
            for feature in features {
                w.string(feature);
            }
            w.string("dev.app");
        })
    };
    for name in ["first", "second"] {
        add(&mut owner, name);
    }
    assert_eq!(search(&mut owner, GET_ACCOUNTS_BY_FEATURES, &["one"]), 0);
    publish(&mut owner, 0);
    for has in [false, true] {
        assert!(heard(&recorder).is_empty(), "it is not over");
        answer(
            &mut owner,
            1,
            &options(&[("booleanResult", Extra::Boolean(has))]),
        );
    }
    let sent = std::mem::take(&mut *recorder.sent.borrow_mut());
    let (.., parcel) = (sent.iter())
        .find(|(handle, ..)| *handle == RESPONSE)
        .unwrap();
    let wide = |text: &str| {
        text.encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>()
    };
    let holds = |name| (parcel.bytes.windows(wide(name).len())).any(|part| part == wide(name));
    assert!(holds("second") && !holds("first"));

    // One of two: the user would choose, in a screen that is not there.
    assert_eq!(search(&mut owner, GET_ACCOUNT_BY_FEATURES, &[]), 0);
    assert_eq!(heard(&recorder), [Err(6)]);

    // A name that is taken and an account that is not there.
    let rename = |owner: &mut _, name: &str| {
        call(owner, RENAME, |w| {
            w.string(name);
        })
    };
    assert_eq!(rename(&mut owner, "other"), -4);
    add(&mut owner, "someone");
    assert_eq!(rename(&mut owner, "first"), -4);
    assert!(heard(&recorder).is_empty());
    assert_eq!(rename(&mut owner, "third"), 0);
    let given = vec![pair("accountType", TYPE), pair("authAccount", "third")];
    assert_eq!(heard(&recorder), [Ok(given)]);
    let facades = owner.facades.as_mut().unwrap();
    assert_eq!(
        facades.account_news(&package),
        Some(false),
        "nobody listens"
    );
    assert_eq!(facades.account_news(&package), None);
}
