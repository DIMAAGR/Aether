use super::*;
use crate::subsystems::android::{
    binder::wire::Reader,
    package::{inspection_for_tests, permission_decl::test_manifest},
};

const CAPTURES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/quickcore/r1-counter-captures.txt"
));
const APP: u32 = 10009;

fn platform() -> Permissions {
    // Protection levels as read from the reference profile's
    // framework-res.apk (976 definitions): the three the Counter checks and
    // one of each other kind.
    Permissions::new(&test_manifest(
        "android",
        35,
        &[],
        &[
            ("android.permission.STATUS_BAR_SERVICE", 0x200_0002),
            ("android.permission.INTERACT_ACROSS_USERS", 0x400_0032),
            ("android.permission.INTERACT_ACROSS_USERS_FULL", 0x440_0102),
            ("android.permission.INTERNET", 0x1000),
            ("android.permission.CAMERA", 0x1001),
            ("android.permission.ACCESS_FINE_LOCATION", 0x1001),
        ],
    ))
    .unwrap()
}

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split(' ')
        .find_map(|part| part.strip_prefix(key)?.strip_prefix('='))
}

#[test]
fn the_counter_checks_get_the_reference_answers() {
    let mut permissions = platform();
    permissions
        .install(APP, &inspection_for_tests::counter(), None, || {
            panic!("no applicable permissions")
        })
        .unwrap();
    let lines: Vec<&str> = CAPTURES.lines().collect();
    let mut checked = 0;
    for line in &lines {
        if field(line, "dir") != Some("request")
            || field(line, "interface") != Some("android.app.IActivityManager")
            || field(line, "code") != Some("257")
        {
            continue;
        }
        let hex = field(line, "hex").unwrap();
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        let mut request = Reader::new(&bytes);
        request.interface("android.app.IActivityManager").unwrap();
        let permission = request.nullable_string().unwrap();
        let (_pid, uid, device) = (
            request.i32().unwrap(),
            request.i32().unwrap() as u32,
            request.i32().unwrap(),
        );
        assert!(request.is_empty());
        let id = field(line, "id").unwrap();
        let reply = lines
            .iter()
            .find(|l| field(l, "dir") == Some("reply") && field(l, "id") == Some(id))
            .unwrap();
        let reply = field(reply, "hex").unwrap();
        let expected = i32::from_le_bytes(
            u32::from_str_radix(&reply[8..16], 16)
                .unwrap()
                .to_be_bytes(),
        );
        let answer = permissions
            .check(permission.as_deref(), uid, device, APP)
            .unwrap();
        assert_eq!(answer, expected, "{permission:?}");
        checked += 1;
    }
    assert_eq!(checked, 4);
}

#[test]
fn install_grants_follow_the_protection_level() {
    let mut permissions = platform();
    let app = test_manifest(
        "dev.app",
        35,
        &[
            "android.permission.INTERNET",
            "android.permission.CAMERA",
            "android.permission.ACCESS_FINE_LOCATION",
            "android.permission.STATUS_BAR_SERVICE",
            "android.permission.INTERACT_ACROSS_USERS_FULL",
            "dev.app.OWN",
            "dev.app.PRIVILEGED",
            "unknown.PERMISSION",
        ],
        &[
            ("dev.app.OWN", 0x2),
            ("dev.app.PRIVILEGED", 0x12),
            ("android.permission.INTERNET", 0x2),
        ],
    );
    permissions
        .install(10010, &app, None, || Ok(vec![]))
        .unwrap();
    let check = |name: &str| permissions.check(Some(name), 10010, 0, 10010).unwrap();
    assert_eq!(check("android.permission.INTERNET"), PERMISSION_GRANTED);
    assert_eq!(check("dev.app.OWN"), PERMISSION_GRANTED);
    for denied in [
        "android.permission.CAMERA",
        "android.permission.ACCESS_FINE_LOCATION",
        // FULLER_PERMISSION_MAP only helps when the fuller one is granted.
        "android.permission.ACCESS_COARSE_LOCATION",
        "android.permission.STATUS_BAR_SERVICE",
        "android.permission.INTERACT_ACROSS_USERS",
        "dev.app.PRIVILEGED",
        "unknown.PERMISSION",
    ] {
        assert_eq!(check(denied), PERMISSION_DENIED, "{denied}");
    }
    assert_eq!(
        permissions.check(None, 10010, 0, 10010).unwrap(),
        PERMISSION_DENIED
    );
}

