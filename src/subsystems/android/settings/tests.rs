use super::*;
use std::collections::BTreeMap;

const CAPTURES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/quickcore/r1-counter-captures.txt"
));
const UID: u32 = 10009;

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

/// Request, its object offsets and the reply the reference gave.
pub(crate) fn exchanges() -> Vec<(Vec<u8>, Vec<u64>, Vec<u8>)> {
    let lines: Vec<&str> = CAPTURES.lines().collect();
    lines
        .iter()
        .filter(|line| {
            field(line, "dir") == Some("request") && field(line, "interface") == Some(DESCRIPTOR)
        })
        .map(|line| {
            let id = field(line, "id").unwrap();
            assert_eq!(field(line, "code"), Some("21"));
            let reply = lines
                .iter()
                .find(|reply| {
                    field(reply, "dir") == Some("reply") && field(reply, "id") == Some(id)
                })
                .unwrap();
            let objects = field(line, "objects")
                .unwrap()
                .split(',')
                .map(|offset| offset.parse().unwrap())
                .collect();
            (
                hex(field(line, "hex").unwrap()),
                objects,
                hex(field(reply, "hex").unwrap()),
            )
        })
        .collect()
}

fn caller(uid: u32) -> Option<Caller> {
    (uid % PER_USER_RANGE == UID).then_some(Caller {
        target_sdk: 35,
        test_only: false,
        privileged: false,
    })
}

fn authority(rows: &[(&str, Option<&str>)], region: bool) -> SettingsAuthority {
    let mut authority = SettingsAuthority::new(table::store(rows), Box::new(caller));
    if !region {
        authority.generations = None;
    }
    authority
}

fn call<'a>(code: u32, uid: u32, parcel: &'a [u8], objects: &'a [u64]) -> Call<'a> {
    Call {
        node: NODE,
        pid: 2,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        code,
        uid,
        parcel,
        objects,
    }
}

fn request(authority: &str, method: &str, name: &str, tracking: bool) -> Vec<u8> {
    let mut writer = Writer::default();
    writer.interface(DESCRIPTOR).i32(8).i32(0);
    writer.string(authority).string(method).string(name);
    let extras = if tracking {
        vec![(TRACK_GENERATION, Reply::String(None))]
    } else {
        Vec::new()
    };
    bundle::write(&mut writer, extras);
    writer.bytes
}

fn get(authority: &mut SettingsAuthority, uid: u32, name: &str, tracking: bool) -> Parcel {
    let parcel = request(AUTHORITY, "GET_global", name, tracking);
    authority.answer(&call(CALL, uid, &parcel, &[]))
}

/// The `Bundle` entries of a reply, by key, as raw words after the key.
fn reply_entries(reply: &[u8]) -> BTreeMap<String, i32> {
    let mut reader = Reader::new(reply);
    assert_eq!(reader.i32().unwrap(), 0);
    let length = reader.i32().unwrap();
    if length == 0 {
        return BTreeMap::new();
    }
    reader.i32().unwrap();
    let mut entries = BTreeMap::new();
    for _ in 0..reader.i32().unwrap() {
        let key = reader.string().unwrap();
        let kind = reader.i32().unwrap();
        let word = match kind {
            -1 => -1,
            1 => reader.i32().unwrap(),
            0 => {
                reader.string().unwrap();
                -2
            }
            2 | 4 => {
                let size = reader.i32().unwrap();
                reader.take(size as usize).unwrap();
                -4
            }
            other => panic!("value type {other}"),
        };
        entries.insert(key, word);
    }
    assert!(reader.is_empty());
    entries
}

fn status(reply: &Parcel) -> i32 {
    i32::from_le_bytes(reply.bytes[..4].try_into().unwrap())
}

#[test]
fn captured_requests_get_the_captured_replies() {
    let exchanges = exchanges();
    assert_eq!(exchanges.len(), 3);
    let mut authority = authority(&[], true);
    for (request, objects, expected) in exchanges {
        let reply = authority.answer(&call(CALL, UID, &request, &objects));
        assert_eq!(reply.offsets, [196]);
        assert!(reply.file.is_some());
        assert!(matches!(reply.region, Some(SharedRegion::Settings(_))));
        // The descriptor number is the reference's own; the broker writes ours.
        let mut masked = expected.clone();
        masked[204..212].copy_from_slice(&reply.bytes[204..212]);
        assert_eq!(reply.bytes, masked);
        assert_ne!(expected[204..212], [0; 8]);
    }
}

