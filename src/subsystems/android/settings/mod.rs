//! The QuickCore settings authority (AET-169 G8): the `settings` content
//! provider as a host Binder service, read-only. It answers
//! `IContentProvider.call` with `GET_global`, `GET_system`, `GET_secure` and public
//! `LIST_config` the way r1 `SettingsProvider` does, from the image's tables, with generation tracking.
//!
//! What it cannot answer faithfully is refused with the
//! `UnsupportedOperationException` `DatabaseUtils` writes, and logged as
//! `unanswered` so the regime manifest and stage D count it: every write,
//! unmodelled initial values, private config namespaces and the other provider
//! codes. Instant apps are not admitted, so their allowlist is not modelled.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]
pub(crate) mod core_settings;
mod generation;
mod table;

use crate::subsystems::android::binder::{
    Parcel, STATUS_CODE, SharedRegion, bundle,
    host_service::{Call, NODE, Service},
    wire::{Reader, Writer},
};
use bundle::Reply;
use generation::Generations;
use std::{collections::BTreeMap, io};
pub(crate) use table::Store;
use table::{Key, Keys};

pub(crate) const DESCRIPTOR: &str = "android.content.IContentProvider";
const AUTHORITY: &str = "settings";
/// `IContentProvider.CALL_TRANSACTION`.
const CALL: u32 = 21;
const OPEN_FILE: u32 = 14;
const OPEN_ASSET_FILE: u32 = 15;
const OPEN_TYPED_ASSET_FILE: u32 = 23;
/// Two-way `IContentProvider` codes r1 `ContentProviderNative` dispatches.
const PROVIDER_CODES: [u32; 17] = [
    1, 2, 3, 4, 10, 13, 14, 15, 20, 21, 22, 23, 24, 25, 26, 27, 28,
];
/// The `*_ASYNC_TRANSACTION` codes, one-way.
const ONEWAY_CODES: [u32; 4] = [29, 30, 31, 32];
const PING: u32 = 0x5f50_4e47;
const INTERFACE: u32 = 0x5f4e_5446;
const UNKNOWN_TRANSACTION: i32 = -74;
const EX_SECURITY: i32 = -1;
/// `DatabaseUtils.writeExceptionToParcel` codes.
const DB_FILE_NOT_FOUND: i32 = 1;
const DB_ILLEGAL_ARGUMENT: i32 = 2;
const DB_UNSUPPORTED_OPERATION: i32 = 3;
/// `Settings.Secure.ANDROID_ID` is a value per app signing key, not a row.
const ANDROID_ID: &str = "android_id";
const TRACK_GENERATION: &str = "_track_generation";
const GENERATION_INDEX: &str = "_generation_index";
const GENERATION: &str = "_generation";
const VALUE: &str = "value";
/// `GenerationRegistry.DEFAULT_MAP_KEY_FOR_UNSET_SETTINGS`.
const UNSET: &str = "";
/// `Settings.Global.MULTI_SIM_DATA_CALL_SUBSCRIPTION`, which r1 also gates
/// on `READ_PRIVILEGED_PHONE_STATE` from target SDK 31.
const MULTI_SIM_DATA_CALL: &str = "multi_sim_data_call";
const FIRST_APPLICATION_UID: u32 = 10000;
const PER_USER_RANGE: u32 = 100_000;
const KEPT_NAMES: usize = 64;
const KEPT_UNITS: usize = 4096;

/// What `enforceSettingReadable` reads of the calling app.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Caller {
    pub(crate) target_sdk: i32,
    /// `ApplicationInfo.FLAG_TEST_ONLY`.
    pub(crate) test_only: bool,
    /// `isSystemApp() || isSignedWithPlatformKey()`.
    pub(crate) privileged: bool,
}

/// `SETTINGS_TYPE_*` of the tables an app reads by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Table {
    Global,
    System,
    Secure,
}

impl Table {
    fn of(method: &str) -> Option<Self> {
        match method {
            "GET_global" => Some(Self::Global),
            "GET_system" => Some(Self::System),
            "GET_secure" => Some(Self::Secure),
            _ => None,
        }
    }
}

