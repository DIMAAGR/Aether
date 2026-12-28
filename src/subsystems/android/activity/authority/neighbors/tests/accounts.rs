//! The sessions of an authenticator, in the same app and between two.
use super::*;
use crate::android::{
    activity::{
        authority::{
            accounts::{self, FIRST_ACCOUNT_NODE},
            handoff::NEW_TASK,
            tests::calculator_plan,
        },
        transaction,
    },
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

/// An account of `dev.other`, in the files that every session reads.
fn put_account(home: &Scratch) {
    use std::io::Write;
    std::fs::create_dir_all(home.0.join("accounts")).unwrap();
    let mut index = std::fs::File::create(home.0.join("accounts/index.tsv")).unwrap();
    writeln!(index, "{TYPE}\tsomeone\tdev.other\t\t0\t").unwrap();
}

/// The Intent of the screen that the app got.
fn screen_of(recorder: &Recorder) -> Intent {
    let sent = std::mem::take(&mut *recorder.sent.borrow_mut());
    let [(RESPONSE, 1, parcel)] = sent.as_slice() else {
        panic!("not one answer: {}", sent.len())
    };
    assert_eq!(parcel.offsets.len(), 1);
    let mut r = Reader::with_objects(&parcel.bytes, &parcel.offsets);
    r.interface("android.accounts.IAccountManagerResponse")
        .unwrap();
    r.i32().unwrap();
    let result = PrivateExtras::read(&mut r).unwrap().unwrap();
    let node = result.nodes()[0];
    let entries = result.whole_entries().unwrap();
    let [(key, Extra::Parcelable(value))] = entries.as_slice() else {
        panic!("not only a screen")
    };
    assert_eq!(key, "intent");
    let mut value = Reader::new(value);
    assert_eq!(value.string().unwrap(), "android.content.Intent");
    let intent = Intent::read_activity(&mut value).unwrap();
    // As the app writes it again, with the object in its place.
    let mut w = Writer::default();
    intent.write(&mut w);
    let object = [
        &0x7362_2a85_u32.to_le_bytes()[..],
        &0x1000_u32.to_le_bytes(),
    ]
    .concat();
    let at = (w.bytes.windows(8))
        .position(|part| part == object)
        .unwrap() as u64;
    let intent = Intent::read_activity(&mut Reader::with_objects(&w.bytes, &[at])).unwrap();
    assert_eq!(intent.extras.as_ref().unwrap().nodes(), [node]);
    intent
}

/// `startActivity` of the Activity on top, with its request code.
fn start(owner: &mut ActivityAuthority<'_, Recorder>, target: &Intent, wanted: i32) -> i32 {
    let (package, top) = (owner.start.bind.package_name.clone(), owner.handoff.node());
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface(ACTIVITY_TASK_MANAGER);
    w.handle(&mut objects, THREAD);
    w.string(&package).i32(-1).i32(1);
    target.write_with_objects(&mut w, &mut objects, |_| true);
    w.i32(-1);
    push_binder(&mut w, &mut objects, top);
    w.i32(-1).i32(wanted).i32(0).i32(0).i32(0);
    let reply = owner.answer(&Call {
        node: ACTIVITY_TASK_MANAGER_NODE,
        code: START_ACTIVITY,
        uid: owner.start.uid,
        pid: owner.start.pid,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &w.bytes,
        objects: &objects,
    });
    let mut reply = Reader::new(&reply.bytes);
    assert_eq!(reply.i32().unwrap(), 0);
    reply.i32().unwrap()
}

#[test]
fn the_user_allows_one_token_of_one_account_to_one_app() {
    use crate::platforms::window_actions::WindowActions;
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Case {
        Answer(u8),
        /// The window cannot ask.
        Refused,
        /// The account went away while the user thought.
        Removed,
    }
    use Case::*;
    let key = (TYPE.to_owned(), "someone".to_owned());
    for (case, allowed) in [
        (Answer(1), true),
        (Answer(2), false),
        (Answer(0), false),
        (Refused, false),
        (Removed, false),
    ] {
        let (recorder, home) = (Recorder::default(), scratch());
        put_account(&home);
        let mut owner = open(&recorder, &home, world("dev.other", false, false));
        owner.state = State::Starting;
        let _drain = owner.arm_finish(Duration::from_secs(9)).unwrap();
        owner.state = State::Resumed;
        (owner.window_drawn, owner.window_presented) = (true, true);
        owner.start.user_choices.name = "Mail".into();
        let (actions, window) = WindowActions::pair().unwrap();
        owner.start.actions = Some(actions);
        let package = owner.start.bind.package_name.clone();

        assert_eq!(get_token(&mut owner, &package), 0);
        let screen = screen_of(&recorder);
        // What the app says to the object of the screen is not the user.
        answer(&mut owner, 1, &options(&[("retry", Extra::Boolean(true))]));
        assert!(heard(&recorder).is_empty());
        // Nor is the Intent what the user reads.
        let mut changed = screen.clone();
        changed.extras = Some(
            (screen.extras.as_ref().unwrap())
                .with(&[], &[("authTokenType", text("harmless"))])
                .unwrap(),
        );
        window.send(&[u8::from(case != Refused)]).unwrap();
        assert_eq!(start(&mut owner, &changed, -1), 0);
        owner.event_source().unwrap();
        let mut shown = [0; 128];
        let size = window.recv(&mut shown).unwrap();
        assert_eq!(
            std::str::from_utf8(&shown[..size]).unwrap(),
            "\x0b2\nMail\nuse a conta “someone” (dev.type) para “kind”\n1"
        );
        if case == Removed {
            let mut other = Facades::new(&recorder, 420, Default::default())
                .with_accounts_in(home.0.join("accounts"));
            assert!(other.remove_account(&key).unwrap());
        }
        if case != Refused {
            assert!(heard(&recorder).is_empty(), "nobody answered yet");
            let answer = if let Answer(answer) = case { answer } else { 1 };
            window.send(&[answer]).unwrap();
            owner.event_source().unwrap();
        }
        let expected = match allowed {
            true => Ok(vec![pair("retry", "Boolean(true)")]),
            false => Err(4),
        };
        assert_eq!(heard(&recorder), [expected], "{case:?}");
        assert!(recorder.watched.borrow().is_empty(), "{case:?}");

        // The screen is over, and its Intent opens nothing.
        assert!(owner.accounts.consent_of(&screen).is_none());
        assert!(owner.strange_extras(&screen, 1));
        // Every session reads the same, and nothing more is allowed.
        let mut other = Facades::new(&recorder, 420, Default::default())
            .with_accounts_in(home.0.join("accounts"));
        assert_eq!(other.account_token_allowed(&key, &package, "kind"), allowed);
        assert!(!other.account_token_allowed(&key, &package, "harmless"));
        assert!(!other.account_token_allowed(&key, "dev.third", "kind"));
        let another = (TYPE.to_owned(), "another".to_owned());
        assert!(!other.account_token_allowed(&another, &package, "kind"));

        // `AccountManager` asks again, and now it goes to the authenticator.
        get_token(&mut owner, &package);
        assert_eq!(heard(&recorder).is_empty(), allowed, "{case:?}");
    }
}

#[test]
fn a_consent_belongs_to_the_request_that_waits() {
    let (recorder, home) = (Recorder::default(), scratch());
    put_account(&home);
    let mut owner = open(&recorder, &home, world("dev.other", false, false));
    owner.window_drawn = true;
    let package = owner.start.bind.package_name.clone();
    // The app did not say that it opens the screen, so nobody waits for it.
    let only_shown = call(&mut owner, GET_AUTH_TOKEN, |w| {
        w.string("kind").i32(0).i32(0).i32(1);
        options(&[("androidPackageName", text(&package))]).write(w);
    });
    assert_eq!(only_shown, 0);
    let screen = screen_of(&recorder);
    assert!(recorder.watched.borrow().is_empty());
    assert_eq!(owner.accounts.consent_of(&screen), Some(1));
    // Another component with the same object is not the screen.
    let mut other = screen.clone();
    other.component = Some(("android".into(), "dev.Other".into()));
    assert_eq!(owner.accounts.consent_of(&other), None);
    // Each screen is of its own request.
    assert_eq!(get_token(&mut owner, &package), 0);
    let second = screen_of(&recorder);
    assert_eq!(owner.accounts.consent_of(&second), Some(2));
    assert_eq!(owner.accounts.consent_of(&screen), Some(1));
    owner.account_asker_died(RESPONSE);
    // Without a window nobody can ask, and an Activity hears that.
    let mut waits = screen.clone();
    waits.flags = 0;
    assert_eq!(start(&mut owner, &waits, 5), 0);
    let sent = std::mem::take(&mut *recorder.sent.borrow_mut());
    assert_eq!(sent.len(), 1);
    assert_eq!(owner.accounts.consent_of(&screen), None);

    // An app that dies leaves no request, and there is a limit of them.
    assert_eq!(get_token(&mut owner, &package), 0);
    assert_eq!(recorder.watched.borrow().len(), 1);
    owner.account_asker_died(RESPONSE);
    assert!(recorder.watched.borrow().is_empty());
    recorder.codes();
    for _ in 0..70 {
        assert_eq!(get_token(&mut owner, &package), 0);
    }
    let told = heard(&recorder);
    assert_eq!(told.iter().filter(|told| **told == Err(4)).count(), 6);
}

/// The owner reads what the user chose, whatever the other session says.
#[test]
fn the_session_of_the_authenticator_does_not_trust_the_one_that_asks() {
    let home = scratch();
    put_account(&home);
    let key = (TYPE.to_owned(), "someone".to_owned());
    for allowed in [false, true] {
        let there = Recorder::default();
        let mut owner = open(&there, &home, World::default());
        let own = owner.start.bind.package_name.clone();
        owner.start.others = Some(Box::new(world(&own, false, false)));
        if allowed {
            let facades = owner.facades.as_mut().unwrap();
            assert!(
                facades
                    .allow_account_token(&key, "dev.other", "kind")
                    .unwrap()
            );
        }
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(LINK).i32(1);
        w.handle(&mut objects, 71);
        w.i32(GET_AUTH_TOKEN as i32).string(TYPE);
        w.string("someone").string("kind").i32(-1);
        w.i32(1).i32(0).i32(1);
        options(&[("androidPackageName", text("dev.other"))]).write(&mut w);
        link(
            &mut owner,
            OTHER_UID,
            ACCOUNT,
            &Parcel::new(w.bytes, objects),
        );
        let codes = there.codes();
        match allowed {
            true => assert_eq!(codes, [(THREAD, 3), (THREAD, 11)]),
            false => assert_eq!(codes, [(71, ACCOUNT_DONE)]),
        }
    }
}

/// Three accounts of `dev.other`: one that `package` sees, one that the user
/// may still show to it, and one that the owner keeps to itself.
fn put_three(home: &Scratch, package: &str) {
    std::fs::create_dir_all(home.0.join("accounts")).unwrap();
    let lines: String = [("hidden", 3), ("maybe", 4), ("open", 1)]
        .map(|(name, seen)| format!("{TYPE}\t{name}\tdev.other\t{package}={seen}\t0\t\n"))
        .concat();
    std::fs::write(home.0.join("accounts/index.tsv"), lines).unwrap();
}

/// A session with a window that is on screen, and the other end of it.
fn windowed<'a>(
    recorder: &'a Recorder,
    home: &Scratch,
) -> (
    ActivityAuthority<'a, Recorder>,
    FinishRequest,
    std::os::unix::net::UnixDatagram,
) {
    let mut owner = open(recorder, home, world("dev.other", false, true));
    owner.state = State::Starting;
    let drain = owner.arm_finish(Duration::from_secs(9)).unwrap();
    owner.state = State::Resumed;
    (owner.window_drawn, owner.window_presented) = (true, true);
    owner.start.user_choices.name = "Mail".into();
    let (actions, window) = crate::platforms::window_actions::WindowActions::pair().unwrap();
    owner.start.actions = Some(actions);
    (owner, drain, window)
}