#[cfg(feature = "keystore")]
#[test]
fn system_and_secure_answer_only_proven_initial_values() {
    let mut owner = SettingsAuthority::new(Store::fresh_global(), Box::new(caller));
    owner.system = Store::fresh_system();
    owner.secure = Store::fresh_secure();
    let mut ask = |method, name, tracking| {
        owner.answer(&call(
            CALL,
            UID,
            &request(AUTHORITY, method, name, tracking),
            &[],
        ))
    };
    let clock = ask("GET_system", "time_12_24", false);
    assert_eq!(reply_entries(&clock.bytes).get("value"), Some(&-1));
    let haptic = ask("GET_system", "haptic_feedback_enabled", false);
    assert_eq!(reply_entries(&haptic.bytes).get("value"), Some(&-2));
    // Each table tracks its generations in a region of its own.
    let label = |parcel: &Parcel| match parcel.region {
        Some(SharedRegion::Settings(label)) => label,
        _ => panic!("no settings region"),
    };
    let system = label(&ask("GET_system", "date_format", true));
    let secure = label(&ask("GET_secure", "long_press_timeout", true));
    assert_ne!(system, secure);
    assert_eq!(system, label(&ask("GET_system", "time_12_24", true)));
    // Never written on a fresh user, and a name that another table owns.
    for (method, name) in [
        ("GET_system", "notification_sound"),
        ("GET_secure", "time_12_24"),
    ] {
        let reply = ask(method, name, false);
        assert_eq!(status(&reply), 0, "{name}");
        assert_eq!(reply_entries(&reply.bytes).get("value"), Some(&-1));
    }
    // The identity, a write and a key the app cannot read are refused,
    // never answered as null.
    for (method, name, expected) in [
        ("GET_secure", "android_id", DB_UNSUPPORTED_OPERATION),
        ("PUT_system", "time_12_24", DB_UNSUPPORTED_OPERATION),
        ("PUT_global", "device_provisioned", EX_SECURITY),
        ("PUT_secure", "time_12_24", EX_SECURITY),
        (
            "GET_secure",
            "accessibility_allow_diagonal_scrolling",
            EX_SECURITY,
        ),
    ] {
        assert_eq!(status(&ask(method, name, false)), expected, "{name}");
    }
}

#[cfg(feature = "keystore")]
#[test]
fn only_a_store_keeps_names_that_android_does_not_have() {
    let write = |method: &str, name: &str, value: Option<&str>| {
        let value: Option<Vec<u16>> = value.map(|value| value.encode_utf16().collect());
        let mut w = Writer::default();
        w.interface(DESCRIPTOR).i32(8).i32(0);
        w.string(AUTHORITY).string(method).string(name);
        bundle::write(&mut w, vec![(VALUE, Reply::String(value.as_deref()))]);
        w.bytes
    };
    let mut owner = SettingsAuthority::new(Store::fresh_global(), Box::new(caller));
    owner.secure = Store::fresh_secure();
    let ask = |owner: &mut SettingsAuthority, bytes: Vec<u8>| {
        owner.answer(&call(CALL, UID, &bytes, &[]))
    };
    let read = |method, name| request(AUTHORITY, method, name, true);
    let set = "store_setup_done";
    // Any other app is refused, and nothing is kept.
    let refused = ask(&mut owner, write("PUT_secure", set, Some("1")));
    assert_eq!(status(&refused), EX_SECURITY);
    owner.keep_for_itself();
    let unset = ask(&mut owner, read("GET_secure", set));
    assert_eq!(reply_entries(&unset.bytes).get(VALUE), Some(&-1));
    assert!(unset.region.is_none(), "the client must not keep that it is unset");
    let written = ask(&mut owner, write("PUT_secure", set, Some("1")));
    assert_eq!(written.bytes, [[0; 4], [0xff; 4]].concat());
    let kept = ask(&mut owner, read("GET_secure", set));
    assert_eq!(reply_entries(&kept.bytes).get(VALUE), Some(&-2));
    assert!(owner.secure.get(set).is_none());
    // The tables are apart, and no setting of the device can be written.
    let other = ask(&mut owner, read("GET_global", set));
    assert_eq!(reply_entries(&other.bytes).get(VALUE), Some(&-1));
    for (method, name) in [
        ("PUT_global", "device_provisioned"),
        ("PUT_global", "verifier_verify_adb_installs"),
        ("PUT_secure", "accessibility_enabled"),
    ] {
        let reply = ask(&mut owner, write(method, name, Some("0")));
        assert_eq!(status(&reply), EX_SECURITY, "{name}");
    }
    for number in 0..2 * KEPT_NAMES {
        let name = format!("n{number}");
        ask(&mut owner, write("PUT_global", &name, Some("")));
    }
    assert_eq!(owner.kept.as_ref().unwrap().len(), KEPT_NAMES);
    ask(&mut owner, write("PUT_secure", set, None));
    assert_eq!(owner.kept.as_ref().unwrap().len(), KEPT_NAMES - 1);
}