#[test]
fn identities_and_unanswerable_questions() {
    let mut permissions = platform();
    permissions
        .install(10010, &test_manifest("dev.app", 35, &[], &[]), None, || {
            Ok(vec![])
        })
        .unwrap();
    let check = |uid: u32, device: i32, caller: u32| {
        permissions.check(Some("android.permission.CAMERA"), uid, device, caller)
    };
    assert_eq!(check(0, 0, 10010).unwrap(), PERMISSION_GRANTED);
    assert_eq!(check(1000, 0, 10010).unwrap(), PERMISSION_GRANTED);
    assert_eq!(check(99_001, 0, 10010).unwrap(), PERMISSION_DENIED);
    assert_eq!(check(90_001, 0, 10010).unwrap(), PERMISSION_DENIED);
    for (uid, device, caller) in [
        (10010, 1, 10010),
        (110_010, 0, 10010),
        (1013, 0, 10010),
        (10010, 0, 10011),
    ] {
        assert_eq!(
            check(uid, device, caller).unwrap_err().kind(),
            ErrorKind::Unsupported,
            "{uid} {device} {caller}"
        );
    }
    // Older targets, reused app IDs and permissions of other packages.
    for (app_id, manifest) in [
        (10011, test_manifest("dev.old", 22, &[], &[])),
        (10010, test_manifest("dev.again", 35, &[], &[])),
        (10012, test_manifest("dev.other", 35, &["dev.app.X"], &[])),
    ] {
        let mut permissions = platform();
        permissions
            .install(
                10010,
                &test_manifest("dev.app", 35, &[], &[("dev.app.X", 0x2)]),
                None,
                || Ok(vec![]),
            )
            .unwrap();
        assert_eq!(
            permissions
                .install(app_id, &manifest, None, || Ok(vec![]))
                .unwrap_err()
                .kind(),
            ErrorKind::Unsupported,
            "{}",
            manifest.package
        );
    }
}

#[test]
fn failed_install_publishes_neither_definitions_nor_grants() {
    let mut permissions = platform();
    let first = test_manifest("dev.one", 35, &["one.PRIVATE"], &[("one.PRIVATE", 2)]);
    permissions
        .install(APP, &first, None, || Ok(vec![]))
        .unwrap();
    let second = test_manifest(
        "dev.two",
        35,
        &["two.OWN", "one.PRIVATE"],
        &[("two.OWN", 2)],
    );
    let before = permissions.registry.len();
    assert!(
        permissions
            .install(APP + 1, &second, None, || Ok(vec![]))
            .is_err()
    );
    assert_eq!(permissions.registry.len(), before);
    assert!(!permissions.registry.contains_key("two.OWN"));
    assert!(!permissions.apps.contains_key(&(APP + 1)));
    assert_eq!(
        permissions.check(Some("one.PRIVATE"), APP, 0, APP).unwrap(),
        PERMISSION_GRANTED
    );
    let no_splits = || Err(io::ErrorKind::NotFound.into());
    assert_eq!(
        permissions
            .install(APP + 1, &second, None, no_splits)
            .unwrap_err()
            .kind(),
        io::ErrorKind::NotFound
    );
    assert_eq!(permissions.registry.len(), before);
}