fn shown(window: &std::os::unix::net::UnixDatagram) -> String {
    let mut shown = [0; 256];
    let patience = Some(Duration::from_secs(5));
    window.set_read_timeout(patience).unwrap();
    let size = window.recv(&mut shown).unwrap();
    String::from_utf8(shown[..size].to_vec()).unwrap()
}

/// The code of the only result that the Activity got, and the account in it.
fn chosen(recorder: &Recorder) -> (i32, i32, Option<String>) {
    let sent = std::mem::take(&mut *recorder.sent.borrow_mut());
    let mut results = (sent.into_iter())
        .filter(|(_, code, _)| *code == transaction::SCHEDULE_TRANSACTION)
        .flat_map(|(.., parcel)| transaction::read_schedule(&parcel.bytes).unwrap())
        .filter_map(|item| match item {
            Item::Result { result, .. } => Some(result),
            _ => None,
        });
    let result = results.next().expect("no result");
    assert!(results.next().is_none());
    let name = result.data.map(|data| {
        let extras = data.extras.unwrap();
        let entries = extras.whole_entries().unwrap();
        if let [(key, Extra::Text(message))] = &entries[..] {
            assert_eq!(key, "errorMessage");
            return message.clone();
        }
        assert!(entries.contains(&("accountType".to_owned(), text(TYPE))));
        let name = entries.into_iter().find(|(key, _)| key == "authAccount");
        let Some((_, Extra::Text(name))) = name else {
            panic!("no name")
        };
        name
    });
    (result.request, result.code, name)
}