pub(crate) struct SettingsAuthority {
    pub(crate) global: Store,
    pub(crate) system: Store,
    pub(crate) secure: Store,
    pub(crate) config: Store,
    config_generations: Generations,
    /// One region per table, as `GenerationRegistry` keys them.
    generations: Option<[Generations; 3]>,
    /// The admitted app with this uid, as `getCallingApplicationInfoOrThrow`
    /// would find it.
    pub(crate) callers: Box<dyn Fn(u32) -> Option<Caller> + Send>,
    keys: [std::sync::OnceLock<Keys>; 3],
    /// What a store wrote under names that Android does not have, for itself
    /// alone and until the session ends (ADR 117). `None` for any other app.
    kept: Option<Kept>,
}

// Two namespaces, one store-wide quota. Borrow names for reads and
// removals. At capacity only an existing name may be updated.
#[derive(Default)]
struct Kept {
    global: BTreeMap<String, Vec<u16>>,
    secure: BTreeMap<String, Vec<u16>>,
}

impl Kept {
    fn len(&self) -> usize {
        self.global.len() + self.secure.len()
    }
}

enum Refusal {
    /// `Parcel.writeException`.
    Exception(i32, String),
    /// `DatabaseUtils.writeExceptionToParcel` of a mapped exception.
    Database(i32, String),
}

fn malformed(_: io::Error) -> Refusal {
    Refusal::Database(DB_ILLEGAL_ARGUMENT, "malformed request".into())
}

fn unanswered(reason: impl Into<String>) -> Refusal {
    Refusal::Database(DB_UNSUPPORTED_OPERATION, reason.into())
}

const OVERRIDES: &str = "device_config_overrides/";

// DeviceConfig.PUBLIC_NAMESPACES in r1.
pub(super) fn public_namespace(namespace: &str) -> bool {
    matches!(
        namespace,
        "autofill"
            | "textclassifier"
            | "runtime"
            | "statsd_java"
            | "statsd_java_boot"
            | "selection_toolbar"
            | "device_policy_manager"
            | "content_capture"
    )
}

fn config_request(extras: &[(String, bundle::Value)]) -> Option<(&str, bool)> {
    let mut prefix = None;
    let mut tracking = false;
    for (key, value) in extras {
        match (key.as_str(), value) {
            ("_prefix", bundle::Value::String(p))
                if prefix.is_none()
                    && (p == OVERRIDES || public_namespace(p.strip_suffix('/')?)) =>
            {
                prefix = Some(p.as_str())
            }
            (TRACK_GENERATION, bundle::Value::Null) if !tracking => tracking = true,
            _ => return None,
        }
    }
    Some((prefix?, tracking))
}

fn tracked_config_request_for(mut input: Reader<'_>, allows: impl FnOnce(&str) -> bool) -> bool {
    matches!(input.nullable_string(), Ok(None))
        && matches!(bundle::read(&mut input), Ok(Some(extras)) if input.is_empty()
            && matches!(config_request(&extras), Some((prefix, true)) if allows(prefix)))
}

pub(crate) fn tracked_config_request(input: Reader<'_>) -> bool {
    tracked_config_request_for(input, |_| true)
}

pub(crate) fn tracked_textclassifier_request(input: Reader<'_>) -> bool {
    tracked_config_request_for(input, |prefix| {
        matches!(prefix, "textclassifier/" | OVERRIDES)
    })
}

impl SettingsAuthority {
    pub(crate) fn new(global: Store, callers: Box<dyn Fn(u32) -> Option<Caller> + Send>) -> Self {
        Self {
            global,
            system: Store::unmodelled(),
            secure: Store::unmodelled(),
            config: Store::default(),
            config_generations: Generations::default(),
            generations: Some(Default::default()),
            callers,
            keys: Default::default(),
            kept: None,
        }
    }

    /// The user made this app a store. No setting of the device changes.
    pub(crate) fn keep_for_itself(&mut self) {
        self.kept.get_or_insert_default();
    }

