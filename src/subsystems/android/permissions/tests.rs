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
