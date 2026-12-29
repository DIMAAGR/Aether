//! r1 `Intent.writeToParcel` for launcher and provider queries:
//! action, type, identifier, flags, package, component and categories.
//! Only private Activity delivery may relay an opaque extras Bundle.
//! Source bounds, selectors and original intents are refused as unsupported
//! rather than skipped, and so are data URIs and clip data outside the paths
//! that decide what to do with them.

mod actions;
mod codec;

#[cfg(test)]
use codec::none;
use crate::subsystems::android::binder::{
    bundle,
    wire::{Reader, Writer},
};
use std::io::{self, ErrorKind};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Intent {
    pub(crate) action: Option<String>,
    pub(crate) mime_type: Option<String>,
    pub(crate) identifier: Option<String>,
    pub(crate) flags: i32,
    pub(crate) extended_flags: i32,
    pub(crate) package: Option<String>,
    /// `ComponentName`: package and class.
    pub(crate) component: Option<(String, String)>,
    /// `mCategories`, an `ArraySet`: written in `String.hashCode` order.
    pub(crate) categories: Vec<String>,
    pub(crate) content_user_hint: i32,
    pub(crate) extras: Option<bundle::PrivateExtras>,
    /// The data URI with its parcelled type, on the Activity paths only.
    pub(crate) uri: Option<(i32, String)>,
    /// `mClipData`, reduced to whether all of it is text. Never written.
    pub(crate) clip: Option<bool>,
}

/// What another application of the system would do with the intent.
#[derive(Debug, PartialEq)]
pub(crate) enum HostRequest {
    /// A text, content URIs of files, or both.
    Share(Option<String>, Vec<String>),
    /// `ACTION_OPEN_DOCUMENT` and the accepted types.
    Open(Vec<String>),
    Content(Vec<String>),
    /// `ACTION_CREATE_DOCUMENT`: the type and the suggested name.
    Create(String, String),
    /// `ACTION_VIEW` of a file: its content URI, its type and whether the user
    /// chooses the program, as `Intent.createChooser` asks.
    View(String, String, bool),
}

