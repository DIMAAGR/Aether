//! r1 `Intent.writeToParcel` for launcher and provider queries:
//! action, type, identifier, flags, package, component and categories.
//! Only private Activity delivery may relay an opaque extras Bundle.
//! Source bounds, selectors and original intents are refused as unsupported
//! rather than skipped, and so are data URIs and clip data outside the paths
//! that decide what to do with them.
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

/// Types that a program of the Mac only shows. An SVG can carry a script.
fn only_shown(kind: &str) -> bool {
    kind != "image/svg+xml"
        && (["image/", "audio/", "video/"].iter()).any(|prefix| kind.starts_with(prefix))
        || matches!(kind, "application/pdf" | "text/plain" | "text/*")
}

fn unsupported() -> io::Error {
    ErrorKind::Unsupported.into()
}

/// A `Uri` that `writeParcelable` wrote, of a content provider.
fn content_uri(value: &[u8]) -> Option<String> {
    let mut value = Reader::new(value);
    if !value.string().ok()?.starts_with("android.net.Uri$") || !matches!(value.i32().ok()?, 1..=3)
    {
        return None;
    }
    let uri = value.string8().ok()??;
    (uri.starts_with("content://") && uri.len() <= 4095).then_some(uri)
}

fn none(reader: &mut Reader<'_>, absent: i32) -> io::Result<()> {
    if reader.i32()? != absent {
        return Err(unsupported());
    }
    Ok(())
}

impl Intent {
    pub(crate) fn read(reader: &mut Reader<'_>) -> io::Result<Self> {
        let intent = Self::read_fields(reader)?;
        none(reader, -1)?; // extras
        none(reader, 0)?; // originalIntent
        Ok(intent)
    }

    #[cfg(test)]
    pub(crate) fn read_private(reader: &mut Reader<'_>) -> io::Result<Self> {
        let mut intent = Self::read_fields(reader)?;
        intent.extras = bundle::PrivateExtras::read(reader)?;
        none(reader, 0)?;
        Ok(intent)
    }

    /// Only the Activity authority may distinguish external VIEW requests
    /// from same-process delivery. The data URI never leaves the intent.
    pub(crate) fn read_activity(reader: &mut Reader<'_>) -> io::Result<Self> {
        let action = reader.string8()?;
        let tag = reader.i32()?;
        // The action names an operation, never its data.
        #[cfg(feature = "counter-audit")]
        eprintln!("intent: action={action:?} URI tag={tag}");
        let uri = match tag {
            0 => None,
            1..=3 => {
                let value = reader.string8()?.ok_or_else(unsupported)?;
                if value.len() > 4095 {
                    return Err(unsupported());
                }
                Some((tag, value))
            }
            _ => return Err(ErrorKind::InvalidData.into()),
        };
        let mut intent = Self::read_parts(reader, action, true)?;
        intent.uri = uri;
        intent.extras = bundle::PrivateExtras::read(reader)?;
        none(reader, 0)?;
        Ok(intent)
    }

    /// A page of the system settings about the calling app itself.
    pub(crate) fn asks_own_settings(&self, data: Option<&str>, package: &str) -> bool {
        match self.action.as_deref() {
            Some(
                "android.settings.APPLICATION_DETAILS_SETTINGS"
                | "android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION"
                | "android.settings.MANAGE_APP_USE_FULL_SCREEN_INTENT"
                | "android.settings.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS",
            ) => data.and_then(|uri| uri.strip_prefix("package:")) == Some(package),
            // Without a package r1 lists every app that declares the access.
            Some(
                "android.settings.REQUEST_SCHEDULE_EXACT_ALARM"
                | "android.settings.MANAGE_ALL_FILES_ACCESS_PERMISSION"
                | "android.settings.REQUEST_MANAGE_MEDIA"
                | "android.settings.MANAGE_UNKNOWN_APP_SOURCES"
                | "android.settings.action.MANAGE_OVERLAY_PERMISSION"
                | "android.settings.action.MANAGE_WRITE_SETTINGS",
            ) => data.is_none_or(|uri| uri.strip_prefix("package:") == Some(package)),
            Some("android.settings.APP_NOTIFICATION_SETTINGS") => (self.extras.as_ref())
                .and_then(|extras| extras.entries().ok())
                .is_some_and(|extras| {
                    extras.iter().any(|(key, value)| {
                        key == "android.provider.extra.APP_PACKAGE"
                            && matches!(value, bundle::Extra::Text(text) if text == package)
                    })
                }),
            _ => false,
        }
    }