    /// The answer about a name that only the store knows, if this is one.
    fn kept_reply(
        &mut self,
        method: &str,
        name: &str,
        extras: Option<&[(String, bundle::Value)]>,
    ) -> Option<Parcel> {
        let (table, writes) = match method {
            "GET_global" => (Table::Global, false),
            "PUT_global" => (Table::Global, true),
            "GET_secure" => (Table::Secure, false),
            "PUT_secure" => (Table::Secure, true),
            _ => return None,
        };
        self.kept.as_ref()?;
        let global = table == Table::Global;
        let store = if global { &self.global } else { &self.secure };
        if self.keys(table).get(name).is_some() || store.get(name).is_some() {
            return None;
        }
        let kept = self.kept.as_mut()?;
        let full = writes && kept.len() >= KEPT_NAMES;
        let names = if global {
            &mut kept.global
        } else {
            &mut kept.secure
        };
        if !writes {
            // Without a generation, so that the client asks again.
            let value = names.get(name).map(Vec::as_slice);
            return Some(Self::reply(Reply::String(value), None));
        }
        let value = extras?.iter().find(|(key, _)| key == VALUE);
        match value.map(|(_, value)| value) {
            Some(bundle::Value::String(value)) => {
                let current = if full {
                    Some(names.get_mut(name)?)
                } else {
                    None
                };
                let units: Vec<u16> = value.encode_utf16().take(KEPT_UNITS + 1).collect();
                if units.len() > KEPT_UNITS {
                    return None;
                }
                if let Some(slot) = current {
                    *slot = units;
                } else {
                    names.insert(name.to_owned(), units);
                }
            }
            Some(bundle::Value::Null) => {
                names.remove(name);
            }
            _ => return None,
        }
        // `SettingsProvider.call` returns a null Bundle for a write.
        let mut reply = Writer::default();
        reply.i32(0).i32(-1);
        Some(Parcel::new(reply.bytes, Vec::new()))
    }

    /// Single ordinary process of user 0, with package facts already
    /// resolved at admission. No package lookup on a provider call.
    pub(crate) fn for_application(
        global: Store,
        info: &crate::android::package::parcel_info::ApplicationInfo,
    ) -> io::Result<Self> {
        let uid = u32::try_from(info.uid).map_err(|_| io::ErrorKind::InvalidData)?;
        if !crate::android::package::app_info::APPLICATION_UIDS.contains(&uid)
            || info.is_system_or_platform_signed()
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let caller = Caller {
            target_sdk: info.target_sdk_version,
            test_only: info.is_test_only(),
            privileged: false,
        };
        Ok(Self::new(
            global,
            Box::new(move |actual| (actual == uid).then_some(caller)),
        ))
    }

    /// Observation can cover only a key already modeled and readable in
    /// this immutable session. This grants no mutation or notification.
    pub(crate) fn can_observe_global(&self, uid: u32, name: &str) -> bool {
        self.global.covers(name) && self.enforce_readable(uid, Table::Global, name).is_ok()
    }

    /// `ANDROID_ID` of the one app of this session. r1 derives it from a key
    /// of the user and the signer of the app. Here the secret is the identity
    /// of the data volume, so it lasts as long as the data of the app, and no
    /// two installations share it.
    pub(crate) fn identify(&mut self, volume: &[u8; 16], package: &str) {
        let source = [b"aether android_id 1\0", &volume[..], package.as_bytes()].concat();
        let digest = crate::shared::algorithms::digest::sha256_hex(&source);
        self.secure.set(ANDROID_ID, &digest[..16]);
    }

    fn keys(&self, table: Table) -> &Keys {
        self.keys[table as usize].get_or_init(|| match table {
            Table::Global => Keys::global(),
            Table::System => Keys::system(),
            Table::Secure => Keys::secure(),
        })
    }