#[cfg(feature = "keystore")]
#[test]
fn fresh_user_reads_the_provider_defaults_and_unset_names() {
    let mut owner = SettingsAuthority::new(Store::fresh_global(), Box::new(caller));
    for (request, objects, expected) in exchanges() {
        let reply = owner.answer(&call(CALL, UID, &request, &objects));
        assert!(reply.file.is_some());
        let mut masked = expected;
        masked[204..212].copy_from_slice(&reply.bytes[204..212]);
        assert_eq!(reply.bytes, masked);
    }
    // The caller names a key that differs between boots.
    assert_eq!(
        status(&get(&mut owner, UID, "boot_count", false)),
        DB_UNSUPPORTED_OPERATION
    );
    assert_eq!(status(&get(&mut owner, UID, "never_written", false)), 0);
    let read = |store: &Store, name: &str| store.get(name).map(String::from_utf16_lossy);
    let global = Store::fresh_global();
    assert_eq!(read(&global, "device_provisioned").as_deref(), Some("1"));
    assert_eq!(
        read(&global, "clockwork_sysui_package").as_deref(),
        Some("")
    );
    assert_eq!(read(&global, "zen_duration"), None);
    assert!(!Store::fresh_secure().covers("android_id"));
    let wal = "sqlite_compatibility_wal_flags";
    assert!(owner.can_observe_global(UID, wal));
    assert!(owner.global.get(wal).is_none());
    let reply = get(&mut owner, UID, wal, true);
    assert_eq!(status(&reply), 0);
    assert!(reply.file.is_some());
    assert!(owner.can_observe_global(UID, "animator_duration_scale"));
    assert!(!owner.can_observe_global(UID, "boot_count"));
    assert!(owner.global.get("animator_duration_scale").is_none());
    assert_eq!(owner.animator_duration_scale().unwrap(), 1.0);
    assert_eq!(
        status(&get(&mut owner, UID, "animator_duration_scale", false)),
        0
    );
    let binding = owner
        .binding_settings(
            &Store::fresh_secure(),
            &Store::fresh_system(),
            &Store::default(),
            &core_settings::image_defaults(),
        )
        .unwrap();
    assert_eq!(binding, core_settings::captured_binding());
}

#[test]
fn generation_indices_follow_the_registry() {
    let mut authority = authority(&[("set", Some("1")), ("null", None)], true);
    let index = |reply: Parcel| reply_entries(&reply.bytes)[GENERATION_INDEX];
    assert_eq!(index(get(&mut authority, UID, "set", true)), 0);
    // Unset keys r1 does not declare share one index; declared ones do not.
    assert_eq!(index(get(&mut authority, UID, "unknown_a", true)), 1);
    assert_eq!(index(get(&mut authority, UID, "null", true)), 1);
    assert_eq!(
        index(get(
            &mut authority,
            UID,
            "render_shadows_in_compositor",
            true
        )),
        2
    );
    assert_eq!(index(get(&mut authority, UID, "set", true)), 0);
    let entries = reply_entries(&get(&mut authority, UID, "set", true).bytes);
    assert_eq!(entries[GENERATION], 1);
    assert_eq!(entries[VALUE], -2);
}

#[test]
fn untracked_and_untrackable_reads_carry_only_the_value() {
    let mut authority = authority(&[("set", Some("1"))], true);
    let reply = get(&mut authority, UID, "set", false);
    assert!(reply.offsets.is_empty() && reply.file.is_none());
    assert_eq!(
        reply_entries(&reply.bytes).into_keys().collect::<Vec<_>>(),
        [VALUE]
    );
    // NULL_SETTING_BUNDLE.
    let null = get(&mut authority, UID, "absent", false);
    assert_eq!(
        reply_entries(&null.bytes),
        BTreeMap::from([(VALUE.into(), -1)])
    );
    let mut without_region = self::authority(&[], false);
    let reply = get(&mut without_region, UID, "absent", true);
    assert!(reply.region.is_none());
    assert_eq!(
        reply_entries(&reply.bytes),
        BTreeMap::from([(VALUE.into(), -1)])
    );
}