fn chooser(filters: Option<PrivateExtras>) -> Intent {
    let mut target = intent("android", "android.accounts.ChooseTypeAndAccountActivity");
    target.extras = filters;
    target
}

#[test]
fn the_user_chooses_an_account_that_the_app_may_get() {
    let package = captured_start().bind.package_name;
    let key = |name: &str| (TYPE.to_owned(), name.to_owned());
    // What the window answers, what the Activity hears, and whether the app
    // sees `maybe` after it.
    for (answer, removed, expected, sees) in [
        (0, false, (5, -1, Some("maybe".to_owned())), true),
        (1, false, (5, -1, Some("open".to_owned())), false),
        (3, false, (5, 0, None), false),
        (u16::MAX, false, (5, 0, None), false),
        (0, true, (5, 0, None), false),
    ] {
        let (recorder, home) = (Recorder::default(), scratch());
        put_three(&home, &package);
        let (mut owner, _drain, window) = windowed(&recorder, &home);
        window.send(&[1]).unwrap();
        assert_eq!(start(&mut owner, &chooser(None), 5), 0);
        owner.event_source().unwrap();
        assert_eq!(
            shown(&window),
            "\x11Mail\nmaybe (dev.type)\nopen (dev.type)\nAdicionar conta (dev.type)",
            "the owner hides one"
        );
        let facades = owner.facades.as_mut().unwrap();
        if removed {
            assert!(facades.remove_account(&key("maybe")).unwrap());
        }
        window.send(&u16::to_be_bytes(answer)).unwrap();
        owner.event_source().unwrap();
        assert_eq!(chosen(&recorder), expected);
        let facades = owner.facades.as_mut().unwrap();
        let mut seen = facades
            .accounts_shown(TYPE, &package, false, false)
            .unwrap();
        seen.retain(|(name, _)| name == "maybe");
        assert_eq!(!seen.is_empty(), sees);
        // Another app still does not see it.
        let other = facades
            .accounts_shown(TYPE, "dev.third", false, false)
            .unwrap();
        assert!(other.is_empty());
    }
}