#[test]
fn only_an_allowed_runtime_request_becomes_a_grant() {
    use decisions::{Decision, Decisions};
    const CAMERA: &str = "android.permission.CAMERA";
    const FINE: &str = "android.permission.ACCESS_FINE_LOCATION";
    const COARSE: &str = "android.permission.ACCESS_COARSE_LOCATION";
    const STATUS_BAR: &str = "android.permission.STATUS_BAR_SERVICE";
    let app = test_manifest("dev.app", 35, &[CAMERA, FINE, STATUS_BAR], &[]);
    let answers = |choices: &[(&str, Decision)]| {
        let mut permissions = platform();
        permissions
            .install(10010, &app, None, || Ok(vec![]))
            .unwrap();
        let granted = permissions.apply(10010, &Decisions::of(choices)).unwrap();
        // The request list the settings window shows does not shrink.
        assert_eq!(permissions.runtime_requests(10010).count(), 2);
        let check = |name| permissions.check(Some(name), 10010, 0, 10010).unwrap() == 0;
        (granted, [CAMERA, FINE, COARSE, STATUS_BAR].map(check))
    };
    let (allow, deny) = (Decision::Allow, Decision::Deny);
    assert_eq!(answers(&[]), (0, [false; 4]));
    assert_eq!(answers(&[(CAMERA, deny)]), (0, [false; 4]));
    assert_eq!(
        answers(&[(CAMERA, allow), (FINE, deny)]),
        (1, [true, false, false, false])
    );
    // FULLER_PERMISSION_MAP: precise location answers for the approximate one.
    assert_eq!(answers(&[(FINE, allow)]), (1, [false, true, true, false]));
    // A signature permission, one the app does not request and an unknown one.
    assert_eq!(
        answers(&[
            (STATUS_BAR, allow),
            ("android.permission.INTERNET", allow),
            ("unknown.PERMISSION", allow),
        ]),
        (0, [false; 4])
    );
    let mut other = platform();
    assert!(
        other
            .apply(10010, &Decisions::of(&[(CAMERA, allow)]))
            .is_err()
    );
}