impl Intent {
    #[cfg(test)]
    pub(crate) fn read_private(reader: &mut Reader<'_>) -> io::Result<Self> {
        let mut intent = Self::read_fields(reader)?;
        intent.extras = bundle::PrivateExtras::read(reader)?;
        none(reader, 0)?;
        Ok(intent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_page_of_the_calling_app_opens_the_settings() {
        let own = |action: &str, data: Option<&str>, extra: Option<&str>| {
            let intent = Intent {
                action: Some(format!("android.settings.{action}")),
                extras: extra.map(|package| {
                    let key = "android.provider.extra.APP_PACKAGE";
                    let mut w = Writer::default();
                    w.i32(1).string(key).i32(0).string(package);
                    let mut whole = Writer::default();
                    whole.i32(w.bytes.len() as i32).i32(0x4c44_4e42);
                    whole.bytes.extend(w.bytes);
                    bundle::PrivateExtras::read(&mut Reader::new(&whole.bytes))
                        .unwrap()
                        .unwrap()
                }),
                ..Default::default()
            };
            intent.asks_own_settings(data, "dev.app")
        };
        let details = "APPLICATION_DETAILS_SETTINGS";
        assert!(own(details, Some("package:dev.app"), None));
        assert!(own("APP_NOTIFICATION_SETTINGS", None, Some("dev.app")));
        let alarms = "REQUEST_SCHEDULE_EXACT_ALARM";
        assert!(own(alarms, Some("package:dev.app"), None));
        assert!(own(alarms, None, None));
        let (files, screen) = (
            "MANAGE_ALL_FILES_ACCESS_PERMISSION",
            "MANAGE_APP_USE_FULL_SCREEN_INTENT",
        );
        assert!(own(files, None, None));
        assert!(own(screen, Some("package:dev.app"), None));
        for (action, data, extra) in [
            (details, Some("package:dev.other"), None),
            (details, Some("dev.app"), None),
            (details, None, None),
            (alarms, Some("package:dev.other"), None),
            (files, Some("package:dev.other"), None),
            (screen, Some("package:dev.other"), None),
            (screen, None, None),
            ("APP_NOTIFICATION_SETTINGS", None, Some("dev.other")),
            ("APP_NOTIFICATION_SETTINGS", None, None),
            ("WIFI_SETTINGS", Some("package:dev.app"), None),
        ] {
            assert!(!own(action, data, extra), "{action} {data:?} {extra:?}");
        }
    }

    #[test]
    fn private_extras_preserve_the_bundle_only_on_the_relay_path() {
        let mut w = Writer::default();
        Intent::default().write(&mut w);
        w.bytes.truncate(w.bytes.len() - 8);
        let start = w.bytes.len();
        // One VAL_LIST containing an integer. Keep the parcelled form even
        // for types the settings provider does not decode.
        w.i32(32)
            .i32(0x4c444e42)
            .i32(1)
            .string("a")
            .i32(11)
            .i32(12)
            .i32(1)
            .i32(1)
            .i32(42)
            .i32(0);
        let intent = Intent::read_private(&mut Reader::new(&w.bytes)).unwrap();
        assert!(Intent::read(&mut Reader::new(&w.bytes)).is_err());
        let mut out = Writer::default();
        intent.write(&mut out);
        assert_eq!(out.bytes, w.bytes);
        for (at, value) in [(0, 31_i32), (0, 36), (4, 0), (8, 100), (40, 1)] {
            let mut bad = w.bytes.clone();
            bad[start + at..start + at + 4].copy_from_slice(&value.to_le_bytes());
            assert!(Intent::read_private(&mut Reader::new(&bad)).is_err());
        }
        w.bytes.truncate(start);
        w.i32(0).i32(0);
        let empty = Intent::read_private(&mut Reader::new(&w.bytes)).unwrap();
        assert!(empty.extras.is_some());
        assert!(Intent::read(&mut Reader::new(&w.bytes)).is_err());
    }

    #[test]
    fn view_data_never_reaches_private_delivery_or_query_as_an_empty_intent() {
        let mut writer = Writer::default();
        writer.string8(Some("android.intent.action.VIEW"));
        writer.i32(1);
        for read in [Intent::read, Intent::read_private] {
            let error = read(&mut Reader::new(&writer.bytes)).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Unsupported);
        }
    }

    #[test]
    fn the_launcher_profile_never_silently_discards_uri_grant_inputs() {
        // r1 Intent.writeToParcel with no variable-length fields. Even with
        // FLAG_GRANT_READ_URI_PERMISSION, an empty intent has nothing to grant.
        let intent = Intent {
            flags: 1,
            ..Default::default()
        };
        let mut writer = Writer::default();
        intent.write(&mut writer);
        assert_eq!(
            Intent::read(&mut Reader::new(&writer.bytes)).unwrap(),
            intent
        );
        // Data URI type, ClipData presence, extras length (including EXTRA_STREAM).
        for (word, value) in [(1, 1_i32), (11, 1), (13, 4)] {
            let mut bytes = writer.bytes.clone();
            bytes[word * 4..word * 4 + 4].copy_from_slice(&value.to_le_bytes());
            assert_eq!(
                Intent::read(&mut Reader::new(&bytes)).unwrap_err().kind(),
                ErrorKind::Unsupported
            );
        }
    }

    #[test]
    fn only_a_granted_file_that_is_shown_goes_to_a_program_of_the_mac() {
        let view = |kind: &str| Intent {
            action: Some("android.intent.action.VIEW".into()),
            uri: Some((1, "content://app.files/a".into())),
            mime_type: Some(kind.into()),
            flags: 0x1000_0001,
            ..Default::default()
        };
        for kind in [
            "image/jpeg",
            "video/*",
            "audio/mpeg",
            "application/pdf",
            "text/plain",
        ] {
            let expected = HostRequest::View("content://app.files/a".into(), kind.into(), false);
            assert_eq!(view(kind).host_request(), Some(expected));
        }
        for kind in [
            "image/svg+xml",
            "text/html",
            "text/x-shellscript",
            "application/zip",
            "application/vnd.android.package-archive",
            "*/*",
        ] {
            assert_eq!(view(kind).host_request(), None, "{kind}");
        }
        for change in [
            (|i| i.flags = 2) as fn(&mut Intent),
            |i| i.mime_type = None,
            |i| i.package = Some("other".into()),
            |i| i.categories = vec!["android.intent.category.BROWSABLE".into()],
            |i| i.action = Some("android.intent.action.EDIT".into()),
            |i| i.uri = Some((1, "file:///etc/passwd".into())),
        ] {
            let mut intent = view("image/png");
            change(&mut intent);
            assert_eq!(intent.host_request(), None);
        }
    }

    #[test]
    fn install_apk_uri_accepts_only_granted_content_apk_intents() {
        const APK: &str = "application/vnd.android.package-archive";
        let base = |action: &str, uri: &str, flags: i32| Intent {
            action: Some(action.into()),
            uri: Some((1, uri.into())),
            flags,
            ..Default::default()
        };
        let uri = "content://org.example.store.provider/apks/sample.apk";
        assert_eq!(
            base("android.intent.action.INSTALL_PACKAGE", uri, 1).install_apk_uri(None),
            Some(uri)
        );
        assert_eq!(
            base("android.intent.action.INSTALL_PACKAGE", uri, 1).install_apk_uri(Some(APK)),
            Some(uri)
        );
        assert_eq!(
            base("android.intent.action.VIEW", uri, 0x1000_0001).install_apk_uri(Some(APK)),
            Some(uri)
        );
        // Negative controls: no VIEW without APK MIME, no file://, no missing grant flag, no wrong MIME, no explicit target.
        assert_eq!(
            base("android.intent.action.VIEW", uri, 1).install_apk_uri(None),
            None
        );
        assert_eq!(
            base("android.intent.action.INSTALL_PACKAGE", uri, 1)
                .install_apk_uri(Some("application/zip")),
            None
        );
        assert_eq!(
            base("android.intent.action.INSTALL_PACKAGE", "file:///tmp/a.apk", 1)
                .install_apk_uri(Some(APK)),
            None
        );
        assert_eq!(
            base("android.intent.action.INSTALL_PACKAGE", uri, 0).install_apk_uri(Some(APK)),
            None
        );
        let mut explicit = base("android.intent.action.INSTALL_PACKAGE", uri, 1);
        explicit.package = Some("com.other".into());
        assert_eq!(explicit.install_apk_uri(Some(APK)), None);
        let mut bad_cat = base("android.intent.action.VIEW", uri, 1);
        bad_cat.categories = vec!["android.intent.category.BROWSABLE".into()];
        assert_eq!(bad_cat.install_apk_uri(Some(APK)), None);
    }

    #[test]
    fn only_plain_operations_of_the_system_become_host_requests() {
        const SEND: &str = "android.intent.action.SEND";
        const TEXT: &str = "android.intent.extra.TEXT";
        // Bundle values: a String, a CharSequence and a Parcelable.
        let bundle = |entries: &[(&str, i32, &[u8])]| {
            let mut body = Writer::default();
            body.i32(entries.len() as i32);
            for (key, kind, value) in entries {
                body.string(key).i32(*kind).bytes.extend_from_slice(value);
            }
            let mut w = Writer::default();
            w.i32(body.bytes.len() as i32).i32(0x4c44_4e42);
            w.bytes.extend_from_slice(&body.bytes);
            bundle::PrivateExtras::read(&mut Reader::new(&w.bytes))
                .unwrap()
                .unwrap()
        };
        let plain = |text: &str| {
            let mut w = Writer::default();
            w.i32(1).string8(Some(text));
            w.bytes
        };
        let string = |text: &str| {
            let mut w = Writer::default();
            w.string(text);
            w.bytes
        };
        let send = |entries: &[(&str, i32, &[u8])]| Intent {
            action: Some(SEND.into()),
            mime_type: Some("text/plain".into()),
            content_user_hint: -2,
            extras: Some(bundle(entries)),
            ..Default::default()
        };
        let shared = Some(HostRequest::Share(Some("olá".into()), Vec::new()));
        let intent = send(&[(TEXT, 10, &plain("olá"))]);
        assert_eq!(intent.host_request(), shared);
        assert_eq!(send(&[(TEXT, 0, &string("olá"))]).host_request(), shared);
        // The chooser carries the intent as a length-prefixed Parcelable, and
        // the framework copies its text into the clip.
        let nested = |clip: &[i32]| {
            let mut w = Writer::default();
            w.string("android.content.Intent");
            let mut inner = Writer::default();
            intent.write(&mut inner);
            let mut body = Writer::default();
            intent.extras.as_ref().unwrap().write(&mut body);
            // clipData, content user hint, extras and original intent.
            let at = inner.bytes.len() - body.bytes.len() - 12;
            w.bytes.extend_from_slice(&inner.bytes[..at]);
            for word in clip {
                w.i32(*word);
            }
            w.bytes.extend_from_slice(&inner.bytes[at + 4..]);
            let mut value = Writer::default();
            value.i32(w.bytes.len() as i32);
            value.bytes.extend_from_slice(&w.bytes);
            Intent {
                action: Some("android.intent.action.CHOOSER".into()),
                extras: Some(bundle(&[("android.intent.extra.INTENT", 4, &value.bytes)])),
                ..Default::default()
            }
        };
        assert_eq!(nested(&[0]).host_request(), shared);
        // The app offers its own screens too, one array of intents.
        let mut offered = nested(&[0]);
        let (count, rest) = (2i32.to_le_bytes(), offered.extras.take().unwrap());
        let mut body = Writer::default();
        rest.write(&mut body);
        let with = |kind: i32, length: i32| {
            let mut added = Writer::default();
            added.string("android.intent.extra.INITIAL_INTENTS").i32(kind).i32(length).i32(0);
            let mut w = Writer::default();
            w.i32((body.bytes.len() - 8 + added.bytes.len()) as i32);
            w.bytes.extend_from_slice(&body.bytes[4..8]);
            w.bytes.extend_from_slice(&count);
            w.bytes.extend_from_slice(&body.bytes[12..]);
            w.bytes.extend_from_slice(&added.bytes);
            bundle::PrivateExtras::read(&mut Reader::new(&w.bytes)).unwrap()
        };
        offered.extras = with(16, 4);
        assert_eq!(offered.host_request(), shared);
        // A kind without a known length, and a length that is a lie.
        for (kind, length) in [(99, 4), (16, 8), (16, -1)] {
            offered.extras = with(kind, length);
            assert_eq!(offered.host_request(), None);
        }
        // No label, types or extras. One item, whose text is null.
        let clip = |uri: &[i32]| {
            let mut words = vec![1, 1, -1, 0, -1, 0, 0, 0, 0, -1, 0, 1, 1, -1, -1, 0, 0];
            words.extend_from_slice(uri);
            words.extend_from_slice(&[0, 0]);
            words
        };
        assert_eq!(nested(&clip(&[0])).host_request(), shared);
        assert_eq!(nested(&clip(&[1, 1, -1])).host_request(), None);
        // A target, a file, an empty text and another operation.
        let mut targeted = send(&[(TEXT, 10, &plain("olá"))]);
        targeted.package = Some("other".into());
        assert_eq!(targeted.host_request(), None);
        let stream = send(&[
            (TEXT, 10, &plain("olá")),
            ("android.intent.extra.STREAM", -1, &[]),
        ]);
        assert_eq!(stream.host_request(), None);
        assert_eq!(send(&[(TEXT, 10, &plain(""))]).host_request(), None);
        // Files that the sender grants, one or many, with or without a text.
        const STREAM: &str = "android.intent.extra.STREAM";
        let sized = |body: &[u8]| {
            let mut w = Writer::default();
            w.i32(body.len() as i32).bytes.extend_from_slice(body);
            w.bytes
        };
        let uri = |uri: &str| {
            let mut w = Writer::default();
            w.string("android.net.Uri$StringUri").i32(1);
            w.string8(Some(uri));
            w.bytes
        };
        let many = |uris: &[&str], kind: i32| {
            let mut w = Writer::default();
            w.i32(uris.len() as i32);
            for one in uris {
                w.i32(kind).bytes.extend_from_slice(&sized(&uri(one)));
            }
            sized(&w.bytes)
        };
        let files = |action: &str, entries: &[(&str, i32, &[u8])], flags| Intent {
            action: Some(action.into()),
            mime_type: Some("application/json".into()),
            clip: Some(false),
            flags,
            ..send(entries)
        };
        const MULTIPLE: &str = "android.intent.action.SEND_MULTIPLE";
        let (a, b) = ("content://app.files/a.json", "content://app.files/b.json");
        let one = sized(&uri(a));
        assert_eq!(
            files(SEND, &[(STREAM, 4, &one)], 1).host_request(),
            Some(HostRequest::Share(None, vec![a.into()]))
        );
        assert_eq!(
            files(
                MULTIPLE,
                &[(TEXT, 10, &plain("olá")), (STREAM, 11, &many(&[a, b], 4))],
                1
            )
            .host_request(),
            Some(HostRequest::Share(
                Some("olá".into()),
                vec![a.into(), b.into()]
            ))
        );
        for refused in [
            files(SEND, &[(STREAM, 4, &one)], 0),
            files(SEND, &[(STREAM, 4, &one)], 2),
            files(SEND, &[(STREAM, 4, &sized(&uri("file:///etc/passwd")))], 1),
            files(MULTIPLE, &[(STREAM, 11, &many(&[a, "file:///b"], 4))], 1),
            files(MULTIPLE, &[(STREAM, 11, &many(&[a], 0))], 1),
            files(MULTIPLE, &[(STREAM, 11, &many(&[], 4))], 1),
        ] {
            assert_eq!(refused.host_request(), None);
        }
        let create = Intent {
            action: Some("android.intent.action.CREATE_DOCUMENT".into()),
            mime_type: Some("text/plain".into()),
            extras: Some(bundle(&[(
                "android.intent.extra.TITLE",
                0,
                &string("a.txt"),
            )])),
            ..Default::default()
        };
        let expected = HostRequest::Create("text/plain".into(), "a.txt".into());
        assert_eq!(create.host_request(), Some(expected));
        assert_eq!(Intent::default().host_request(), None);
    }
}