#[test]
fn an_app_only_narrows_the_list_of_accounts() {
    let (recorder, home) = (Recorder::default(), scratch());
    put_three(&home, &captured_start().bind.package_name);
    let mut owner = open(&recorder, &home, world("dev.other", false, true));
    let mut choices = |filters: Option<PrivateExtras>| {
        let choices = owner.account_choices(&chooser(filters)).ok()?;
        Some(
            choices
                .into_iter()
                .filter_map(|offer| match offer {
                    accounts::choice::Offer::Account((_, name)) => Some(name),
                    accounts::choice::Offer::Add(_) => None,
                })
                .collect::<Vec<_>>(),
        )
    };
    let account = |w: &mut Writer, name: &str| {
        let mut value = Writer::default();
        value.string("android.accounts.Account");
        value.string(name).string(TYPE).i32(-1);
        w.i32(4).i32(value.bytes.len() as i32);
        w.bytes.extend(value.bytes);
    };
    let accounts = |names: &[&str]| {
        let mut list = Writer::default();
        list.i32(names.len() as i32);
        for name in names {
            account(&mut list, name);
        }
        let mut w = Writer::default();
        w.i32(1).string("allowableAccounts").i32(11);
        w.i32(list.bytes.len() as i32).bytes.extend(list.bytes);
        Some(PrivateExtras::of(w.bytes))
    };
    let types = |types: &[&str]| {
        let mut w = Writer::default();
        w.i32(1).string("allowableAccountTypes").i32(14);
        w.i32(types.len() as i32);
        for name in types {
            w.string(name);
        }
        Some(PrivateExtras::of(w.bytes))
    };
    let all = Some(vec!["maybe".to_owned(), "open".to_owned()]);
    assert_eq!(choices(None), all);
    assert_eq!(choices(types(&[TYPE, "dev.nobody"])), all);
    assert_eq!(choices(types(&["dev.nobody"])), Some(vec![]));
    let one = Some(vec!["open".to_owned()]);
    assert_eq!(choices(accounts(&["open", "hidden", "absent"])), one);
    // The one that is already selected comes first.
    let mut selected = Writer::default();
    selected.i32(1).string("selectedAccount");
    account(&mut selected, "open");
    let first = Some(vec!["open".to_owned(), "maybe".to_owned()]);
    assert_eq!(choices(Some(PrivateExtras::of(selected.bytes))), first);
    // A filter that is not understood does not show everything.
    let strange = options(&[("allowableAccountTypes", text(TYPE))]);
    assert_eq!(choices(Some(strange)), None);
    // Nothing that the owner hides opens, whoever asks for it.
    let facades = owner.facades.as_mut().unwrap();
    let package = owner.start.bind.package_name.clone();
    for (name, may) in [("hidden", false), ("absent", false), ("open", true)] {
        let key = (TYPE.to_owned(), name.to_owned());
        assert_eq!(facades.show_account(&key, &package, false).unwrap(), may);
    }
    let seen = facades.accounts_shown(TYPE, &package, false, true).unwrap();
    assert!(seen.iter().all(|(name, _)| name != "hidden"));
}