#[test]
fn a_request_asks_once_per_group_and_the_second_refusal_is_final() {
    use decisions::{Decision, Decisions};
    let full = |name: &str| format!("android.permission.{name}");
    let runtime = [
        "POST_NOTIFICATIONS",
        "CAMERA",
        "READ_CONTACTS",
        "WRITE_CONTACTS",
        "READ_EXTERNAL_STORAGE",
        "READ_MEDIA_IMAGES",
        "READ_MEDIA_VIDEO",
        "READ_MEDIA_VISUAL_USER_SELECTED",
        "ACCESS_MEDIA_LOCATION",
        "ACCESS_FINE_LOCATION",
        "ACCESS_COARSE_LOCATION",
        "ACCESS_BACKGROUND_LOCATION",
    ]
    .map(full);
    let session = |sdk: i32, choices: &[(&str, Decision)]| {
        let definitions: Vec<_> = runtime.iter().map(|name| (name.as_str(), 1)).collect();
        let mut permissions =
            Permissions::new(&test_manifest("android", 35, &[], &definitions)).unwrap();
        let mut requested: Vec<_> = runtime.iter().map(String::as_str).collect();
        requested.retain(|name| !name.ends_with("WRITE_CONTACTS"));
        let app = test_manifest("dev.app", sdk, &requested, &[]);
        permissions.install(APP, &app, None, || Ok(vec![])).unwrap();
        permissions.apply(APP, &Decisions::of(choices)).unwrap();
        permissions
    };
    let ask = |permissions: &mut Permissions, names: &[&str]| {
        let names: Vec<_> = names.iter().map(|name| full(name)).collect();
        let (prompts, extended) = permissions.plan(APP, &names);
        let short = |name: &String| name.rsplit('.').next().unwrap().to_owned();
        (
            prompts,
            extended.iter().map(short).collect::<Vec<_>>().join(" "),
        )
    };
    let granted = |permissions: &Permissions, name: &str| {
        permissions.check(Some(&full(name)), APP, 0, APP).unwrap() == PERMISSION_GRANTED
    };

    let mut app = session(35, &[]);
    let (prompts, extended) = ask(
        &mut app,
        &[
            "POST_NOTIFICATIONS",
            "READ_MEDIA_IMAGES",
            "WRITE_CONTACTS", // Not requested by the APK.
            "ACCESS_MEDIA_LOCATION",
            "UNKNOWN",
        ],
    );
    assert!(extended.is_empty());
    let covered: Vec<_> = prompts
        .iter()
        .map(|prompt| &prompt.permissions[..])
        .collect();
    assert_eq!(
        covered,
        [
            &[full("POST_NOTIFICATIONS")][..],
            &[full("READ_MEDIA_IMAGES"), full("ACCESS_MEDIA_LOCATION")]
        ]
    );
    assert_eq!(prompts[0].purpose, "envie notificações");

    // The first refusal leaves room for an explanation and one more try.
    let notifications = &prompts[0];
    let post = full("POST_NOTIFICATIONS");
    assert!(!app.rationale(APP, &post));
    assert_eq!(app.answer(APP, notifications, false), Decision::DenyOnce);
    assert!(app.rationale(APP, &post));
    assert_eq!(ask(&mut app, &["POST_NOTIFICATIONS"]).0.len(), 1);
    assert_eq!(app.answer(APP, notifications, false), Decision::Deny);
    assert!(!app.rationale(APP, &post));
    assert!(ask(&mut app, &["POST_NOTIFICATIONS"]).0.is_empty());
    assert!(!granted(&app, "POST_NOTIFICATIONS"));
    // The same two steps across sessions, and a choice made in the settings.
    let mut again = session(35, &[(&post, Decision::DenyOnce)]);
    assert!(again.rationale(APP, &post));
    assert_eq!(again.answer(APP, notifications, false), Decision::Deny);
    let mut fixed = session(35, &[(&post, Decision::Deny)]);
    assert!(ask(&mut fixed, &["POST_NOTIFICATIONS"]).0.is_empty());
    assert!(fixed.undecided(APP, &post));
    let allowed = Decisions::of(&[(&post, Decision::Allow)]);
    assert_eq!(fixed.apply(APP, &allowed).unwrap(), 1);
    assert!(granted(&fixed, "POST_NOTIFICATIONS") && !fixed.undecided(APP, &post));
    // Taking it away needs a new process.
    fixed
        .apply(APP, &Decisions::of(&[(&post, Decision::Deny)]))
        .unwrap();
    assert!(granted(&fixed, "POST_NOTIFICATIONS"));

    // An allowed group extends to the rest without a prompt.
    assert_eq!(app.answer(APP, &prompts[1], true), Decision::Allow);
    assert_eq!(
        ask(&mut app, &["READ_MEDIA_VIDEO", "READ_MEDIA_IMAGES"]),
        (vec![], "READ_MEDIA_VIDEO".into())
    );
    assert!(granted(&app, "READ_MEDIA_VIDEO"));
    // Selected items alone are neither the group nor something to ask for.
    let selected = full("READ_MEDIA_VISUAL_USER_SELECTED");
    let mut partial = session(35, &[(&selected, Decision::Allow)]);
    assert_eq!(ask(&mut partial, &["READ_MEDIA_IMAGES"]).0.len(), 1);
    assert_eq!(
        ask(&mut partial, &["ACCESS_MEDIA_LOCATION"]),
        (vec![], String::new())
    );

    // Storage gave way to the media permissions in T.
    assert!(ask(&mut app, &["READ_EXTERNAL_STORAGE"]).0.is_empty());
    let old = ask(&mut session(32, &[]), &["READ_EXTERNAL_STORAGE"]).0;
    assert_eq!(old.len(), 1);
    assert!(old[0].permissions.contains(&full("READ_MEDIA_IMAGES")));

    // Precise location needs the approximate one in the same request from S
    // on, may be asked for later, and background access is never a prompt.
    assert!(ask(&mut app, &["ACCESS_FINE_LOCATION"]).0.is_empty());
    assert!(ask(&mut app, &["ACCESS_BACKGROUND_LOCATION"]).0.is_empty());
    let coarse = full("ACCESS_COARSE_LOCATION");
    let mut near = session(35, &[(&coarse, Decision::Allow)]);
    let both = ["ACCESS_FINE_LOCATION", "ACCESS_COARSE_LOCATION"];
    assert_eq!(ask(&mut near, &both).0.len(), 1);
    assert!(!granted(&near, "ACCESS_FINE_LOCATION"));
    // Another app.
    assert_eq!(app.plan(APP + 1, &[full("CAMERA")]), (vec![], vec![]));
}

