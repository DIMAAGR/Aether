use super::*;

fn item(w: &mut Writer, name: &str) {
    string8(w, name);
    string8(w, "pkg");
    for n in [0, 1, -1, 0, 0, -1, 0, -1, 0] {
        w.i32(n);
    }
}

// Minimal single-APK Android 15 reply, with no optional payloads.
fn activity(uid: i32, enabled: i32, exported: i32, aware: i32) -> Vec<u8> {
    let mut w = Writer::default();
    w.i32(0).i32(1);
    item(&mut w, "Class");
    w.i32(0);
    item(&mut w, "App");
    for n in [-1; 4]
        .into_iter()
        .chain([0; 8])
        .chain([-1; 11])
        .chain([0])
        .chain([-1; 12])
    {
        w.i32(n);
    }
    w.i32(uid).i32(28).i32(35).i64(1).i32(1);
    for n in [0, 0, -1, -1]
        .into_iter()
        .chain([0; 8])
        .chain([-1, -1, 35, -1, -1, 0, 0, 0, 0, -1, 0, 0, 0, -1])
    {
        w.i32(n);
    }
    w.i64(0).i32(0).i32(0).i32(0).i32(-1);
    w.i32(-1)
        .i32(-1)
        .i32(-1)
        .i32(0)
        .i32(enabled)
        .i32(exported)
        .i32(aware);
    for n in [0; 3]
        .into_iter()
        .chain([-1; 4])
        .chain([0; 6])
        .chain([-1, 0, 0, 0, 0, 0, -1, 0, 0, 0, 0, 0, -1, -1, 0])
    {
        w.i32(n);
    }
    w.bytes
}

#[test]
fn only_complete_signed_profile_is_decodable() {
    let mut data = activity(10009, 1, 1, 0);
    info::check(&data, "pkg", 1, "Class").unwrap();
    for length in 0..data.len() {
        assert!(info::check(&data[..length], "pkg", 1, "Class").is_err());
    }
    assert!(info::check(&data, "pkg", 1, "Other").is_err());
    assert!(info::check(&data, "other", 1, "Class").is_err());
    for bad in [
        activity(10009, 0, 1, 0),
        activity(10009, 1, 0, 0),
        activity(10009, 1, 1, 1),
    ] {
        assert!(info::check(&bad, "pkg", 1, "Class").is_err());
    }
    assert!(info::check(&data, "pkg", 2, "Class").is_err());
    // An alias names its target after theme, launch modes and two strings.
    let end = data.len() - 23 * 4;
    for (target, admitted) in [("pkg.Real", true), ("pkg/Real", false)] {
        let mut alias = Writer::default();
        string8(&mut alias, target);
        let mut bytes = data.clone();
        bytes.splice(end..end + 4, alias.bytes);
        assert_eq!(info::check(&bytes, "pkg", 1, "Class").is_ok(), admitted);
    }
    data.extend([0; 4]);
    assert!(info::check(&data, "pkg", 1, "Class").is_err());
    data.truncate(data.len() - 4);
    data[8..12].copy_from_slice(&i32::MAX.to_le_bytes());
    assert!(info::check(&data, "pkg", 1, "Class").is_err());
}

fn exercise(mut signals: &[u8], deny: Option<usize>, count: usize, ok: bool) {
    let mut calls = vec![];
    let result = launch(
        "pkg",
        1,
        "Class",
        &[42; 32],
        &mut signals,
        |code, request| {
            let fail = deny == Some(calls.len());
            calls.push(code);
            if code == 11 {
                let flags = if calls.len() == 2 { 0xc0000_i64 } else { 0 };
                assert!(
                    request
                        .bytes
                        .ends_with(&[flags.to_le_bytes().as_slice(), &[0; 4]].concat())
                );
                return Ok(activity(if fail { 10010 } else { 10009 }, 1, 1, 0));
            }
            if code == 169 {
                assert!(
                    request
                        .bytes
                        .ends_with(&[&[42u8; 32][..], &1i32.to_le_bytes()].concat())
                );
            }
            let mut w = Writer::default();
            w.i32(0).i32(i32::from((code != 140) != fail));
            Ok(w.bytes)
        },
    );
    assert_eq!(calls, &[169, 11, 114, 11, 169, 140][..count]);
    assert_eq!(result.is_ok(), ok);
}

#[test]
fn requires_both_authorizations_and_rechecks_before_dispatch() {
    exercise(&[1, 3], None, 6, true);
    for i in 0..6 {
        exercise(&[1, 3], Some(i), i + 1, false);
    }
    for signals in [&[][..], &[3], &[2]] {
        exercise(signals, None, 2, false);
    }
    for signals in [&[1][..], &[1, 1]] {
        exercise(signals, None, 5, false);
    }
    assert!(scalar(&[0; 12], 0).is_err());
    assert!(scalar(&[1, 0, 0, 0, 1, 0, 0, 0], 1).is_err());
    assert!(info::check(&[0; 8], "pkg", 1, "Class").is_err());
}

#[test]
fn requires_published_remote_service_and_exact_descriptor() {
    let mut w = Writer::default();
    w.i32(0);
    w.null_binder();
    assert_eq!(
        HostService::service_handle(&Parcel::new(w.bytes, vec![]))
            .unwrap_err()
            .kind(),
        ErrorKind::NotFound
    );
    for (status, handle, listed, extra) in [
        (0, 0, true, false),
        (-1, 1, true, false),
        (0, 1, false, false),
        (0, 1, true, true),
        (0, 1, true, false),
    ] {
        let mut w = Writer::default();
        let mut offsets = vec![];
        w.i32(status).handle(&mut offsets, handle);
        if !listed {
            offsets.clear();
        }
        if extra {
            w.i32(0);
        }
        let result = HostService::service_handle(&Parcel::new(w.bytes, offsets));
        assert_eq!(
            result.ok(),
            (status == 0 && handle != 0 && listed && !extra).then_some(handle)
        );
    }
    let mut w = Writer::default();
    w.string(PM);
    descriptor(&w.bytes, PM).unwrap();
    assert!(descriptor(&w.bytes, AM).is_err());
    w.i32(0);
    assert!(descriptor(&w.bytes, PM).is_err());
}