#[test]
fn a_search_that_finds_two_accounts_asks_in_the_app_that_searched() {
    let (here, home) = (Recorder::default(), scratch());
    let package = captured_start().bind.package_name;
    put_three(&home, &package);
    let (mut asker, _drain, window) = windowed(&here, &home);
    let search = |owner: &mut _| {
        call(owner, GET_ACCOUNT_BY_FEATURES, |w| {
            w.i32(1).string("one").string("dev.app");
        })
    };
    let given = |name| vec![pair("accountType", TYPE), pair("authAccount", name)];
    for (answer, expected) in [(1, Ok(given("maybe"))), (u16::MAX, Err(4))] {
        assert_eq!(search(&mut asker), 0);
        arrive(&mut asker, OTHER_UID, ROOT);
        carried(&here, ACCOUNT);
        // What the session of the authenticator says when both have it.
        let done = {
            let mut w = Writer::default();
            w.interface(LINK)
                .i32(asker.neighbors.known[0].accounts[0].id as i32);
            let names = vec!["open".to_owned(), "maybe".to_owned()];
            accounts::Outcome::Choose(TYPE.into(), names).write(&mut w, &mut Vec::new());
            Parcel::new(w.bytes, Vec::new())
        };
        window.send(&[1]).unwrap();
        link(&mut asker, OTHER_UID, ACCOUNT_DONE, &done);
        assert!(heard(&here).is_empty(), "the user did not answer");
        assert_eq!(here.watched.borrow().len(), 1, "it is held meanwhile");
        asker.event_source().unwrap();
        assert_eq!(
            shown(&window),
            "\x11Mail\nopen (dev.type)\nmaybe (dev.type)"
        );
        window.send(&u16::to_be_bytes(answer)).unwrap();
        asker.event_source().unwrap();
        assert_eq!(heard(&here), [expected]);
        assert!(here.watched.borrow().is_empty());
    }

    // The process that asked dies with the list on screen.
    assert_eq!(search(&mut asker), 0);
    arrive(&mut asker, OTHER_UID, ROOT);
    here.codes();
    let names = vec!["open".to_owned(), "maybe".to_owned()];
    asker.account_response(RESPONSE, &accounts::Outcome::Choose(TYPE.into(), names));
    window.send(&[1]).unwrap();
    asker.event_source().unwrap();
    shown(&window);
    asker.forget_asked(RESPONSE);
    asker.account_asker_died(RESPONSE);
    window.send(&u16::to_be_bytes(0)).unwrap();
    asker.event_source().unwrap();
    assert!(heard(&here).is_empty());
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

    // The other session falls before it answers.
    assert_eq!(add(&mut asker), 0);
    arrive(&mut asker, OTHER_UID, ROOT);
    link(&mut asker, OTHER_UID, STAYS, &stays(1));
    here.codes();
    asker.died(ROOT.into());
    assert_eq!(heard(&here), [Err(1)]);
    assert!(here.watched.borrow().is_empty());
}

fn stays(stays: i32) -> Parcel {
    let mut w = Writer::default();
    w.interface(LINK).i32(stays);
    Parcel::new(w.bytes, Vec::new())
}

/// The process of Android outlives its window, and the session here does not.
/// What the authenticator had not begun is for the next session, and a screen
/// that the user left is cancelled. One that fell is a failure, as there.
#[test]
fn the_end_of_the_other_session_is_told_apart_from_its_fall() {
    const LATER: Option<i32> = None;
    for (on_screen, said, expected) in [
        (false, &[1][..], Some(1)),
        (false, &[], LATER),
        (false, &[0], LATER),
        (false, &[1, 0], LATER),
        (true, &[1], Some(1)),
        (true, &[], Some(1)),
        (true, &[1, 0], Some(4)),
    ] {
        let case = format!("{on_screen} {said:?}");
        let (here, home) = (Recorder::default(), scratch());
        let mut asker = open(&here, &home, world("dev.other", false, true));
        let added = call(&mut asker, ADD_ACCOUNT, |w| {
            w.i32(-1).i32(-1).i32(1).i32(0);
        });
        assert_eq!(added, 0);
        arrive(&mut asker, OTHER_UID, ROOT);
        let request = carried(&here, ACCOUNT);
        if on_screen {
            let mut r = Reader::with_objects(&request.bytes, &request.offsets);
            r.interface(LINK).unwrap();
            let id = r.i32().unwrap();
            let needs = needs_screen("dev.other", 7);
            let mut r = Reader::with_objects(&needs.bytes, &needs.offsets);
            r.interface("android.accounts.IAccountAuthenticatorResponse")
                .unwrap();
            r.i32().unwrap();
            let screen = PrivateExtras::read(&mut r).unwrap().unwrap();
            let (mut w, mut objects) = (Writer::default(), Vec::new());
            w.interface(LINK).i32(id).i32(0);
            screen.write_with_objects(&mut w, &mut objects, |_| true);
            let needs = received(&Parcel::new(w.bytes, objects), 72);
            link(&mut asker, OTHER_UID, ACCOUNT_DONE, &needs);
        }
        for said in said {
            link(&mut asker, OTHER_UID, STAYS, &stays(*said));
        }
        // Another app does not speak for it.
        link(&mut asker, OTHER_UID + 1, STAYS, &stays(0));
        here.codes();
        asker.died(ROOT.into());
        let told: Vec<_> = expected.into_iter().map(Err).collect();
        assert_eq!(heard(&here), told, "{case}");
        if expected.is_none() {
            arrive(&mut asker, OTHER_UID, ROOT);
            assert_eq!(carried(&here, ACCOUNT).bytes, request.bytes, "{case}");
        }
    }
}

