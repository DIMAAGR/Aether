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

use crate::core::constants::android::binder::{INTERFACE, PING, UNKNOWN_TRANSACTION};
use crate::core::constants::android::identity::{FIRST_APPLICATION_UID, PER_USER_RANGE};
use crate::core::constants::android::parcel::EX_SECURITY;
use crate::core::constants::android::provider::{
    DB_ILLEGAL_ARGUMENT, DB_UNSUPPORTED_OPERATION, OPEN_ASSET_FILE, OPEN_FILE,
    OPEN_TYPED_ASSET_FILE,
};
pub(crate) use request::{tracked_config_request, tracked_textclassifier_request};

pub(crate) mod core_settings;
mod generation;
mod table;

mod request;
mod retained;

pub(super) use request::public_namespace;
use request::unanswered;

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

pub(crate) use crate::core::constants::android::interfaces::CONTENT_PROVIDER as DESCRIPTOR;
const AUTHORITY: &str = "settings";
/// `IContentProvider.CALL_TRANSACTION`.
use crate::core::constants::android::provider::CALL;
/// Two-way `IContentProvider` codes r1 `ContentProviderNative` dispatches.
const PROVIDER_CODES: [u32; 17] = [
    1, 2, 3, 4, 10, 13, 14, 15, 20, 21, 22, 23, 24, 25, 26, 27, 28,
];
/// The `*_ASYNC_TRANSACTION` codes, one-way.
const ONEWAY_CODES: [u32; 4] = [29, 30, 31, 32];
/// `DatabaseUtils.writeExceptionToParcel` codes.
use crate::core::constants::android::provider::DB_FILE_NOT_FOUND;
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

enum Refusal {
    /// `Parcel.writeException`.
    Exception(i32, String),
    /// `DatabaseUtils.writeExceptionToParcel` of a mapped exception.
    Database(i32, String),
}

const OVERRIDES: &str = "device_config_overrides/";

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::{captured_provider, exchanges};
