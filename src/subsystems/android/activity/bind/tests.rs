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
    for expected in [-1, -1, 0, 1] {
        assert_eq!(word(&mut r), expected);
    }
    let mut ahead = Reader::new(&bytes[r.position() as usize..]);
    let providers = if word(&mut ahead) == -1 {
        r.take(4).unwrap();
        Vec::new()
    } else {
        ProviderInfo::read_list(&mut r).unwrap()
    };
    for expected in [0, 0, 0] {
        assert_eq!(word(&mut r), expected);
    }
    let mut null = Writer::default();
    null.null_binder();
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
            (name, Binder::Handle(i as u32 + 1))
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
                Value::String(value) => CoreSetting::String(value.encode_utf16().collect()),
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
        providers,
        process_name: package_name.clone(),
        package_name,
        info,
        config,
        compat,
        services,
        core_settings,
        changes: CompatChanges {
            disabled: disabled_compat_changes,
            loggable: loggable_compat_changes,
        },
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
    let (bytes, offsets) = bind.write(true).unwrap();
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
    let original = bind.write(true).unwrap();
    bind.services.reverse();
    bind.core_settings.reverse();
    assert_eq!(bind.write(true).unwrap(), original);
}

#[test]
fn only_legacy_non_instant_apps_need_a_serial() {
    let requests = captured(DESCRIPTOR, BIND_APPLICATION);
    let mut bind = read(&requests[0].0);
    bind.info.target_sdk_version = 28;
    let (bytes, _) = bind.write(true).unwrap();
    assert_eq!(read(&bytes).info.target_sdk_version, 28);
    bind.info.target_sdk_version = 27;
    assert_eq!(
        bind.write(true).unwrap_err().kind(),
        std::io::ErrorKind::Unsupported
    );
    bind.info.private_flags |= 1 << 7; // r1 ApplicationInfo.PRIVATE_FLAG_INSTANT
    let (bytes, _) = bind.write(true).unwrap();
    assert_eq!(read(&bytes).info.target_sdk_version, 27);
}

#[test]
fn only_visible_common_handles_enter_the_bind_cache() {
    let requests = captured(DESCRIPTOR, BIND_APPLICATION);
    let mut bind = read(&requests[0].0);
    assert_eq!(
        COMMON
            .iter()
            .copied()
            .filter(|name| !bind.services.iter().any(|(key, _)| key == name))
            .collect::<Vec<_>>(),
        ["vibrator"]
    );
    bind.services = vec![
        ("vibrator_manager".into(), Binder::Handle(51)),
        ("jobscheduler".into(), Binder::Handle(23)),
    ];
    assert_eq!(
        bind.common_services().unwrap(),
        [("jobscheduler", Binder::Handle(23))]
    );
    bind.services
        .push(("jobscheduler".into(), Binder::Handle(24)));
    assert!(bind.parcel(None).is_err());
    bind.services = vec![("package".into(), Binder::Handle(0))];
    assert!(bind.parcel(None).is_err());
    for object in [Binder::Null, Binder::Local(0)] {
        bind.services = vec![("display".into(), object)];
        assert!(bind.parcel(None).is_err());
    }
    bind.services = vec![("display".into(), Binder::Local(11))];
    let parcel = bind.parcel(None).unwrap();
    let [offset] = parcel.offsets[..] else {
        panic!("one service")
    };
    let mut reader = Reader::with_objects(&parcel.bytes[offset as usize..], &[0]);
    assert_eq!(reader.binder().unwrap(), Binder::Local(11));
    bind.services.clear();
    assert!(bind.common_services().unwrap().is_empty());
    let parcel = bind.parcel(None).unwrap();
    assert!(parcel.region.is_none() && parcel.file.is_none());
    assert_eq!(parcel.file_offset().unwrap(), None);
    // Presence marker immediately precedes the two boot clocks.
    let tail = parcel.bytes.len() - 20;
    assert_eq!(&parcel.bytes[tail..tail + 4], &[0; 4]);
}

#[test]
fn fonts_require_a_bounded_readonly_view() {
    let requests = captured(DESCRIPTOR, BIND_APPLICATION);
    let bind = read(&requests[0].0);
    let (writer, reader) = crate::platforms::memory::file::shared_memory(16384, true).unwrap();
    assert!(bind.parcel(Some(&(Arc::new(writer), 4096))).is_err());
    let reader = Arc::new(reader.unwrap());
    for size in [0, 16385, u64::MAX] {
        assert!(bind.parcel(Some(&(reader.clone(), size))).is_err());
    }
    let parcel = bind.parcel(Some(&(reader.clone(), 4096))).unwrap();
    assert!(parcel.file_offset().unwrap().is_some());
    assert!(matches!(parcel.region, Some(SharedRegion::Fonts(4096))));
    assert!(Arc::ptr_eq(parcel.file.as_ref().unwrap(), &reader));
}

#[test]
fn the_settings_authority_rebuilds_the_initial_bundle() {
    let requests = captured(DESCRIPTOR, BIND_APPLICATION);
    let (request, offsets) = &requests[0];
    let mut bind = read(request);
    bind.core_settings = crate::android::settings::core_settings::captured_profile();
    assert_eq!(bind.core_settings.len(), 20);
    let (bytes, objects) = bind.write(true).unwrap();
    assert_eq!(&objects, offsets);
    assert_eq!(masked(&bytes, &objects), masked(request, offsets));

    let key = "time_12_24".to_owned();
    let value = CoreSetting::String("24".encode_utf16().collect());
    bind.core_settings.push((key.clone(), value.clone()));
    let (bytes, _) = bind.write(true).unwrap();
    assert!(read(&bytes).core_settings.contains(&(key, value)));
}