#[test]
fn a_session_that_ends_says_so_and_takes_no_account() {
    let (there, home) = (Recorder::default(), scratch());
    let mut owner = open(&there, &home, World::default());
    let own = owner.start.bind.package_name.clone();
    owner.start.others = Some(Box::new(world(&own, true, true)));
    let visit = |handle| {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(LINK);
        w.handle(&mut objects, handle);
        Parcel::new(w.bytes, objects)
    };
    link(&mut owner, OTHER_UID, VISIT, &visit(71));
    assert_eq!(carried(&there, STAYS).bytes, stays(1).bytes);
    owner.take_leave();
    assert!(there.codes().is_empty(), "it stays");

    owner.window_drawn = true;
    owner.state = State::Destroying;
    owner.take_leave();
    assert_eq!(carried(&there, STAYS).bytes, stays(0).bytes);
    owner.take_leave();
    assert!(there.codes().is_empty(), "told once");
    link(&mut owner, OTHER_UID, VISIT, &visit(72));
    assert_eq!(carried(&there, STAYS).bytes, stays(0).bytes);

    // The request of a session that came too late is not touched.
    let (here, home) = (Recorder::default(), scratch());
    let mut asker = open(&here, &home, world("dev.other", false, true));
    call(&mut asker, ADD_ACCOUNT, |w| {
        w.i32(-1).i32(-1).i32(1).i32(0);
    });
    arrive(&mut asker, OTHER_UID, ROOT);
    let request = received(&carried(&here, ACCOUNT), 73);
    link(&mut owner, OTHER_UID, ACCOUNT, &request);
    assert!(there.codes().is_empty() && !there.watched.borrow().contains(&73));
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
    target.flags = NEW_TASK;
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
    objects
        .extend((binders.iter()).map(|at| start as u64 + screen_at as u64 + body_at as u64 + at));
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
    assert!(
        owner.accounts.waits(node),
        "the session waits for the screen"
    );
    let login = intent(&own, "dev.app.Login");
    assert!(owner.accounts.offered(OTHER_UID, &login));
    assert!(!owner.accounts.offered(OTHER_UID + 1, &login));
    let another = intent(&own, "dev.app.Other");
    assert!(!owner.accounts.offered(OTHER_UID, &another));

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
    assert!(!owner.accounts.offered(OTHER_UID, &login));
    let done = carried(&there, ACCOUNT_DONE);
    link(&mut asker, OTHER_UID, ACCOUNT_DONE, &done);
    let given = vec![pair("accountType", TYPE), pair("authAccount", "new")];
    assert_eq!(heard(&here), [Ok(given)]);
    assert!(asker.neighbors.known.is_empty());
}