    /// The parcelled `IntentSender` of `Intent.createChooser`, which learns the
    /// app that the user chose, and where its Binder object starts. r1 picks
    /// the first name with `Flags.enableChooserResult`.
    pub(crate) fn chosen_callback(&self) -> Option<(Vec<u8>, usize)> {
        if self.action.as_deref() != Some("android.intent.action.CHOOSER") {
            return None;
        }
        let entries = self.extras.as_ref()?.asked_entries().ok()?;
        let bytes = entries.iter().find_map(|(key, value)| match value {
            bundle::Extra::Parcelable(bytes)
                if matches!(
                    key.strip_prefix("android.intent.extra."),
                    Some("CHOOSER_RESULT_INTENT_SENDER" | "CHOSEN_COMPONENT_INTENT_SENDER")
                ) =>
            {
                Some(*bytes)
            }
            _ => None,
        })?;
        let mut value = Reader::new(bytes);
        if value.string().ok()? != "android.content.IntentSender" {
            return None;
        }
        let at = usize::try_from(value.position()).ok()?;
        // A flat object and its stability.
        (bytes.len() == at + 28).then(|| (bytes.to_vec(), at))
    }

    /// `ACTION_INSTALL_PACKAGE` or `ACTION_VIEW` for an APK over `content://`
    /// with `FLAG_GRANT_READ_URI_PERMISSION`. Never accepts `file://` URIs.
    pub(crate) fn install_apk_uri(&self, resolved_mime: Option<&str>) -> Option<&str> {
        if self.component.is_some() || self.package.is_some() {
            return None;
        }
        let (_, uri) = self.uri.as_ref()?;
        if !uri.starts_with("content://")
            || uri.len() > 4095
            || self.flags & 1 == 0
            || !self
                .categories
                .iter()
                .all(|c| c == "android.intent.category.DEFAULT")
        {
            return None;
        }
        const APK_MIME: &str = "application/vnd.android.package-archive";
        let mime_ok = match self.action.as_deref() {
            Some("android.intent.action.VIEW") => resolved_mime == Some(APK_MIME),
            Some("android.intent.action.INSTALL_PACKAGE") => {
                resolved_mime.is_none() || resolved_mime == Some(APK_MIME)
            }
            _ => false,
        };
        mime_ok.then_some(uri.as_str())
    }

