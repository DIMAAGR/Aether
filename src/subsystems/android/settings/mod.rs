//! The QuickCore settings authority (AET-169 G8): the `settings` content
//! provider as a host Binder service, read-only. It answers
//! `IContentProvider.call` with `GET_global` the way r1 `SettingsProvider`
//! does, from the image's tables, with generation tracking.
//!
//! What it cannot answer faithfully is refused with the
//! `UnsupportedOperationException` `DatabaseUtils` writes, and logged as
//! `unanswered` so the regime manifest and stage D count it: every write,
//! the secure and system tables, the config table and the other provider
//! codes. Instant apps are not admitted, so their allowlist is not modelled.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]
mod bundle;
mod table;

use crate::subsystems::android::binder::{
    Parcel, STATUS_CODE, SharedRegion,
    host_service::{Call, NODE, Service},
    wire::{Reader, Writer},
};
use bundle::Reply;
use std::{collections::BTreeMap, fs::File, io, sync::Arc};
pub(crate) use table::Store;
use table::{Key, Keys};

pub(crate) const DESCRIPTOR: &str = "android.content.IContentProvider";
const AUTHORITY: &str = "settings";
/// `IContentProvider.CALL_TRANSACTION`.
const CALL: u32 = 21;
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
const DB_ILLEGAL_ARGUMENT: i32 = 2;
const DB_UNSUPPORTED_OPERATION: i32 = 3;
const GET_GLOBAL: &str = "GET_global";
const TRACK_GENERATION: &str = "_track_generation";
const GENERATION_INDEX: &str = "_generation_index";
const GENERATION: &str = "_generation";
const VALUE: &str = "value";
/// `GenerationRegistry.DEFAULT_MAP_KEY_FOR_UNSET_SETTINGS`.
const UNSET: &str = "";
/// `MemoryIntArray.getMaxSize()`.
const GENERATION_SLOTS: usize = 1024;
/// `Settings.Global.MULTI_SIM_DATA_CALL_SUBSCRIPTION`, which r1 also gates
/// on `READ_PRIVILEGED_PHONE_STATE` from target SDK 31.
const MULTI_SIM_DATA_CALL: &str = "multi_sim_data_call";
const FIRST_APPLICATION_UID: u32 = 10000;
const PER_USER_RANGE: u32 = 100_000;

/// What `enforceSettingReadable` reads of the calling app.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Caller {
    pub(crate) target_sdk: i32,
    /// `ApplicationInfo.FLAG_TEST_ONLY`.
    pub(crate) test_only: bool,
    /// `isSystemApp() || isSignedWithPlatformKey()`.
    pub(crate) privileged: bool,
}

/// The global table's `MemoryIntArray`: the region exported to the app and
/// the index each key was given. `GenerationRegistry` gives a predefined or
/// set key its own index, from the first free slot, and every other unset
/// key the shared `""` index.
pub(crate) struct Generations {
    /// The region's label and its read-only descriptor. Without one, r1
    /// answers with no generation data, as when the store is at capacity.
    pub(crate) region: Option<([u8; 36], Arc<File>)>,
    values: Vec<i32>,
    indices: BTreeMap<String, usize>,
}

impl Generations {
    pub(crate) fn new(region: Option<([u8; 36], Arc<File>)>) -> Self {
        Self {
            region,
            values: vec![0; GENERATION_SLOTS],
            indices: BTreeMap::new(),
        }
    }

    /// `getKeyIndexLocked` with `createIfNotExist`.
    fn index(&mut self, key: &str) -> Option<usize> {
        if let Some(&index) = self.indices.get(key) {
            return Some(index);
        }
        let index = self.values.iter().position(|&value| value == 0)?;
        self.values[index] = 1;
        self.indices.insert(key.into(), index);
        Some(index)
    }
}

pub(crate) struct SettingsAuthority {
    pub(crate) global: Store,
    pub(crate) generations: Generations,
    /// The admitted app with this uid, as `getCallingApplicationInfoOrThrow`
    /// would find it.
    pub(crate) callers: Box<dyn Fn(u32) -> Option<Caller> + Send>,
    keys: Keys,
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

impl SettingsAuthority {
    pub(crate) fn new(
        global: Store,
        generations: Generations,
        callers: Box<dyn Fn(u32) -> Option<Caller> + Send>,
    ) -> Self {
        Self {
            global,
            generations,
            callers,
            keys: Keys::global(),
        }
    }

    /// `enforceSettingReadable` for the global table.
    fn enforce_readable(&self, uid: u32, name: &str) -> Result<(), Refusal> {
        if uid % PER_USER_RANGE < FIRST_APPLICATION_UID {
            return Ok(());
        }
        let caller = (self.callers)(uid).ok_or_else(|| unanswered(format!("caller uid {uid}")))?;
        if caller.privileged {
            return Ok(());
        }
        if !caller.test_only {
            match self.keys.get(name) {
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
        if method != GET_GLOBAL {
            return Err(unanswered(format!("method {method}")));
        }
        let name = name.ok_or_else(|| unanswered("null name"))?;
        self.enforce_readable(call.uid, &name)?;
        let tracking = extras
            .as_ref()
            .is_some_and(|extras| extras.iter().any(|(key, _)| key == TRACK_GENERATION));
        Ok(self.global_reply(&name, tracking))
    }

    /// `packageValueForCallResult` for the global table.
    fn global_reply(&mut self, name: &str, tracking: bool) -> Parcel {
        let value = self.global.get(name);
        let mut entries = vec![(VALUE, Reply::String(value))];
        let mut region = None;
        if tracking && let Some(exported) = self.generations.region.clone() {
            let key = if value.is_some() || self.keys.get(name).is_some() {
                name
            } else {
                UNSET
            };
            if let Some(index) = self.generations.index(key) {
                entries.push((TRACK_GENERATION, Reply::IntArray));
                entries.push((GENERATION_INDEX, Reply::Integer(index as i32)));
                entries.push((GENERATION, Reply::Integer(self.generations.values[index])));
                region = Some(exported);
            }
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