/// An app that gives no Activity to `addAccount` opens the screen itself. r1
/// is done with the session by then, and the Intent carries its object still.
#[test]
fn a_screen_that_the_app_opens_itself_carries_a_session_that_is_over() {
    let (here, there, home) = (Recorder::default(), Recorder::default(), scratch());
    let mut asker = open(&here, &home, world("dev.other", false, true));
    let added = call(&mut asker, ADD_ACCOUNT, |w| {
        w.i32(-1).i32(-1).i32(0).i32(0);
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
    let mut back = intent(&own, "dev.app.Login");
    back.extras = Some({
        let mut r = Reader::with_objects(&needs.bytes, &needs.offsets);
        r.interface("android.accounts.IAccountAuthenticatorResponse")
            .unwrap();
        r.i32().unwrap();
        PrivateExtras::read(&mut r).unwrap().unwrap()
    });
    let tell = |owner: &mut ActivityAuthority<'_, Recorder>| {
        owner.oneway(&Call {
            node,
            code: 1,
            uid: owner.start.uid,
            pid: 0,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &needs.bytes,
            objects: &needs.offsets,
        });
    };
    tell(&mut owner);
    assert_eq!(carried(&there, ACCOUNT_DONE).offsets.len(), 1);
    assert!(!owner.accounts.waits(node));
    assert!(!owner.accounts.offered(OTHER_UID, &intent(&own, "dev.app.Login")));
    assert!(!owner.strange_extras(&back, 1));
    // It does nothing any more, and no other object of a session may go.
    tell(&mut owner);
    assert!(there.codes().is_empty());
    assert!(!owner.accounts.passes(node + 1) && !owner.accounts.passes(node - 1));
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

    // One of two: the user chooses, and without a window nobody does.
    assert_eq!(search(&mut owner, GET_ACCOUNT_BY_FEATURES, &[]), 0);
    assert_eq!(heard(&recorder), [Err(4)]);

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

fn unanswered(recorder: &Recorder) -> bool {
    (recorder.sent.borrow().iter()).all(|(_, code, _)| *code != transaction::SCHEDULE_TRANSACTION)
}

/// The Activity of this app wants an account, and the session of `dev.other`
/// is asked for a new one with the number that is returned.
fn adds<'a>(
    here: &'a Recorder,
    home: &Scratch,
    from_list: bool,
) -> (
    ActivityAuthority<'a, Recorder>,
    FinishRequest,
    std::os::unix::net::UnixDatagram,
    i32,
) {
    let (mut asker, drain, window) = windowed(here, home);
    let mut target = chooser(None);
    if from_list {
        window.send(&[1]).unwrap();
        assert_eq!(start(&mut asker, &target, 5), 0);
        asker.event_source().unwrap();
        shown(&window);
        window.send(&u16::to_be_bytes(2)).unwrap();
        asker.event_source().unwrap();
    } else {
        // Without an account to show there is no list.
        let mut list = Writer::default();
        (list.i32(1).string("allowableAccounts").i32(11))
            .i32(4)
            .i32(0);
        target.extras = Some(PrivateExtras::of(list.bytes));
        assert_eq!(start(&mut asker, &target, 5), 0);
    }
    assert!(unanswered(here), "the user is not done");
    arrive(&mut asker, OTHER_UID, ROOT);
    let request = carried(here, ACCOUNT);
    let mut r = Reader::with_objects(&request.bytes, &request.offsets);
    r.interface(LINK).unwrap();
    let id = r.i32().unwrap();
    (asker, drain, window, id)
}

fn told(id: i32, outcome: &accounts::Outcome) -> Parcel {
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface(LINK).i32(id);
    outcome.write(&mut w, &mut objects);
    Parcel::new(w.bytes, objects)
}

fn result_of(name: &str, account_type: &str) -> accounts::Outcome {
    accounts::Outcome::Result(options(&[
        ("authAccount", text(name)),
        ("accountType", text(account_type)),
    ]))
}

fn put_new(home: &Scratch, seen: &str) {
    use std::io::Write;
    let index = home.0.join("accounts/index.tsv");
    let mut index = std::fs::OpenOptions::new()
        .append(true)
        .open(index)
        .unwrap();
    writeln!(index, "{TYPE}\tnew\tdev.other\t{seen}\t0\t").unwrap();
}

#[test]
fn an_authenticator_without_a_screen_adds_for_nobody() {
    let package = captured_start().bind.package_name;
    let canceled = || accounts::Outcome::Error(4, "canceled".into());
    let failed = || Some((5, -1, Some("error communicating with server".to_owned())));
    let broken = || accounts::Outcome::Error(1, "bind failure".into());
    // Android 15 r1 answers `RESULT_OK` with an error message.
    for (from_list, outcome, expected) in [
        (true, result_of("new", TYPE), failed()),
        (false, result_of("new", TYPE), failed()),
        (false, broken(), failed()),
        (false, canceled(), Some((5, 0, None))),
        // The user still has the list to choose from.
        (true, canceled(), None),
    ] {
        let (here, home) = (Recorder::default(), scratch());
        put_three(&home, &package);
        let (mut asker, _drain, window, id) = adds(&here, &home, from_list);
        put_new(&home, "");
        link(&mut asker, OTHER_UID, ACCOUNT_DONE, &told(id, &outcome));
        match expected {
            Some(expected) => assert_eq!(chosen(&here), expected),
            None => {
                window.send(&[1]).unwrap();
                asker.event_source().unwrap();
                assert!(shown(&window).ends_with("Adicionar conta (dev.type)"));
                assert!(unanswered(&here));
                window.send(&u16::to_be_bytes(1)).unwrap();
                asker.event_source().unwrap();
                assert_eq!(chosen(&here), (5, -1, Some("open".into())));
            }
        }
        assert!(asker.neighbors.known.is_empty(), "nobody is kept open");
        // It is over. The same answer again is nothing.
        link(&mut asker, OTHER_UID, ACCOUNT_DONE, &told(id, &outcome));
        assert!(unanswered(&here));
    }
}

#[test]
fn only_the_result_of_the_screen_tells_the_new_account() {
    let package = captured_start().bind.package_name;
    let hidden = format!("{package}=3");
    let new = || (5, -1, Some("new".to_owned()));
    let result = |name: &str, account_type: &str| {
        let entries = [
            ("authAccount", text(name)),
            ("accountType", text(account_type)),
        ];
        Some(options(&entries))
    };
    for (code, extras, made, expected) in [
        (-1, result("new", TYPE), Some(""), new()),
        // It only says that it is done, and there is a new one.
        (-1, None, Some(""), new()),
        (-1, None, None, (5, 0, None)),
        // It was made, but the screen says that the user gave up.
        (0, result("new", TYPE), Some(""), (5, 0, None)),
        // A name of another type does not count, nor a hidden or absent one.
        (-1, result("open", "dev.type2"), None, (5, 0, None)),
        (-1, result("new", TYPE), Some(&hidden), (5, 0, None)),
        (-1, None, Some(&hidden), (5, 0, None)),
        (-1, result("new", TYPE), None, (5, 0, None)),
    ] {
        let case = format!("{code} {extras:?} {made:?}");
        let (here, home) = (Recorder::default(), scratch());
        put_three(&home, &package);
        let (mut asker, _drain, _window, id) = adds(&here, &home, false);
        let needs = needs_screen("dev.other", 7);
        let mut r = Reader::with_objects(&needs.bytes, &needs.offsets);
        r.interface("android.accounts.IAccountAuthenticatorResponse")
            .unwrap();
        r.i32().unwrap();
        let screen = PrivateExtras::read(&mut r).unwrap().unwrap();
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(LINK).i32(id).i32(0);
        screen.write_with_objects(&mut w, &mut objects, |_| true);
        // Between the sessions the object is a reference.
        let needs = received(&Parcel::new(w.bytes, objects), 72);
        link(&mut asker, OTHER_UID, ACCOUNT_DONE, &needs);
        let asked = carried(&here, SCREEN);
        assert_eq!(asked.offsets.len(), 2, "the session and the response");

        // The response of the authenticator does not count any more, and it
        // may never come.
        if made.is_some() {
            let answered = told(id, &result_of("open", TYPE));
            link(&mut asker, OTHER_UID, ACCOUNT_DONE, &answered);
            assert!(unanswered(&here));
        }

        if let Some(seen) = made {
            put_new(&home, seen);
        }
        let mut r = Reader::with_objects(&asked.bytes, &asked.offsets);
        r.interface(LINK).unwrap();
        let mut w = Writer::default();
        w.interface(LINK).i32(r.i32().unwrap()).i32(code);
        r.nullable_local_binder().unwrap();
        r.string().unwrap();
        assert_eq!(r.i32().unwrap(), 2, "asked by the list, not by the app");
        assert_eq!(r.i32().unwrap(), 0, "the first screen of that app");
        assert_eq!(r.i32().unwrap(), 1);
        let opens = Intent::read_activity(&mut r).unwrap();
        assert_eq!(opens.flags & NEW_TASK, 0, "a new task has no result");
        match extras {
            Some(extras) => {
                w.i32(1);
                let data = Intent {
                    extras: Some(extras),
                    content_user_hint: -2,
                    ..Default::default()
                };
                data.write(&mut w);
            }
            None => drop(w.i32(0)),
        }
        let left = Parcel::new(w.bytes, Vec::new());
        link(&mut asker, OTHER_UID, SCREEN_DONE, &left);
        assert_eq!(chosen(&here), expected, "{case}");
        assert!(asker.neighbors.known.is_empty(), "{case}");
    }
}

#[test]
fn the_app_that_is_its_own_authenticator_opens_its_own_screen() {
    const LOGIN: &str = "org.fossify.commons.activities.AboutActivity";
    enum End {
        Finishes,
        Vanishes,
    }
    for end in [End::Finishes, End::Vanishes] {
        let (recorder, home) = (Recorder::default(), scratch());
        let mut plan = calculator_plan();
        let own = plan.bind.package_name.clone();
        plan.others = Some(Box::new(world(&own, true, false)));
        let manifest = &mut plan.packages.as_mut().unwrap().packages[0].manifest;
        crate::android::package::permission_decl::test_service(manifest, CLASS, "tick");
        let mut owner = ActivityAuthority::new(&recorder, plan);
        owner.thread = Some(THREAD);
        owner.state = State::Resumed;
        owner.neighbors.ready = true;
        owner.facades = Some(
            Facades::new(&recorder, 420, Default::default())
                .with_accounts_in(home.0.join("accounts")),
        );
        put_three(&home, &own);
        let mut offers = owner.account_choices(&chooser(None)).unwrap();
        let Some(accounts::choice::Offer::Add(ask)) = offers.pop() else {
            panic!("a new account is the last line");
        };
        let caller = owner.token();
        owner.add_chosen(caller, *ask, Some(5), Vec::new());
        assert!(owner.neighbors.known.is_empty(), "no other app is asked");

        let mut screen = Writer::default();
        screen.string("android.content.Intent");
        let mut whole = Writer::default();
        put_intent(&mut whole, &intent(&own, LOGIN));
        screen.bytes.extend_from_slice(&whole.bytes[4..]);
        let mut body = Writer::default();
        (body.i32(1).string("intent").i32(4)).i32(screen.bytes.len() as i32);
        body.bytes.extend(screen.bytes);
        let needs = accounts::Outcome::Result(PrivateExtras::of(body.bytes));
        // The one below is not on screen yet, so the new one waits for it.
        owner.adding_told(1, &needs);
        assert_eq!(owner.arriving(), None);
        owner.window_drawn = true;
        owner.show_screens();
        let token = owner.arriving().expect("the screen opens");
        recorder.sent.borrow_mut().clear();

        let result = options(&[("authAccount", text("open")), ("accountType", text(TYPE))]);
        let data = Intent {
            extras: Some(result),
            content_user_hint: -2,
            ..Default::default()
        };
        owner.show_screens();
        assert!(owner.task.results.is_empty(), "it is still open");
        match end {
            End::Vanishes => {
                owner.handoff = Default::default();
                owner.show_screens();
                let (to, result) = owner.task.results.pop().expect("a result");
                assert_eq!(
                    (to, result.request, result.code),
                    (caller_node(caller), 5, 0)
                );
                continue;
            }
            End::Finishes => {}
        }
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        push_binder(&mut w, &mut objects, token);
        w.i32(-1).i32(1);
        data.write(&mut w);
        w.i32(0);
        let call = Call {
            node: CONTROLLER_NODE,
            code: FINISH_ACTIVITY,
            uid: owner.start.uid,
            pid: owner.start.pid,
            security_context: b"",
            parcel: &w.bytes,
            objects: &objects,
        };
        let mut r = Reader::with_objects(&w.bytes, &objects);
        owner.finish_activity(&call, &mut r).ok().unwrap();
        let (to, result) = owner.task.results.pop().expect("a result");
        assert_eq!(
            (to, result.request, result.code),
            (caller_node(caller), 5, -1)
        );
    }
}

fn caller_node(token: Token) -> u64 {
    match token {
        Token::Node(node) => node,
        _ => panic!("an Activity of this session"),
    }
}