#[test]
fn exact_alarms_follow_the_user_and_never_become_a_permission() {
    use decisions::{Decision, Decisions};
    const EXACT: &str = "android.permission.SCHEDULE_EXACT_ALARM";
    let session = |sdk, requested: &[&str], choice: Option<Decision>| {
        // signature|privileged|appop, as in framework-res of r1.
        let platform = test_manifest("android", 35, &[], &[(EXACT, 0x52)]);
        let mut permissions = Permissions::new(&platform).unwrap();
        let app = test_manifest("dev.app", sdk, requested, &[]);
        permissions.install(APP, &app, None, || Ok(vec![])).unwrap();
        let choices: Vec<_> = choice.map(|c| (EXACT, c)).into_iter().collect();
        assert_eq!(permissions.apply(APP, &Decisions::of(&choices)).unwrap(), 0);
        permissions
    };
    let (allow, deny) = (Some(Decision::Allow), Some(Decision::Deny));
    for (sdk, requested, choice, expected) in [
        (35, &[EXACT][..], None, Some(false)),
        (35, &[EXACT], allow, Some(true)),
        (35, &[EXACT], deny, Some(false)),
        // On by default until T.
        (32, &[EXACT], None, Some(true)),
        (32, &[EXACT], deny, Some(false)),
        // Before S there is nothing to allow, nor without declaring it.
        (30, &[EXACT], allow, None),
        (35, &[], allow, None),
    ] {
        let mut permissions = session(sdk, requested, choice);
        assert_eq!(permissions.exact_alarms(APP), expected, "{sdk} {choice:?}");
        assert_eq!(
            permissions.runtime_requests(APP).any(|name| name == EXACT),
            expected.is_some()
        );
        assert_eq!(
            permissions.check(Some(EXACT), APP, 0, APP).unwrap(),
            PERMISSION_DENIED
        );
        // It is not a prompt of requestPermissions either.
        assert!(permissions.plan(APP, &[EXACT.into()]).0.is_empty());
    }
    // Allowed with the app open, and kept until it opens again.
    let mut live = session(35, &[EXACT], None);
    live.apply(APP, &Decisions::of(&[(EXACT, Decision::Allow)]))
        .unwrap();
    live.apply(APP, &Decisions::of(&[(EXACT, Decision::Deny)]))
        .unwrap();
    assert_eq!(live.exact_alarms(APP), Some(true));
}

