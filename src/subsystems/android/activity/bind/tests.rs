use super::*;
use crate::subsystems::android::{
    activity::tests::{captured, masked},
    binder::{bundle::Value, wire::Reader},
};

/// The reference request read back into the arguments that vary. Object
/// contents are skipped: they are pointers and handles of that run.
pub(in crate::subsystems::android::activity) fn read(bytes: &[u8]) -> BindApplication {
    let mut r = Reader::new(bytes);
    let word = |r: &mut Reader<'_>| r.i32().unwrap();
    r.interface(DESCRIPTOR).unwrap();
    let package_name = r.string().unwrap();
    assert_eq!(word(&mut r), 1);
    let info = ApplicationInfo::read_from(&mut r).unwrap();
    for expected in [-1, -1, 0, 1, -1, 0, 0, 0] {
        assert_eq!(word(&mut r), expected);
    }
    let mut null = Writer::default();
    null_binder(&mut null);
    for _ in 0..2 {
        assert_eq!(r.take(28).unwrap(), null.bytes);
    }
    for _ in 0..5 {
        assert_eq!(word(&mut r), 0);
    }
    assert_eq!(word(&mut r), 1);
    let config = Configuration::read(&mut r).unwrap();
    assert_eq!(word(&mut r), 1);
    let compat = CompatibilityInfo::read(&mut r).unwrap();
    let services = (0..word(&mut r))
        .map(|i| {
            assert_eq!(word(&mut r), VAL_STRING);
            let name = r.string().unwrap();
            assert_eq!(word(&mut r), VAL_IBINDER);
            r.take(28).unwrap();
            (name, i as u32 + 1)
        })
        .collect();
    assert_eq!(word(&mut r), 1);
    let core_settings = bundle::read(&mut r)
        .unwrap()
        .unwrap()
        .into_iter()
        .map(|(key, value)| {
            let value = match value {
                Value::Integer(value) => CoreSetting::Integer(value),
                Value::Float(value) => CoreSetting::Float(value),
                other => panic!("core setting {other:?}"),
            };
            (key, value)
        })
        .collect();
    assert_eq!(r.string().unwrap(), "unknown");
    assert_eq!([word(&mut r), word(&mut r)], [0, 0]);
    let longs = |r: &mut Reader<'_>| (0..word(r)).map(|_| r.i64().unwrap()).collect::<Vec<_>>();
    let disabled_compat_changes = longs(&mut r);
    let loggable_compat_changes = longs(&mut r);
    assert_eq!(word(&mut r), 1);
    r.take(24).unwrap();
    let start_elapsed_millis = r.i64().unwrap();
    let start_uptime_millis = r.i64().unwrap();
    assert!(r.is_empty());
    BindApplication {
        package_name,
        info,
        config,
        compat,
        services,
        core_settings,
        disabled_compat_changes,
        loggable_compat_changes,
        font_map: true,
        start_elapsed_millis,
        start_uptime_millis,
    }
}

#[test]
fn the_captured_bind_application_is_rewritten_byte_for_byte() {
    let requests = captured(DESCRIPTOR, BIND_APPLICATION);
    let [(request, objects)] = &requests[..] else {
        panic!("one bindApplication");
    };
    let bind = read(request);
    assert_eq!(bind.package_name, "dev.aether.probes.counter");
    assert_eq!(bind.services.len(), 20);
    assert_eq!(bind.config.locales, "en-US");
    let (bytes, offsets) = bind.write().unwrap();
    assert_eq!(&offsets, objects);
    assert_eq!(masked(&bytes, &offsets), masked(request, objects));
}

#[test]
fn services_and_settings_follow_the_array_map_order() {
    let requests = captured(DESCRIPTOR, BIND_APPLICATION);
    let [(request, _)] = &requests[..] else {
        panic!("one bindApplication");
    };
    let mut bind = read(request);
    let original = bind.write().unwrap();
    bind.services.reverse();
    bind.core_settings.reverse();
    assert_eq!(bind.write().unwrap(), original);
}

#[test]
fn only_legacy_non_instant_apps_need_a_serial() {
    let requests = captured(DESCRIPTOR, BIND_APPLICATION);
    let mut bind = read(&requests[0].0);
    bind.info.target_sdk_version = 28;
    let (bytes, _) = bind.write().unwrap();
    assert_eq!(read(&bytes).info.target_sdk_version, 28);
    bind.info.target_sdk_version = 27;
    assert_eq!(
        bind.write().unwrap_err().kind(),
        std::io::ErrorKind::Unsupported
    );
    bind.info.private_flags |= 1 << 7; // r1 ApplicationInfo.PRIVATE_FLAG_INSTANT
    let (bytes, _) = bind.write().unwrap();
    assert_eq!(read(&bytes).info.target_sdk_version, 27);
}