    /// `enforceSettingReadable`.
    fn enforce_readable(&self, uid: u32, table: Table, name: &str) -> Result<(), Refusal> {
        if uid % PER_USER_RANGE < FIRST_APPLICATION_UID {
            return Ok(());
        }
        let caller = (self.callers)(uid).ok_or_else(|| unanswered(format!("caller uid {uid}")))?;
        if caller.privileged {
            return Ok(());
        }
        if !caller.test_only {
            match self.keys(table).get(name) {
                Some(Key {
                    readable: false, ..
                }) => {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        format!(
                            "Settings key: <{name}> is not readable. From S+, settings keys annotated with @hide are restricted to system_server and system apps only, unless they are annotated with @Readable."
                        ),
                    ));
                }
                Some(Key {
                    max_target_sdk: Some(max),
                    ..
                }) if caller.target_sdk > max => {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        format!(
                            "Settings key: <{name}> is only readable to apps with targetSdkVersion lower than or equal to: {max}"
                        ),
                    ));
                }
                _ => {}
            }
        }
        if name == MULTI_SIM_DATA_CALL && caller.target_sdk >= 31 {
            return Err(unanswered(format!("{name} needs a permission check")));
        }
        Ok(())
    }

    fn call(&mut self, call: &Call<'_>) -> Result<Parcel, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(DESCRIPTOR).map_err(|_| {
            Refusal::Exception(
                EX_SECURITY,
                "Binder invocation to an incorrect interface".into(),
            )
        })?;
        // AttributionSourceState: the provider reads the calling uid from
        // Binder, never from the attribution.
        let size = usize::try_from(request.i32().map_err(malformed)?)
            .ok()
            .and_then(|size| size.checked_sub(4))
            .ok_or_else(|| malformed(io::ErrorKind::InvalidData.into()))?;
        request.take(size).map_err(malformed)?;
        let authority = request.nullable_string().map_err(malformed)?;
        let method = request.nullable_string().map_err(malformed)?;
        let name = request.nullable_string().map_err(malformed)?;
        let extras = bundle::read(&mut request).map_err(|error| match error.kind() {
            io::ErrorKind::Unsupported => unanswered("extras value type"),
            _ => malformed(error),
        })?;
        if !request.is_empty() {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        // ContentProvider.Transport.validateIncomingAuthority.
        let authority = authority.unwrap_or_default();
        if authority != AUTHORITY {
            return Err(Refusal::Exception(
                EX_SECURITY,
                format!(
                    "The authority {authority} does not match the one of the contentProvider: {AUTHORITY}"
                ),
            ));
        }
        if call.uid / PER_USER_RANGE != 0 {
            return Err(unanswered(format!("user {}", call.uid / PER_USER_RANGE)));
        }
        let method = method.unwrap_or_default();
        if method == "LIST_config" && name.is_none() && (self.callers)(call.uid).is_some() {
            let (prefix, tracking) = extras
                .as_deref()
                .and_then(config_request)
                .ok_or_else(|| unanswered("config prefix"))?;
            // DeviceConfig applies overrides in the consumer. Never return
            // overrides for a namespace the caller cannot read directly.
            let rows = self
                .config
                .prefix(prefix)
                .filter(|(key, _)| {
                    prefix != OVERRIDES
                        || key[OVERRIDES.len()..]
                            .split_once(':')
                            .is_some_and(|(ns, _)| public_namespace(ns))
                })
                .collect();
            #[cfg(feature = "counter-audit")]
            eprintln!(
                "settings-authority: code={} uid={} LIST_config prefix={prefix} tracking={tracking}",
                call.code, call.uid
            );
            return Ok(Self::reply(
                Reply::StringMap(rows),
                tracking
                    .then(|| self.config_generations.track(prefix))
                    .flatten(),
            ));
        }
        if let Some(name) = name.as_deref()
            && let Some(reply) = self.kept_reply(&method, name, extras.as_deref())
        {
            return Ok(reply);
        }
        // `mutateGlobalSetting` and `mutateSecureSetting` ask this first. No app
        // here holds a permission that r1 keeps for the system.
        if matches!(method.as_str(), "PUT_global" | "PUT_secure") {
            #[cfg(feature = "counter-audit")]
            eprintln!("settings-authority: refused {method} of {name:?}");
            return Err(Refusal::Exception(
                EX_SECURITY,
                "Permission denial, must have one of: \
                 [android.permission.WRITE_SECURE_SETTINGS]"
                    .into(),
            ));
        }
        let table = Table::of(&method).ok_or_else(|| unanswered(format!("method {method}")))?;
        let name = name.ok_or_else(|| unanswered("null name"))?;
        self.enforce_readable(call.uid, table, &name)?;
        let tracking = extras
            .as_ref()
            .is_some_and(|extras| extras.iter().any(|(key, _)| key == TRACK_GENERATION));
        self.value_reply(table, &name, tracking)
    }

    /// `packageValueForCallResult`. Borrow the immutable row once, including
    /// for identity and index selection, while publishing to a separate registry.
    fn value_reply(&mut self, table: Table, name: &str, tracking: bool) -> Result<Parcel, Refusal> {
        let store = match table {
            Table::Global => &self.global,
            Table::System => &self.system,
            Table::Secure => &self.secure,
        };
        let covered = store.covers(name);
        let identity = table == Table::Secure && name == ANDROID_ID;
        let value = if covered || identity {
            store.get(name)
        } else {
            None
        };
        if identity && value.is_none() {
            return Err(unanswered("android_id needs a per-app identity"));
        }
        // The caller chose the name, so only a declared key is logged.
        if !covered {
            return Err(unanswered(match self.keys(table).get(name) {
                Some(_) => format!("unmodelled initial {table:?} setting {name}"),
                None => format!("unmodelled initial {table:?} setting"),
            }));
        }
        let predefined = tracking && (value.is_some() || self.keys(table).get(name).is_some());
        let key = if predefined { name } else { UNSET };
        let tracker = tracking
            .then(|| self.generations.as_mut()?[table as usize].track(key))
            .flatten();
        Ok(Self::reply(Reply::String(value), tracker))
    }

    fn reply(value: Reply<'_>, tracker: Option<(usize, i32, generation::Region)>) -> Parcel {
        let mut entries = Vec::with_capacity(if tracker.is_some() { 4 } else { 1 });
        entries.push((VALUE, value));
        let mut region = None;
        if let Some((index, generation, exported)) = tracker {
            entries.push((TRACK_GENERATION, Reply::IntArray));
            entries.push((GENERATION_INDEX, Reply::Integer(index as i32)));
            entries.push((GENERATION, Reply::Integer(generation)));
            region = Some(exported);
        }
        let mut reply = Writer::default();
        reply.i32(0);
        let offsets = bundle::write(&mut reply, entries);
        let mut parcel = Parcel::new(reply.bytes, offsets);
        if let Some((label, file)) = region {
            parcel.file = Some(file);
            parcel.region = Some(SharedRegion::Settings(label));
        }
        parcel
    }
}

