//! IContentService r1, observers of modeled immutable settings.
//! DeviceConfig multiplexes listeners in-process. The sole provider cannot
//! change beneath this session, so only Binder lifetime needs to be retained.
//! The media and the providers of the apps do change, and their observers hear.
use super::*;

/// The system or secure table of the settings provider, or one key of it. That provider is
/// exported and readable, so r1 lets any app observe it. TextKeyListener
/// does, on the first physical key. The global table keeps its narrower rule. Reading a value keeps its own check.
fn settings_table(uri: &str) -> bool {
    let Some(path) = uri.strip_prefix("content://settings/") else {
        return false;
    };
    let (table, key) = path.split_once('/').unwrap_or((path, "all"));
    matches!(table, "system" | "secure")
        && !key.is_empty()
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_.:-".contains(&byte))
}

pub(super) const DESCRIPTOR: &str = "android.content.IContentService";
pub(super) const UNREGISTER: u32 = 1;
pub(crate) const REGISTER: u32 = 2;
pub(crate) const NOTIFY: u32 = 3;
/// `ContentResolver.NOTIFY_SKIP_NOTIFY_FOR_DESCENDANTS`.
const SKIP_DESCENDANTS: i32 = 2;

const ON_CHANGE_ETC: u32 = 2;
/// `DatabaseHelper.NOTIFY_BATCH_SIZE`.
const BATCH: usize = 256;
const MAX_URI_OBSERVERS: usize = 1024;
const MAX_CHANGES: usize = 4096;

/// What `notifyChange` says.
pub(crate) struct Notice {
    pub(crate) uris: Vec<String>,
    /// The observer that made the change, and whether it wants to hear it.
    from: Option<(u32, bool)>,
    pub(crate) flags: i32,
}

fn uri(request: &mut Reader<'_>) -> io::Result<String> {
    if !matches!(request.i32()?, 1..=3) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    request.string8()?.ok_or(io::ErrorKind::InvalidData.into())
}

impl Notice {
    pub(crate) fn read(call: &Call<'_>) -> io::Result<Self> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(DESCRIPTOR)?;
        Self::checked(call, &mut request).map_err(|_| io::ErrorKind::InvalidData.into())
    }

    // The authority cache and neighbor forwarding use the same admission
    // as dispatch. This profile has only user zero and no cross-user grants.
    fn checked(call: &Call<'_>, request: &mut Reader<'_>) -> Result<Self, Refusal> {
        if !crate::android::binder::FixturePrincipal::matches_visual_context(call.security_context)
        {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "notice outside session".into(),
            ));
        }
        let (notice, user) = Self::body(request).map_err(malformed)?;
        // ContentService.handleIncomingUser applies per URI, after decoding.
        if !notice.uris.is_empty() && !matches!(user, 0 | USER_CURRENT) {
            let code = if user < USER_CURRENT {
                EX_ILLEGAL_ARGUMENT
            } else {
                EX_SECURITY
            };
            return Err(Refusal::Exception(code, "invalid notice user".into()));
        }
        Ok(notice)
    }

    fn body(request: &mut Reader<'_>) -> io::Result<(Self, i32)> {
        let invalid = || io::Error::from(io::ErrorKind::InvalidData);
        let count = usize::try_from(request.i32()?).map_err(|_| invalid())?;
        if count > MAX_CHANGES {
            return Err(invalid());
        }
        let mut uris = Vec::new();
        for _ in 0..count {
            if request.i32()? != 1 {
                return Err(invalid());
            }
            uris.push(uri(request)?);
        }
        let observer = request.nullable_handle()?;
        let wants_self = request.i32()? != 0;
        let flags = request.i32()?;
        let user = request.i32()?;
        let _target = request.i32()?;
        let _package = request.nullable_string()?;
        if !request.is_empty() {
            return Err(invalid());
        }
        let notice = Self {
            uris,
            from: observer.map(|observer| (observer, wants_self)),
            flags,
        };
        Ok((notice, user))
    }
}

/// The URIs that a call to this service names.
pub(crate) fn named(call: &Call<'_>) -> io::Result<Vec<String>> {
    match call.code {
        NOTIFY => Notice::read(call).map(|notice| notice.uris),
        REGISTER => {
            let mut request = Reader::with_objects(call.parcel, call.objects);
            request.interface(DESCRIPTOR)?;
            Ok(match request.i32()? {
                1 => vec![uri(&mut request)?],
                _ => Vec::new(),
            })
        }
        _ => Ok(Vec::new()),
    }
}

fn authority(uri: &str) -> &str {
    let name = uri.strip_prefix("content://").unwrap_or_default();
    name.split(['/', '?', '#']).next().unwrap_or_default()
}

fn is_media(uri: &str) -> bool {
    authority(uri) == "media"
}

pub(super) struct UriObserver {
    pub(super) handle: u32,
    uri: String,
    descendants: bool,
}

impl UriObserver {
    /// `ObserverNode.collectObserversLocked`: the same URI, one above it that
    /// asked for its descendants, or any below it.
    fn hears(&self, changed: &str, flags: i32) -> bool {
        let below = |uri: &str, base: &str| {
            uri.strip_prefix(base.trim_end_matches('/'))
                .is_some_and(|rest| rest.starts_with('/'))
        };
        (self.descendants && below(changed, &self.uri))
            || (self.uri == changed || below(&self.uri, changed))
                && !(self.descendants && flags & SKIP_DESCENDANTS != 0)
    }
}

/// `ContentProviderHelper.checkContentProviderAccess`.
fn no_provider(uri: &str) -> Refusal {
    let name = authority(uri);
    Refusal::Exception(
        EX_SECURITY,
        format!(
            "Failed to find provider {name} for user 0; expected to find a valid ContentProvider for this authority"
        ),
    )
}