#[test]
fn all_files_change_only_when_the_process_can_reach_them() {
    use decisions::{Decision, Decisions};
    const FILES: &str = "android.permission.MANAGE_EXTERNAL_STORAGE";
    // signature|appop|preinstalled, as in framework-res of r1.
    let platform = test_manifest("android", 35, &[], &[(FILES, 0x442)]);
    let choice = |decision| Decisions::of(&[(FILES, decision)]);
    for (requested, first, expected) in [
        (&[FILES][..], Some(Decision::Allow), true),
        (&[FILES], Some(Decision::Deny), false),
        (&[FILES], None, false),
        (&[], Some(Decision::Allow), false),
    ] {
        let mut permissions = Permissions::new(&platform).unwrap();
        let app = test_manifest("dev.app", 35, requested, &[]);
        permissions.install(APP, &app, None, || Ok(vec![])).unwrap();
        assert!(!permissions.all_files(APP));
        let first = first.map(choice).unwrap_or_else(|| Decisions::of(&[]));
        assert_eq!(permissions.apply(APP, &first).unwrap(), 0);
        for later in [Decision::Allow, Decision::Deny] {
            assert_eq!(permissions.all_files(APP), expected);
            permissions.apply(APP, &choice(later)).unwrap();
        }
        assert_eq!(permissions.all_files(APP), expected);
        // The authority opens the storage first, and only to who may ask.
        let may = permissions.may_open_all_files(APP);
        assert_eq!(may, !requested.is_empty() && !expected);
        if may {
            permissions.open_all_files(APP);
            assert!(permissions.all_files(APP) && !permissions.may_open_all_files(APP));
        }
        assert_eq!(
            permissions.runtime_requests(APP).any(|name| name == FILES),
            !requested.is_empty()
        );
        // It is neither a permission of the process nor a prompt.
        assert_eq!(
            permissions.check(Some(FILES), APP, 0, APP).unwrap(),
            PERMISSION_DENIED
        );
        assert!(permissions.plan(APP, &[FILES.into()]).0.is_empty());
    }
}

#[test]
fn the_store_role_is_the_users_and_only_of_the_laboratory() {
    use decisions::{Decision, Decisions};
    const STORE: &str = "android.permission.INSTALL_PACKAGES";
    const ACROSS: &str = "android.permission.INTERACT_ACROSS_USERS";
    let laboratory = cfg!(feature = "counter-audit");
    // signature|privileged, as in framework-res of r1.
    let platform = test_manifest("android", 35, &[], &[(STORE, 0x12), (ACROSS, 0x12)]);
    for declares in [true, false] {
        let asked = [STORE, ACROSS];
        let app = test_manifest("dev.app", 35, &asked[usize::from(!declares)..], &[]);
        let mut permissions = Permissions::new(&platform).unwrap();
        permissions.install(APP, &app, None, || Ok(vec![])).unwrap();
        let known = laboratory && declares;
        assert_eq!(permissions.runtime_requests(APP).any(|name| name == STORE), known);
        assert!(!permissions.store(APP), "off until the user gives it");
        for (choice, given) in [(Decision::Allow, true), (Decision::Deny, false)] {
            permissions.apply(APP, &Decisions::of(&[(STORE, choice)])).unwrap();
            assert_eq!(permissions.store(APP), known && given);
            let offers = known.then_some(given);
            assert_eq!(permissions.may_offer_installs(APP), offers);
            // The role is not the source, and grants nothing.
            assert_eq!(permissions.install_packages(APP), None);
            for name in asked {
                let answer = permissions.check(Some(name), APP, 0, APP).unwrap();
                assert_eq!(answer, PERMISSION_DENIED, "{name}");
            }
        }
    }
}

#[test]
fn install_packages_changes_only_when_user_allows_this_source() {
    use decisions::{Decision, Decisions};
    const INSTALL: &str = "android.permission.REQUEST_INSTALL_PACKAGES";
    // signature|internal, as in framework-res of r1.
    let platform = test_manifest("android", 35, &[], &[(INSTALL, 0x12)]);
    let choice = |decision| Decisions::of(&[(INSTALL, decision)]);
    for (requested, first, expected) in [
        (&[INSTALL][..], Some(Decision::Allow), Some(true)),
        (&[INSTALL], Some(Decision::Deny), Some(false)),
        (&[INSTALL], None, Some(false)),
        (&[], Some(Decision::Allow), None),
    ] {
        let mut permissions = Permissions::new(&platform).unwrap();
        let app = test_manifest("dev.app", 35, requested, &[]);
        permissions.install(APP, &app, None, || Ok(vec![])).unwrap();
        let initial = (!requested.is_empty()).then_some(false);
        assert_eq!(permissions.install_packages(APP), initial);
        let first = first.map(choice).unwrap_or_else(|| Decisions::of(&[]));
        assert_eq!(permissions.apply(APP, &first).unwrap(), 0);
        assert_eq!(permissions.install_packages(APP), expected);
        assert_eq!(
            permissions.runtime_requests(APP).any(|name| name == INSTALL),
            !requested.is_empty()
        );
        // Never granted through checkPermission nor requestPermissions.
        assert_eq!(
            permissions.check(Some(INSTALL), APP, 0, APP).unwrap(),
            PERMISSION_DENIED
        );
        assert!(permissions.plan(APP, &[INSTALL.into()]).0.is_empty());
    }
    // Reversible at runtime: Allow -> Deny flips back to false.
    let mut live = Permissions::new(&platform).unwrap();
    let app = test_manifest("dev.app", 35, &[INSTALL], &[]);
    live.install(APP, &app, None, || Ok(vec![])).unwrap();
    live.apply(APP, &choice(Decision::Allow)).unwrap();
    assert_eq!(live.install_packages(APP), Some(true));
    live.apply(APP, &choice(Decision::Deny)).unwrap();
    assert_eq!(live.install_packages(APP), Some(false));
}