    /// The operation of the system this implicit intent asks for, when the
    /// Mac has one. A target application or a styled text has none.
    pub(crate) fn host_request(&self) -> Option<HostRequest> {
        if self.component.is_some() || self.package.is_some() {
            return None;
        }
        if let Some((_, uri)) = &self.uri {
            let kind = self.mime_type.as_ref()?;
            // The app grants the reading of its file with the flag.
            return (self.action.as_deref() == Some("android.intent.action.VIEW")
                && uri.starts_with("content://")
                && uri.len() <= 4095
                && self.flags & 1 != 0
                && (self.categories.iter()).all(|c| c == "android.intent.category.DEFAULT")
                && only_shown(kind))
            .then(|| HostRequest::View(uri.clone(), kind.clone(), false));
        }
        let action = self.action.as_deref()?.strip_prefix("android.intent.action.")?;
        if !matches!(
            action,
            "CHOOSER" | "SEND" | "SEND_MULTIPLE" | "OPEN_DOCUMENT" | "GET_CONTENT" | "CREATE_DOCUMENT"
        ) {
            return None;
        }
        // An app adds its own choices to the chooser as an array of intents. The
        // sheet of the Mac has no place for them, and the sharing goes on.
        let extras = match &self.extras {
            Some(extras) => extras.asked_entries().ok()?,
            None => Vec::new(),
        };
        let find = |name: &str| (extras.iter()).find(|(key, _)| key == name).map(|(_, v)| v);
        let text = |name| match find(name) {
            Some(bundle::Extra::Text(text)) => Some(text.clone()),
            _ => None,
        };
        let types = || match find("android.intent.extra.MIME_TYPES") {
            Some(bundle::Extra::Strings(types)) => types.clone(),
            _ => vec![self.mime_type.clone().unwrap_or_else(|| "*/*".into())],
        };
        match action {
            "CHOOSER" => {
                let bundle::Extra::Parcelable(bytes) = find("android.intent.extra.INTENT")? else {
                    return None;
                };
                let mut nested = Reader::new(bytes);
                if nested.string().ok()? != "android.content.Intent" {
                    return None;
                }
                let target = Self::read_activity(&mut nested).ok()?;
                match target.host_request()? {
                    HostRequest::View(uri, kind, _) => Some(HostRequest::View(uri, kind, true)),
                    shared @ HostRequest::Share(..) => Some(shared),
                    _ => None,
                }
            }
            "SEND" | "SEND_MULTIPLE" => {
                let text = text("android.intent.extra.TEXT").filter(|text| !text.is_empty());
                let files = match find("android.intent.extra.STREAM") {
                    Some(bundle::Extra::Parcelable(uri)) => vec![content_uri(uri)?],
                    Some(bundle::Extra::Parcelables(uris)) => {
                        (uris.iter().map(|uri| content_uri(uri))).collect::<Option<_>>()?
                    }
                    Some(_) => return None,
                    None => Vec::new(),
                };
                if files.is_empty() {
                    if !self.mime_type.as_ref()?.starts_with("text/") || self.clip == Some(false) {
                        return None;
                    }
                    return Some(HostRequest::Share(Some(text?), files));
                }
                // The sender grants the reading. `migrateExtraStreamToClipData`
                // does it for an app that names the stream alone.
                (self.flags & 1 != 0).then_some(HostRequest::Share(text, files))
            }
            "OPEN_DOCUMENT" => Some(HostRequest::Open(types())),
            "GET_CONTENT" => Some(HostRequest::Content(types())),
            "CREATE_DOCUMENT" => Some(HostRequest::Create(
                self.mime_type.clone().unwrap_or_else(|| "*/*".into()),
                text("android.intent.extra.TITLE").unwrap_or_default(),
            )),
            _ => None,
        }
    }

    /// The Intent of a `PendingIntent`. Only a component of the app that
    /// created it receives it, with its data URI.
    pub(crate) fn read_pending(reader: &mut Reader<'_>) -> io::Result<Self> {
        let action = reader.string8()?;
        let data = match reader.i32()? {
            0 => None,
            tag @ 1..=3 => Some((tag, reader.string8()?.ok_or_else(unsupported)?)),
            _ => return Err(ErrorKind::InvalidData.into()),
        };
        let mut intent = Self::read_tail(reader, action)?;
        intent.uri = data;
        intent.extras = bundle::PrivateExtras::read(reader)?;
        none(reader, 0)?;
        Ok(intent)
    }

    /// `Intent.fillIn` without override flags. `None` when the extras of
    /// both do not go together.
    pub(crate) fn filled(mut self, other: Self) -> Option<Self> {
        self.action = self.action.or(other.action);
        if self.uri.is_none() && self.mime_type.is_none() {
            (self.uri, self.mime_type) = (other.uri, other.mime_type);
        }
        self.identifier = self.identifier.or(other.identifier);
        if self.categories.is_empty() {
            self.categories = other.categories;
        }
        self.package = self.package.or(other.package);
        self.flags |= other.flags;
        self.extended_flags |= other.extended_flags;
        self.extras = match (self.extras, other.extras) {
            (Some(own), Some(filled)) => Some(own.filled(filled)?),
            (own, filled) => own.or(filled),
        };
        Some(self)
    }

    fn read_fields(reader: &mut Reader<'_>) -> io::Result<Self> {
        let action = reader.string8()?;
        none(reader, 0)?;
        Self::read_tail(reader, action)
    }

    fn read_tail(reader: &mut Reader<'_>, action: Option<String>) -> io::Result<Self> {
        Self::read_parts(reader, action, false)
    }

