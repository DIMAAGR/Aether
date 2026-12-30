//! Decide which decoded operations may reach a host action or Android callback.
use crate::core::constants::android::content as content_types;
use crate::core::constants::android::intent as intent_keys;
use crate::core::constants::android::settings_action as settings_actions;
use crate::core::constants::android::parcel::INTENT_CLASS;
use super::{HostRequest, Intent, Reader, bundle};

/// Types that a program of the Mac only shows. An SVG can carry a script.
fn only_shown(kind: &str) -> bool {
    kind != content_types::SVG
        && (["image/", "audio/", "video/"].iter()).any(|prefix| kind.starts_with(prefix))
        || matches!(kind, content_types::PDF | content_types::TEXT | "text/*")
}

/// A `Uri` that `writeParcelable` wrote, of a content provider.
fn content_uri(value: &[u8]) -> Option<String> {
    let mut value = Reader::new(value);
    if !value.string().ok()?.starts_with("android.net.Uri$") || !matches!(value.i32().ok()?, 1..=3)
    {
        return None;
    }
    let uri = value.string8().ok()??;
    (uri.starts_with(content_types::URI_PREFIX) && uri.len() <= 4095).then_some(uri)
}

impl Intent {
    /// A page of the system settings about the calling app itself.
    pub(crate) fn asks_own_settings(&self, data: Option<&str>, package: &str) -> bool {
        match self.action.as_deref() {
            Some(
                settings_actions::APPLICATION_DETAILS_SETTINGS
                | settings_actions::MANAGE_APP_ALL_FILES_ACCESS_PERMISSION
                | settings_actions::MANAGE_APP_USE_FULL_SCREEN_INTENT
                | settings_actions::REQUEST_IGNORE_BATTERY_OPTIMIZATIONS,
            ) => data.and_then(|uri| uri.strip_prefix("package:")) == Some(package),
            // Without a package r1 lists every app that declares the access.
            Some(
                settings_actions::REQUEST_SCHEDULE_EXACT_ALARM
                | settings_actions::MANAGE_ALL_FILES_ACCESS_PERMISSION
                | settings_actions::REQUEST_MANAGE_MEDIA
                | settings_actions::MANAGE_UNKNOWN_APP_SOURCES
                | settings_actions::MANAGE_OVERLAY_PERMISSION
                | settings_actions::MANAGE_WRITE_SETTINGS,
            ) => data.is_none_or(|uri| uri.strip_prefix("package:") == Some(package)),
            Some(settings_actions::APP_NOTIFICATION_SETTINGS) => (self.extras.as_ref())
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
        if self.action.as_deref() != Some(intent_keys::ACTION_CHOOSER) {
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
        if !uri.starts_with(content_types::URI_PREFIX)
            || uri.len() > 4095
            || self.flags & 1 == 0
            || !self
                .categories
                .iter()
                .all(|c| c == intent_keys::CATEGORY_DEFAULT)
        {
            return None;
        }
        use crate::core::constants::android::intent::APK_MIME;
        let mime_ok = match self.action.as_deref() {
            Some(intent_keys::ACTION_VIEW) => resolved_mime == Some(APK_MIME),
            Some(intent_keys::ACTION_INSTALL_PACKAGE) => {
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
            return (self.action.as_deref() == Some(intent_keys::ACTION_VIEW)
                && uri.starts_with(content_types::URI_PREFIX)
                && uri.len() <= 4095
                && self.flags & 1 != 0
                && (self.categories.iter()).all(|c| c == intent_keys::CATEGORY_DEFAULT)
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
        let types = || match find(intent_keys::EXTRA_MIME_TYPES) {
            Some(bundle::Extra::Strings(types)) => types.clone(),
            _ => vec![self.mime_type.clone().unwrap_or_else(|| "*/*".into())],
        };
        match action {
            "CHOOSER" => {
                let bundle::Extra::Parcelable(bytes) = find(intent_keys::EXTRA_INTENT)? else {
                    return None;
                };
                let mut nested = Reader::new(bytes);
                if nested.string().ok()? != INTENT_CLASS {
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
                let text = text(intent_keys::EXTRA_TEXT).filter(|text| !text.is_empty());
                let files = match find(intent_keys::EXTRA_STREAM) {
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
                text(intent_keys::EXTRA_TITLE).unwrap_or_default(),
            )),
            _ => None,
        }
    }
}