impl<A: App> Facades<'_, A> {
    pub(crate) fn observes_media(&self) -> bool {
        self.uri_observers.iter().any(|known| is_media(&known.uri))
    }

    /// `ContentService.notifyChange` for one kind of change.
    pub(crate) fn changed(&self, flags: i32, uris: &[String], from: Option<(u32, bool)>) {
        for batch in uris.chunks(BATCH) {
            for observer in &self.uri_observers {
                let own = from.is_some_and(|(maker, _)| maker == observer.handle);
                if own && from.is_some_and(|(_, wants)| !wants) {
                    continue;
                }
                let mut heard = batch
                    .iter()
                    .filter(|uri| observer.hears(uri, flags))
                    .peekable();
                if heard.peek().is_none() {
                    continue;
                }
                let mut news = Writer::default();
                news.interface("android.database.IContentObserver")
                    .i32(own.into());
                // The batch bounds the count. Keep its index across growth
                // of the parcel and fill it after the single filtering pass.
                let at = news.bytes.len();
                news.i32(0);
                let mut count = 0_i32;
                for uri in heard {
                    news.i32(1).i32(1).string8(Some(uri));
                    count += 1;
                }
                news.bytes[at..at + 4].copy_from_slice(&count.to_le_bytes());
                news.i32(flags).i32(0);
                let parcel = Parcel::new(news.bytes, Vec::new());
                if let Err(error) = self.app.send(observer.handle, ON_CHANGE_ETC, parcel) {
                    eprintln!("facades: content observer not told: {error}");
                }
            }
        }
    }

    /// A provider that this app may observe and speak for, as
    /// `checkContentProviderAccess` found.
    pub(crate) fn admit_authority(&mut self, uri: &str) {
        self.authorities.insert(authority(uri).to_owned());
    }

    pub(crate) fn knows_authority(&self, uri: &str) -> bool {
        self.authorities.contains(authority(uri))
    }

    /// `ContentService.notifyChange`. No adapter syncs here.
    pub(super) fn notify(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let notice = Notice::checked(call, request)?;
        if let Some(uri) = (notice.uris.iter()).find(|uri| !self.knows_authority(uri)) {
            return Err(no_provider(uri));
        }
        self.changed(notice.flags, &notice.uris, notice.from);
        Ok(())
    }

    pub(super) fn observer(
        &mut self,
        settings: Option<&SettingsAuthority>,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let denied = || Refusal::Exception(EX_SECURITY, "observer outside session".into());
        let missing = || Refusal::Exception(EX_ILLEGAL_ARGUMENT, "missing observer or uri".into());
        if !crate::android::binder::FixturePrincipal::matches_visual_context(call.security_context)
        {
            return Err(denied());
        }
        let settings = settings.ok_or_else(denied)?;
        let caller = (settings.callers)(call.uid).ok_or_else(denied)?;
        let register = call.code == REGISTER;
        let mut observed = None;
        if register {
            // AIDL typed object, then android.net.Uri.HierarchicalUri (3)
            // or StringUri (1). Compare canonical segments, never a prefix alone.
            match request.i32().map_err(malformed)? {
                0 => return Err(missing()),
                1 => (),
                _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
            }
            if !matches!(request.i32().map_err(malformed)?, 1 | 3) {
                return Err(denied());
            }
            let uri = request.string8().map_err(malformed)?.ok_or_else(missing)?;
            let descendants = request.i32().map_err(malformed)?;
            if !matches!(descendants, 0 | 1) {
                return Err(malformed(io::ErrorKind::InvalidData.into()));
            }
            let config = uri
                .strip_prefix("content://settings/config/")
                .is_some_and(crate::android::settings::public_namespace);
            // One global key that the caller may read and the session knows,
            // such as the animation scales watched by Compose and Flutter.
            let global = uri
                .strip_prefix("content://settings/global/")
                .is_some_and(|key| {
                    descendants == 0
                        && !key.contains(['/', '?', '#'])
                        && settings.can_observe_global(call.uid, key)
                });
            // Any app may observe the media, as in r1.
            let media = uri == "content://media" || uri.starts_with("content://media/");
            let provider = self.knows_authority(&uri);
            if !(config || global || media || provider || settings_table(&uri)) {
                return Err(if authority(&uri) == "settings" {
                    denied()
                } else {
                    no_provider(&uri)
                });
            }
            observed = (media || provider).then_some((uri, descendants == 1));
        }
        let offset = request.position();
        let handle = request
            .nullable_handle()
            .map_err(malformed)?
            .ok_or_else(missing)?;
        if handle == 0 || call.objects != [offset] {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        if register
            && (request.i32().map_err(malformed)? != 0
                || request.i32().map_err(malformed)? != caller.target_sdk)
        {
            return Err(denied());
        }
        finish(request)?;
        if register {
            // Immutable settings occupy no URI slot. For a mutable URI,
            // reject before installing a watch that nobody would own.
            if observed.is_some() && self.uri_observers.len() == MAX_URI_OBSERVERS {
                return Err(unanswered("too many content observers"));
            }
            if !self.observers.contains(&handle) {
                self.app
                    .watch(handle)
                    .map_err(|_| unanswered("content observer not watched"))?;
                self.observers.insert(handle);
            }
            if let Some((uri, descendants)) = observed {
                self.uri_observers.push(UriObserver {
                    handle,
                    uri,
                    descendants,
                });
            }
        } else if self.observers.remove(&handle) {
            self.uri_observers.retain(|known| known.handle != handle);
            self.app
                .forget(handle, false)
                .map_err(|_| unanswered("content observer release failed"))?;
        }
        Ok(())
    }
}