#[test]
fn readability_follows_enforce_setting_readable() {
    let hidden = "adb_disconnect_sessions_on_revoke";
    let mut authority = authority(&[], true);
    assert_eq!(
        status(&get(&mut authority, UID, hidden, false)),
        EX_SECURITY
    );
    // A key r1 does not declare stays readable.
    assert_eq!(status(&get(&mut authority, UID, "not_declared", false)), 0);
    // Below the first application uid nothing is checked.
    assert_eq!(status(&get(&mut authority, 1000, hidden, false)), 0);
    for exempt in [
        Caller {
            target_sdk: 35,
            test_only: true,
            privileged: false,
        },
        Caller {
            target_sdk: 35,
            test_only: false,
            privileged: true,
        },
    ] {
        authority.callers = Box::new(move |_| Some(exempt));
        assert_eq!(status(&get(&mut authority, UID, hidden, false)), 0);
    }
    authority.callers = Box::new(|_| None);
    assert_eq!(
        status(&get(&mut authority, UID, "not_declared", false)),
        DB_UNSUPPORTED_OPERATION
    );
    authority.callers = Box::new(caller);
    assert_eq!(
        status(&get(&mut authority, UID, MULTI_SIM_DATA_CALL, false)),
        DB_UNSUPPORTED_OPERATION
    );
}

#[test]
fn what_cannot_be_answered_is_refused() {
    let mut authority = authority(&[], true);
    let mut answer = |code: u32, parcel: &[u8]| authority.answer(&call(code, UID, parcel, &[]));
    for method in [
        "GET_secure",
        "GET_system",
        "GET_config",
        "LIST_global",
    ] {
        let reply = answer(CALL, &request(AUTHORITY, method, "x", false));
        assert_eq!(status(&reply), DB_UNSUPPORTED_OPERATION, "{method}");
    }
    let reply = answer(CALL, &request("media", "GET_global", "x", false));
    assert_eq!(status(&reply), EX_SECURITY);
    let mut wrong = request(AUTHORITY, "GET_global", "x", false);
    wrong[16] ^= 1;
    assert_eq!(status(&answer(CALL, &wrong)), EX_SECURITY);
    let mut trailing = request(AUTHORITY, "GET_global", "x", false);
    trailing.extend([0; 4]);
    assert_eq!(status(&answer(CALL, &trailing)), DB_ILLEGAL_ARGUMENT);
    assert_eq!(status(&answer(1, &[])), DB_UNSUPPORTED_OPERATION);
    for open in [OPEN_FILE, OPEN_ASSET_FILE, OPEN_TYPED_ASSET_FILE] {
        assert_eq!(status(&answer(open, &[])), DB_FILE_NOT_FOUND);
    }
    assert_eq!(status(&answer(99, &[])), UNKNOWN_TRANSACTION);
    let other_user = request(AUTHORITY, "GET_global", "x", false);
    assert_eq!(
        status(&authority.answer(&call(CALL, PER_USER_RANGE + UID, &other_user, &[]))),
        DB_UNSUPPORTED_OPERATION
    );
}

#[test]
fn installed_settings_caller_is_bound_to_the_exact_uid_and_lazy_key_table() {
    let mut info = crate::android::activity::authority::captured_start()
        .bind
        .info;
    let owner = SettingsAuthority::for_application(table::store(&[]), &info).unwrap();
    let caller = (owner.callers)(UID).unwrap();
    assert_eq!(caller.target_sdk, info.target_sdk_version);
    assert_eq!(caller.test_only, info.is_test_only());
    assert!(!caller.privileged);
    assert!(
        owner
            .enforce_readable(UID + PER_USER_RANGE, Table::Global, "plain")
            .is_err()
    );
    assert!(
        owner
            .enforce_readable(UID + 1, Table::Global, "plain")
            .is_err()
    );
    assert!(owner.keys[0].get().is_none());
    assert!(owner.enforce_readable(UID, Table::Global, "plain").is_ok());
    assert!(owner.keys[0].get().is_some());
    for invalid in [-1, 1000, 20000, 99000, 100009] {
        info.uid = invalid;
        assert!(SettingsAuthority::for_application(table::store(&[]), &info).is_err());
    }
}