#[test]
fn battery_optimization_exemption_stays_separate_from_normal_permission() {
    use decisions::{Decision, Decisions};
    const BATTERY: &str = "android.permission.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS";
    // protectionLevel="normal" (0x0) in Android 15 r1 framework-res.apk.
    let platform = test_manifest("android", 35, &[], &[(BATTERY, 0)]);
    let choice = |decision| Decisions::of(&[(BATTERY, decision)]);
    let mut permissions = Permissions::new(&platform).unwrap();
    let app = test_manifest("dev.app", 35, &[BATTERY], &[]);
    permissions.install(APP, &app, None, || Ok(vec![])).unwrap();
    // The normal permission is granted, while battery exemption starts false.
    assert_eq!(
        permissions.check(Some(BATTERY), APP, 0, APP).unwrap(),
        PERMISSION_GRANTED
    );
    assert_eq!(permissions.battery_optimization(APP), Some(false));
    assert!(permissions.runtime_requests(APP).any(|name| name == BATTERY));
    // Reversible user toggle in Settings.
    permissions.apply(APP, &choice(Decision::Allow)).unwrap();
    assert_eq!(permissions.battery_optimization(APP), Some(true));
    permissions.apply(APP, &choice(Decision::Deny)).unwrap();
    assert_eq!(permissions.battery_optimization(APP), Some(false));
    permissions.apply(APP, &Decisions::of(&[])).unwrap();
    assert_eq!(permissions.battery_optimization(APP), Some(false));
    // App without declaration returns None.
    let mut other = Permissions::new(&platform).unwrap();
    let plain = test_manifest("dev.plain", 35, &[], &[]);
    other.install(APP, &plain, None, || Ok(vec![])).unwrap();
    assert_eq!(other.battery_optimization(APP), None);
}

#[test]
fn a_package_sees_its_requests_as_they_stand_now() {
    let mut permissions = platform();
    let location = "android.permission.ACCESS_FINE_LOCATION";
    let uses = ["dev.app.OWN", location, "unknown.PERMISSION"];
    let manifest = test_manifest("dev.app", 35, &uses, &[("dev.app.OWN", 2)]);
    permissions
        .install(10010, &manifest, None, || Ok(vec![]))
        .unwrap();
    let flags = |permissions: &Permissions| {
        let requested = permissions.requested(10010);
        assert!(requested.iter().map(|(name, _)| name).eq(uses.iter()));
        requested
            .into_iter()
            .map(|(_, flags)| flags)
            .collect::<Vec<_>>()
    };
    assert_eq!(flags(&permissions), [3, 1, 1]);
    let prompt = requests::Prompt {
        permissions: vec![location.into()],
        purpose: String::new(),
    };
    permissions.answer(10010, &prompt, true);
    assert_eq!(flags(&permissions), [3, 3, 1]);
    assert!(permissions.requested(10011).is_empty());
}
