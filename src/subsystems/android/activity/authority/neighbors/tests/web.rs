//! The two services of a WebView (AET-226).
use super::*;
use crate::android::{
    facades::{WEB_PAGES_NODE, WEB_UPDATE_NODE},
    web::{self, Pages},
};
use std::{io::Read, os::unix::net::UnixStream};

const UPDATE: &str = "android.webkit.IWebViewUpdateService";

fn call(
    owner: &mut ActivityAuthority<'_, Recorder>,
    node: u64,
    code: u32,
    body: impl FnOnce(&mut Writer, &mut Vec<u64>),
) -> Vec<u8> {
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    body(&mut w, &mut objects);
    let call = Call {
        node,
        code,
        uid: owner.start.uid,
        pid: owner.start.pid,
        security_context: b"",
        parcel: &w.bytes,
        objects: &objects,
    };
    owner.web_call(&call).unwrap().bytes.clone()
}

#[test]
fn a_device_without_a_webview_says_so() {
    let recorder = Recorder::default();
    let mut owner = session(&recorder, World::default());
    let answer = call(&mut owner, WEB_UPDATE_NODE, 2, |w, _| {
        w.interface(UPDATE);
    });
    let words = |list: &[i32]| {
        list.iter()
            .flat_map(|n| n.to_le_bytes())
            .collect::<Vec<_>>()
    };
    // No package, and LIBLOAD_FAILED_LISTING_WEBVIEW_PACKAGES.
    assert_eq!(answer, words(&[0, 1, 0, 4]));
    let feature = |owner: &mut ActivityAuthority<'_, Recorder>, name: &str| {
        let mut w = Writer::default();
        w.interface(crate::android::package::authority::DESCRIPTOR);
        w.string(name).i32(0);
        let call = Call {
            node: NODE,
            code: 104,
            uid: owner.start.uid,
            pid: owner.start.pid,
            security_context: b"",
            parcel: &w.bytes,
            objects: &[],
        };
        owner.has_web_feature(&call)
    };
    assert!(!feature(&mut owner, "android.software.webview"));
    let refused = call(&mut owner, WEB_PAGES_NODE, web::ATTACH, |w, objects| {
        w.interface(web::DESCRIPTOR).handle(objects, 70);
    });
    assert_ne!(refused[..4], [0; 4]);
    assert!(recorder.watched.borrow().is_empty());

    let mut owner = session(
        &recorder,
        World {
            web: true,
            ..Default::default()
        },
    );
    assert!(feature(&mut owner, "android.software.webview"));
    assert!(!feature(&mut owner, "android.hardware.nfc"));
}

#[test]
fn only_the_app_speaks_to_its_pages_and_the_end_is_told() {
    let recorder = Recorder::default();
    let mut owner = session(&recorder, World::default());
    let (own, mut window) = UnixStream::pair().unwrap();
    owner.start.pages = Some(Pages::new(own));
    let attached = call(&mut owner, WEB_PAGES_NODE, web::ATTACH, |w, objects| {
        w.interface(web::DESCRIPTOR).handle(objects, 70);
    });
    assert_eq!(attached, [0; 4]);
    assert_eq!(*recorder.watched.borrow(), [70]);
    // A second one does not take the pages of the first.
    let second = call(&mut owner, WEB_PAGES_NODE, web::ATTACH, |w, objects| {
        w.interface(web::DESCRIPTOR).handle(objects, 71);
    });
    assert_ne!(second[..4], [0; 4]);
    assert_eq!(*recorder.watched.borrow(), [70]);
    let mut hello = [0; 38];
    window.read_exact(&mut hello).unwrap();
    assert!(hello.ends_with(b"\"internet\":false}") || hello.ends_with(b"\"internet\":true}"));

    // Someone else, with a kind that an app may say.
    let mut w = Writer::default();
    (w.interface(web::DESCRIPTOR).i32(4).i32(1).i32(0).i32(0)).string("{}");
    let mut stranger = Call {
        node: WEB_PAGES_NODE,
        code: web::SEND,
        uid: OTHER_UID,
        pid: 0,
        security_context: b"u:r:shell:s0\0",
        parcel: &w.bytes,
        objects: &[],
    };
    assert!(owner.web_message(&stranger));
    stranger.uid = owner.start.uid;
    assert!(owner.web_message(&stranger));
    window.set_nonblocking(true).unwrap();
    assert!(window.read(&mut hello).is_err());
    assert!(owner.start.pages.is_some());

    drop(window);
    owner.attend_pages();
    assert_eq!(recorder.codes(), [(70, web::RECEIVE)]);
    assert!(recorder.watched.borrow().is_empty());
    assert!(owner.start.pages.is_none());
}