    /// `ClipData.writeToParcel`. True when no item carries anything but text.
    fn read_clip(reader: &mut Reader<'_>) -> io::Result<bool> {
        bundle::text(reader)?; // label
        for _ in 0..reader.i32()? {
            reader.nullable_string()?;
        }
        bundle::envelope(reader)?;
        reader.i64()?; // timestamp
        reader.i32()?; // styled
        reader.i32()?; // classification status
        bundle::envelope(reader)?; // confidences
        none(reader, 0)?; // icon
        let count = reader.i32()?;
        if !(0..=64).contains(&count) {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut plain = true;
        for _ in 0..count {
            bundle::text(reader)?;
            reader.string8()?; // HTML
            none(reader, 0)?; // intent
            none(reader, 0)?; // intent sender
            if reader.i32()? != 0 {
                if !(1..=3).contains(&reader.i32()?) {
                    return Err(ErrorKind::InvalidData.into());
                }
                reader.string8()?;
                plain = false;
            }
            none(reader, 0)?; // activity info
            none(reader, 0)?; // text links
        }
        Ok(plain)
    }

    fn read_parts(
        reader: &mut Reader<'_>,
        action: Option<String>,
        clips: bool,
    ) -> io::Result<Self> {
        let mime_type = reader.string8()?;
        let identifier = reader.string8()?;
        let flags = reader.i32()?;
        let extended_flags = reader.i32()?;
        let package = reader.string8()?;
        let component = match reader.nullable_string()? {
            None => None,
            Some(package) => Some((package, reader.string()?)),
        };
        none(reader, 0)?; // sourceBounds
        let count = reader.i32()?;
        if !(0..=64).contains(&count) {
            return Err(ErrorKind::InvalidData.into());
        }
        let categories = (0..count)
            .map(|_| {
                reader
                    .string8()?
                    .ok_or_else(|| ErrorKind::InvalidData.into())
            })
            .collect::<io::Result<_>>()?;
        none(reader, 0)?; // selector
        let clip = match reader.i32()? {
            0 => None,
            1 if clips => Some(Self::read_clip(reader)?),
            _ => return Err(unsupported()),
        };
        let content_user_hint = reader.i32()?;
        Ok(Self {
            extras: None,
            uri: None,
            clip,
            action,
            mime_type,
            identifier,
            flags,
            extended_flags,
            package,
            component,
            categories,
            content_user_hint,
        })
    }

    pub(crate) fn write(&self, writer: &mut Writer) {
        self.write_inner(writer, None, |_| false);
    }

    pub(crate) fn write_with_objects(
        &self,
        writer: &mut Writer,
        objects: &mut Vec<u64>,
        allow_node: impl Fn(u64) -> bool,
    ) {
        self.write_inner(writer, Some(objects), allow_node);
    }

    fn write_inner(
        &self,
        writer: &mut Writer,
        objects: Option<&mut Vec<u64>>,
        allow_node: impl Fn(u64) -> bool,
    ) {
        writer.string8(self.action.as_deref());
        match &self.uri {
            Some((kind, uri)) => {
                writer.i32(*kind).string8(Some(uri));
            }
            None => {
                writer.i32(0);
            }
        }
        writer.string8(self.mime_type.as_deref());
        writer.string8(self.identifier.as_deref());
        writer.i32(self.flags).i32(self.extended_flags);
        writer.string8(self.package.as_deref());
        match &self.component {
            Some((package, class)) => {
                writer.string(package).string(class);
            }
            None => {
                writer.i32(-1);
            }
        }
        writer.i32(0);
        writer.i32(self.categories.len() as i32);
        match self.categories.as_slice() {
            [] => {}
            [category] => {
                writer.string8(Some(category));
            }
            many => {
                let mut categories: Vec<_> = many.iter().collect();
                categories.sort_by_key(|category| bundle::java_hash(category));
                for category in categories {
                    writer.string8(Some(category));
                }
            }
        }
        writer.i32(0).i32(0).i32(self.content_user_hint);
        if let Some(extras) = &self.extras {
            match objects {
                Some(objects) => extras.write_with_objects(writer, objects, allow_node),
                None => extras.write(writer),
            }
        } else {
            writer.i32(-1);
        }
        writer.i32(0);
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