impl Service for SettingsAuthority {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        if self.reply_flags(call.node, call.code) == STATUS_CODE {
            eprintln!(
                "settings-authority: unknown code={} uid={}",
                call.code, call.uid
            );
            return Parcel::new(UNKNOWN_TRANSACTION.to_le_bytes().to_vec(), Vec::new());
        }
        let mut reply = Writer::default();
        let refusal = match call.code {
            PING => None,
            INTERFACE => {
                reply.string(DESCRIPTOR);
                None
            }
            CALL => match self.call(call) {
                Ok(parcel) => return parcel,
                Err(refusal) => Some(refusal),
            },
            // r1 opens only the ringtone caches, and no ringtone is cached.
            OPEN_FILE | OPEN_ASSET_FILE | OPEN_TYPED_ASSET_FILE => Some(Refusal::Database(
                DB_FILE_NOT_FOUND,
                "Direct file access no longer supported; ringtone playback is available \
                 through android.media.Ringtone"
                    .into(),
            )),
            code => Some(unanswered(format!("code {code}"))),
        };
        match refusal {
            None => {}
            Some(Refusal::Exception(exception, reason)) => {
                eprintln!(
                    "settings-authority: refused code={} uid={} exception={exception}",
                    call.code, call.uid
                );
                reply.i32(exception).string(&reason).i32(0);
            }
            Some(Refusal::Database(code, reason)) => {
                eprintln!(
                    "settings-authority: unanswered code={} uid={} reason={reason:?}",
                    call.code, call.uid
                );
                reply.i32(code).string(&reason);
            }
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    fn oneway(&mut self, call: &Call<'_>) {
        let kind = if ONEWAY_CODES.contains(&call.code) {
            "unanswered"
        } else {
            "unknown"
        };
        eprintln!(
            "settings-authority: {kind} oneway code={} uid={}",
            call.code, call.uid
        );
    }

    fn reply_flags(&self, node: u64, code: u32) -> u32 {
        if node == NODE && (PROVIDER_CODES.contains(&code) || matches!(code, PING | INTERFACE)) {
            0
        } else {
            STATUS_CODE
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::{captured_provider, exchanges};