#[test]
fn only_an_authorized_tracked_read_acquires_the_region() {
    let mut owner = authority(&[], true);
    let allocated = |owner: &SettingsAuthority| owner.generations.as_ref().unwrap()[0].allocated();
    assert!(!allocated(&owner));
    assert_eq!(
        status(&get(
            &mut owner,
            UID,
            "adb_disconnect_sessions_on_revoke",
            true
        )),
        EX_SECURITY
    );
    assert_eq!(status(&get(&mut owner, UID, "plain", false)), 0);
    assert!(!allocated(&owner));
    let first = get(&mut owner, UID, "first", true);
    let second = get(&mut owner, UID, "second", true);
    assert!(allocated(&owner));
    let reader = first.file.as_ref().unwrap();
    assert!(std::sync::Arc::ptr_eq(
        reader,
        second.file.as_ref().unwrap()
    ));
    let exported = std::sync::Arc::downgrade(reader);
    drop(first);
    drop(second);
    assert!(exported.upgrade().is_some());
    drop(owner);
    assert!(exported.upgrade().is_none());
}

pub(crate) fn captured_provider() -> SettingsAuthority {
    authority(&[], true)
}

#[test]
fn config_reads_are_scoped_and_generation_is_optional() {
    let mut service = authority(&[], true);
    service.config = table::store(&[
        ("autofill/a", Some("🙂")),
        ("autofill/b", None),
        ("private/x", Some("hidden")),
        ("device_config_overrides/private:x", Some("hidden")),
        ("device_config_overrides/autofill:a", Some("one")),
    ]);
    let mut list = |uid, prefix: &str, track| {
        let mut w = Writer::default();
        w.interface(DESCRIPTOR)
            .i32(8)
            .i32(0)
            .string(AUTHORITY)
            .string("LIST_config")
            .i32(-1);
        let units = prefix.encode_utf16().collect::<Vec<_>>();
        let mut args = vec![("_prefix", Reply::String(Some(&units)))];
        if track {
            args.push((TRACK_GENERATION, Reply::String(None)));
        }
        bundle::write(&mut w, args);
        service.answer(&call(CALL, uid, &w.bytes, &[]))
    };
    for prefix in ["", "/", "private/", "autofill", "autofill/a"] {
        assert_ne!(status(&list(UID, prefix, true)), 0);
    }
    assert_ne!(status(&list(UID + 1, "autofill/", true)), 0);
    for (prefix, expected) in [
        (
            "autofill/",
            vec![("autofill/a", Some("🙂")), ("autofill/b", None)],
        ),
        (
            OVERRIDES,
            vec![("device_config_overrides/autofill:a", Some("one"))],
        ),
        ("runtime/", vec![]),
    ] {
        let reply = list(UID, prefix, false);
        assert!(reply.file.is_none());
        let mut r = Reader::new(&reply.bytes);
        assert_eq!(r.i32().unwrap(), 0);
        r.take(8).unwrap();
        assert_eq!(r.i32().unwrap(), 1);
        assert_eq!(r.string().unwrap(), VALUE);
        assert_eq!(r.i32().unwrap(), 2);
        let len = r.i32().unwrap() as usize;
        let mut map = Reader::new(r.take(len).unwrap());
        assert!(r.is_empty());
        assert_eq!(map.i32().unwrap(), expected.len() as i32);
        for (key, value) in expected {
            assert_eq!(map.i32().unwrap(), 0);
            assert_eq!(map.string().unwrap(), key);
            assert_eq!(map.i32().unwrap(), if value.is_some() { 0 } else { -1 });
            if let Some(text) = value {
                assert_eq!(map.string().unwrap(), text);
            }
        }
        assert!(map.is_empty());
    }
    let first = list(UID, "autofill/", true);
    let second = list(UID, OVERRIDES, true);
    assert!(
        first.file.is_some()
            && matches!((first.region,second.region),(Some(SharedRegion::Settings(a)),Some(SharedRegion::Settings(b))) if a==b)
    );
    assert_ne!(
        reply_entries(&first.bytes)[GENERATION_INDEX],
        reply_entries(&second.bytes)[GENERATION_INDEX]
    );
}

#[test]
fn the_device_identity_lasts_as_long_as_the_data() {
    let read = |volume: [u8; 16], package: &str| {
        let mut owner = authority(&[], false);
        owner.secure = table::store(&[]);
        owner.identify(&volume, package);
        let parcel = request(AUTHORITY, "GET_secure", ANDROID_ID, false);
        let reply = owner.answer(&call(CALL, UID, &parcel, &[]));
        assert_eq!(status(&reply), 0);
        String::from_utf16(owner.secure.get(ANDROID_ID).unwrap()).unwrap()
    };
    let first = read([7; 16], "one.app");
    assert_eq!(first.len(), 16);
    assert!(
        first
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    );
    assert_eq!(read([7; 16], "one.app"), first);
    assert_ne!(read([8; 16], "one.app"), first);
    assert_ne!(read([7; 16], "other.app"), first);
}
