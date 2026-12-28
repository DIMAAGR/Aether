//! Host `IPackageInstaller` and `IPackageInstallerSession` (AET-205 Phase 2b).
//!
//! Transaction codes and parcel layouts follow `android-15.0.0_r1`:
//! - `IPackageManager.getPackageInstaller` = `137`
//! - `IPackageInstaller.aidl` (`d84b0f1583230792`)
//! - `IPackageInstallerSession.aidl` (`f7fdf3ef375a1c8a`)
//! - `IPackageInstallerCallback.aidl` (`115123f1c8f195ab`)
//!
//! First installs are never silent: once staged and verified as valid APK
//! archive(s), `commit` gives the app the intent that opens the question, as r1
//! does. That intent leads to **Aether Installer**, and to the settings first
//! when the user has not allowed this source.
use super::{
    file_bridge::FileBridge,
    handoff::{START_ABORTED, START_INTENT_NOT_RESOLVED},
    *,
};
use crate::android::binder::bundle::{self, Extra, PrivateExtras, Reply};
use crate::shared::algorithms::digest::sha256_stream_hex;
use std::{
    collections::BTreeMap,
    fs::{DirBuilder, OpenOptions, Permissions},
    io::Seek,
    os::unix::fs::{DirBuilderExt, FileExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

// Keep disjoint from `neighbors::providers::FIRST_LINK_NODE` (`1 << 35`).
pub(super) const PACKAGE_INSTALLER_NODE: u64 = 1 << 36;
pub(super) const FIRST_SESSION_NODE: u64 = PACKAGE_INSTALLER_NODE + 1;
const SESSION_NODE_RANGE: u64 = 1_000_000;

/// True iff `(node, code)` addresses `IPackageInstallerSession.write`.
pub(crate) fn is_session_write(node: u64, code: u32) -> bool {
    code == WRITE && (FIRST_SESSION_NODE..FIRST_SESSION_NODE + SESSION_NODE_RANGE).contains(&node)
}
const MAX_SESSIONS: usize = 32;
const MAX_CALLBACKS: usize = 16;
const MAX_SPLITS: usize = 64;
const MAX_SPLIT_BYTES: u64 = 1 << 30;
const STAGING_PREFIX: &str = "aether-pi-";

pub(super) const GET_PACKAGE_INSTALLER: u32 = 137;
const INSTALLER_DESCRIPTOR: &str = "android.content.pm.IPackageInstaller";
const SESSION_DESCRIPTOR: &str = "android.content.pm.IPackageInstallerSession";
const CALLBACK_DESCRIPTOR: &str = "android.content.pm.IPackageInstallerCallback";

// IPackageInstaller, android-15.0.0_r1.
const CREATE_SESSION: u32 = 1;
const UPDATE_SESSION_APP_ICON: u32 = 2;
const UPDATE_SESSION_APP_LABEL: u32 = 3;
const ABANDON_SESSION: u32 = 4;
const OPEN_SESSION: u32 = 5;
const GET_SESSION_INFO: u32 = 6;
const GET_ALL_SESSIONS: u32 = 7;
const GET_MY_SESSIONS: u32 = 8;
const GET_STAGED_SESSIONS: u32 = 9;
const REGISTER_CALLBACK: u32 = 10;
const UNREGISTER_CALLBACK: u32 = 11;

// IPackageInstallerCallback, android-15.0.0_r1 (oneway).
const ON_SESSION_CREATED: u32 = 1;
const ON_SESSION_ACTIVE_CHANGED: u32 = 3;
const ON_SESSION_PROGRESS_CHANGED: u32 = 4;
const ON_SESSION_FINISHED: u32 = 5;

// IPackageInstallerSession, android-15.0.0_r1.
const SET_CLIENT_PROGRESS: u32 = 1;
const ADD_CLIENT_PROGRESS: u32 = 2;
const GET_NAMES: u32 = 3;
const OPEN_WRITE: u32 = 4;
const OPEN_READ: u32 = 5;
const WRITE: u32 = 6;
const REMOVE_SPLIT: u32 = 10;
const CLOSE: u32 = 11;
const COMMIT: u32 = 12;
const ABANDON: u32 = 14;
const SEAL: u32 = 15;
const IS_MULTI_PACKAGE: u32 = 20;
const GET_CHILD_SESSION_IDS: u32 = 21;
const GET_PARENT_SESSION_ID: u32 = 24;
const IS_STAGED: u32 = 25;
const GET_INSTALL_FLAGS: u32 = 26;
const REQUEST_USER_PREAPPROVAL: u32 = 27;
const IS_APP_ENABLED_PERSISTENT: u32 = 28;
const IS_REQUEST_UPDATE_OWNERSHIP: u32 = 29;

pub(super) const MODE_FULL_INSTALL: i32 = 1;
pub(super) const MODE_INHERIT_EXISTING: i32 = 2;

const STATUS_PENDING_USER_ACTION: i32 = -1;
pub(super) const STATUS_SUCCESS: i32 = 0;
pub(super) const STATUS_FAILURE_BLOCKED: i32 = 2;
pub(super) const STATUS_FAILURE_ABORTED: i32 = 3;
pub(super) const STATUS_FAILURE_INVALID: i32 = 4;
pub(super) const STATUS_FAILURE_INCOMPATIBLE: i32 = 7;

pub(super) const USER_ACTION_NOT_REQUIRED: i32 = 2;
const UPDATE_PACKAGES_WITHOUT_USER_ACTION: &str =
    "android.permission.UPDATE_PACKAGES_WITHOUT_USER_ACTION";
const SOURCE_METADATA_FILE: &str = ".aether-source.json";

const EXTRA_SESSION_ID: &str = "android.content.pm.extra.SESSION_ID";
const EXTRA_STATUS: &str = "android.content.pm.extra.STATUS";
const EXTRA_STATUS_MESSAGE: &str = "android.content.pm.extra.STATUS_MESSAGE";
const EXTRA_PACKAGE_NAME: &str = "android.content.pm.extra.PACKAGE_NAME";
const CONFIRM_INSTALL: &str = "android.content.pm.action.CONFIRM_INSTALL";
const INSTALLER_PACKAGE: &str = "com.android.packageinstaller";
const REJECTED: &str = "INSTALL_FAILED_ABORTED: User rejected permissions";
const EXTRA_LEGACY_STATUS: &str = "android.content.pm.extra.LEGACY_STATUS";
const EXTRA_PRE_APPROVAL: &str = "android.content.pm.extra.PRE_APPROVAL";
/// `PackageManager.INSTALL_FAILED_PRE_APPROVAL_NOT_AVAILABLE`.
const PRE_APPROVAL_NOT_AVAILABLE: i32 = -129;

/// Eligibility rules for silent updates (`UPDATE_PACKAGES_WITHOUT_USER_ACTION`)
/// per Android 15 r1 and ADR 107. First installations are never silent.
#[allow(clippy::too_many_arguments)]
pub(super) fn silent_update_eligible(
    caller_declares_request_install: bool,
    caller_declares_update_without_action: bool,
    user_allowed_unknown_sources: bool,
    target_already_installed: bool,
    same_installer_or_update_owner: bool,
    same_signature: bool,
    require_user_action: i32,
    caller_target_sdk: i32,
) -> bool {
    caller_declares_request_install
        && caller_declares_update_without_action
        && user_allowed_unknown_sources
        && target_already_installed
        && same_installer_or_update_owner
        && same_signature
        && require_user_action == USER_ACTION_NOT_REQUIRED
        && caller_target_sdk >= 31
}

/// Builds an Android `Bundle` carrying `PackageInstaller` status extras for
/// `IntentSender` delivery (`Intent.fillIn`).
pub(super) fn status_fill_intent(
    session_id: i32,
    status: i32,
    message: Option<&str>,
    package_name: Option<&str>,
    preapproval: Option<i32>,
) -> Option<Intent> {
    const BUNDLE_MAGIC: i32 = 0x4C44_4E42;
    const VAL_STRING: i32 = 0;
    const VAL_INTEGER: i32 = 1;
    const VAL_BOOLEAN: i32 = 9;
    let count = 2
        + i32::from(message.is_some())
        + i32::from(package_name.is_some())
        + 2 * i32::from(preapproval.is_some());
    let mut body = Writer::default();
    body.i32(count);
    body.string(EXTRA_SESSION_ID).i32(VAL_INTEGER).i32(session_id);
    body.string(EXTRA_STATUS).i32(VAL_INTEGER).i32(status);
    if let Some(msg) = message {
        body.string(EXTRA_STATUS_MESSAGE).i32(VAL_STRING).string(msg);
    }
    if let Some(pkg) = package_name {
        body.string(EXTRA_PACKAGE_NAME).i32(VAL_STRING).string(pkg);
    }
    if let Some(legacy) = preapproval {
        body.string(EXTRA_LEGACY_STATUS).i32(VAL_INTEGER).i32(legacy);
        body.string(EXTRA_PRE_APPROVAL).i32(VAL_BOOLEAN).i32(1);
    }
    let mut parcel = Writer::default();
    parcel.i32(body.bytes.len() as i32).i32(BUNDLE_MAGIC);
    parcel.bytes.extend_from_slice(&body.bytes);
    let extras = crate::android::binder::bundle::PrivateExtras::read(&mut Reader::new(
        &parcel.bytes,
    ))
    .ok()??;
    Some(Intent {
        extras: Some(extras),
        ..Default::default()
    })
}

/// The same for a session that needs the user, whom `question` leads to.
fn question_fill_intent(session_id: i32, question: &Intent) -> Option<Intent> {
    let mut object = Writer::default();
    object.string("android.content.Intent");
    question.write(&mut object);
    let mut body = Writer::default();
    body.i32(3);
    body.string(EXTRA_SESSION_ID).i32(1).i32(session_id);
    body.string(EXTRA_STATUS).i32(1).i32(STATUS_PENDING_USER_ACTION);
    body.string("android.intent.extra.INTENT").i32(bundle::VAL_PARCELABLE);
    body.i32(i32::try_from(object.bytes.len()).ok()?);
    body.bytes.extend_from_slice(&object.bytes);
    Some(Intent {
        extras: Some(PrivateExtras::of(body.bytes)),
        ..Default::default()
    })
}

#[derive(Clone, Debug, Default)]
pub(super) struct SessionParams {
    mode: i32,
    install_flags: i32,
    install_location: i32,
    install_reason: i32,
    install_scenario: i32,
    size_bytes: i64,
    app_package_name: Option<String>,
    app_label: Option<String>,
    originating_uri: Option<PlainUri>,
    originating_uid: i32,
    referrer_uri: Option<PlainUri>,
    whitelisted_restricted_permissions: Option<Vec<String>>,
    auto_revoke_permissions_mode: i32,
    is_multi_package: bool,
    is_staged: bool,
    force_queryable_override: bool,
    rollback_data_policy: i32,
    rollback_lifetime_millis: i64,
    rollback_impact_level: i32,
    require_user_action: i32,
    package_source: i32,
    application_enabled_setting_persistent: bool,
}

impl SessionParams {
    /// Reads `PackageInstaller.SessionParams.writeToParcel` (`android-15.0.0_r1`).
    fn read(request: &mut Reader<'_>) -> Result<Self, Refusal> {
        if request.i32().map_err(malformed)? == 0 {
            return Err(Refusal::Exception(
                EX_ILLEGAL_ARGUMENT,
                "params must not be null".into(),
            ));
        }
        let mode = request.i32().map_err(malformed)?;
        let install_flags = request.i32().map_err(malformed)?;
        let install_location = request.i32().map_err(malformed)?;
        let install_reason = request.i32().map_err(malformed)?;
        let install_scenario = request.i32().map_err(malformed)?;
        let size_bytes = request.i64().map_err(malformed)?;
        let app_package_name = request.nullable_string().map_err(malformed)?;
        // Read to its end and left out: no launcher shows a session.
        match request.nullable_string().map_err(malformed)?.as_deref() {
            None => {}
            Some("android.graphics.Bitmap") => skip_bitmap(request).map_err(malformed)?,
            Some(_) => return Err(malformed(io::ErrorKind::InvalidData.into())),
        }
        let app_label = request.nullable_string().map_err(malformed)?;
        let originating_uri = PlainUri::read(request)?;
        let originating_uid = request.i32().map_err(malformed)?;
        let referrer_uri = PlainUri::read(request)?;
        let _abi_override = request.nullable_string().map_err(malformed)?;
        let _volume_uuid = request.nullable_string().map_err(malformed)?;
        // mPermissionStates (Map) — only null or empty accepted.
        let map_len = request.i32().map_err(malformed)?;
        if map_len > 0 {
            return Err(unanswered("SessionParams.mPermissionStates"));
        }
        if map_len < -1 {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        let whitelisted_restricted_permissions = read_string_list(request)?;
        let auto_revoke_permissions_mode = request.i32().map_err(malformed)?;
        let _installer_package_name = request.nullable_string().map_err(malformed)?;
        let is_multi_package = request.i32().map_err(malformed)? != 0;
        let is_staged = request.i32().map_err(malformed)? != 0;
        let force_queryable_override = request.i32().map_err(malformed)? != 0;
        let _required_installed_version_code = request.i64().map_err(malformed)?;
        // dataLoaderParams (DataLoaderParamsParcel)
        if request.nullable_string().map_err(malformed)?.is_some() {
            return Err(unanswered("SessionParams.dataLoaderParams"));
        }
        let rollback_data_policy = request.i32().map_err(malformed)?;
        let rollback_lifetime_millis = request.i64().map_err(malformed)?;
        let rollback_impact_level = request.i32().map_err(malformed)?;
        let require_user_action = request.i32().map_err(malformed)?;
        let package_source = request.i32().map_err(malformed)?;
        let application_enabled_setting_persistent = request.i32().map_err(malformed)? != 0;
        let _development_install_flags = request.i32().map_err(malformed)?;
        let _unarchive_id = request.i32().map_err(malformed)?;
        let _dexopt_compiler_filter = request.nullable_string().map_err(malformed)?;
        Ok(Self {
            mode,
            install_flags,
            install_location,
            install_reason,
            install_scenario,
            size_bytes,
            app_package_name,
            app_label,
            originating_uri,
            originating_uid,
            referrer_uri,
            whitelisted_restricted_permissions,
            auto_revoke_permissions_mode,
            is_multi_package,
            is_staged,
            force_queryable_override,
            rollback_data_policy,
            rollback_lifetime_millis,
            rollback_impact_level,
            require_user_action,
            package_source,
            application_enabled_setting_persistent,
        })
    }
}

/// An icon has no HDR part, which would be another picture.
fn no_gainmap(request: &mut Reader<'_>) -> io::Result<()> {
    if request.i32()? != 0 {
        return Err(io::ErrorKind::Unsupported.into());
    }
    Ok(())
}

/// `Bitmap.writeToParcel`. Pixels in shared memory were withheld on the way,
/// and their descriptor is zeros here.
fn skip_bitmap(request: &mut Reader<'_>) -> io::Result<()> {
    const IN_PLACE: i32 = 0;
    const FILE_OBJECT: usize = 24;
    let array = |request: &mut Reader<'_>| -> io::Result<()> {
        if let Ok(length) = usize::try_from(request.i32()?) {
            let padded = length.checked_next_multiple_of(4).ok_or(io::ErrorKind::InvalidData)?;
            request.take(padded)?;
        }
        Ok(())
    };
    request.take(12)?; // mutable, color type and alpha type
    array(request)?; // color space
    request.take(16)?; // width, height, row bytes and density
    if request.i32()? == IN_PLACE {
        array(request)?;
        return no_gainmap(request);
    }
    request.take(4)?; // size
    if request.i32()? != 0 {
        request.take(4 + FILE_OBJECT)?;
    }
    no_gainmap(request)
}

/// `PreapprovalDetails.writeToParcel`: what a store says the app will be.
fn read_preapproval_details(request: &mut Reader<'_>) -> io::Result<()> {
    const PLAIN: i32 = 1;
    const HAS_ICON: i32 = 1;
    let missing = || io::Error::from(io::ErrorKind::InvalidData);
    if request.i32()? != 1 {
        return Err(missing());
    }
    if request.i32()? & HAS_ICON != 0 {
        skip_bitmap(request)?;
    }
    if request.i32()? != PLAIN {
        return Err(io::ErrorKind::Unsupported.into());
    }
    for _ in ["label", "locale", "package"] {
        request.string8()?.ok_or_else(missing)?;
    }
    Ok(())
}

/// A `Uri` as `writeParcelable` has it, told back as it came.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PlainUri {
    class: String,
    kind: i32,
    text: String,
}

impl PlainUri {
    fn read(request: &mut Reader<'_>) -> Result<Option<Self>, Refusal> {
        let Some(class) = request.nullable_string().map_err(malformed)? else {
            return Ok(None);
        };
        let kind = request.i32().map_err(malformed)?;
        let text = request.string8().map_err(malformed)?;
        match text {
            Some(text) if class.starts_with("android.net.Uri$") && (1..=3).contains(&kind) => {
                Ok(Some(Self { class, kind, text }))
            }
            _ => Err(malformed(io::ErrorKind::InvalidData.into())),
        }
    }

    fn write(uri: Option<&Self>, reply: &mut Writer) {
        match uri {
            Some(uri) => reply.string(&uri.class).i32(uri.kind).string8(Some(&uri.text)),
            None => reply.i32(-1),
        };
    }
}

fn read_string_list(request: &mut Reader<'_>) -> Result<Option<Vec<String>>, Refusal> {
    let count = request.i32().map_err(malformed)?;
    if count == -1 {
        return Ok(None);
    }
    if !(0..=128).contains(&count) {
        return Err(malformed(io::ErrorKind::InvalidData.into()));
    }
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        out.push(request.string().map_err(malformed)?);
    }
    Ok(Some(out))
}

fn write_nullable_string(reply: &mut Writer, value: Option<&str>) {
    match value {
        Some(text) => {
            reply.string(text);
        }
        None => {
            reply.i32(-1);
        }
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis().min(i64::MAX as u128) as i64)
}

/// Validates a split APK name inside a session staging directory.
/// Rejects path traversal, slashes, hidden names, control characters and long names.
pub(super) fn validate_split_name(name: &str) -> Result<(), Refusal> {
    // Without a slash, dots inside a name lead nowhere.
    let ok = !name.is_empty()
        && name.len() <= 255
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if ok {
        Ok(())
    } else {
        Err(Refusal::Exception(
            EX_ILLEGAL_ARGUMENT,
            format!("Invalid APK split name: {name:?}"),
        ))
    }
}

fn is_zip_archive(file: &File) -> io::Result<bool> {
    let mut magic = [0u8; 4];
    Ok(file.read_at(&mut magic, 0)? == 4 && &magic == b"PK\x03\x04")
}

/// What the app gets of a staged file.
enum Handed {
    Reading(File),
    Bridge(File),
}

struct Session {
    id: i32,
    node: u64,
    installer_package: String,
    installer_attribution_tag: Option<String>,
    installer_uid: u32,
    params: SessionParams,
    created_millis: i64,
    progress: f32,
    sealed: bool,
    active: bool,
    committed: bool,
    /// Its question is with the app, which opens it.
    asked: bool,
    failed: bool,
    error_code: i32,
    error_message: Option<String>,
    status_receiver: Option<u64>,
    staging: PathBuf,
    /// The Aether Installer has the files. It removes them when it closes.
    kept: bool,
    /// SHA-256 of the APK that the Aether Installer got.
    digest: Option<String>,
    splits: BTreeMap<String, u64>,
    /// The streams that the app opened and may still write to.
    bridges: Vec<FileBridge>,
}

impl Session {
    fn create(
        id: i32,
        installer_package: String,
        installer_attribution_tag: Option<String>,
        installer_uid: u32,
        params: SessionParams,
        parent: &Path,
    ) -> io::Result<Self> {
        let mut entropy = [0u8; 12];
        crate::platforms::process::entropy(&mut entropy)?;
        let hex: String = entropy.iter().map(|b| format!("{b:02x}")).collect();
        let staging = parent.join(format!("{STAGING_PREFIX}{id}-{hex}"));
        DirBuilder::new().mode(0o700).create(&staging)?;
        Ok(Self {
            id,
            node: FIRST_SESSION_NODE + u64::try_from(id).unwrap_or(0),
            installer_package,
            installer_attribution_tag,
            installer_uid,
            params,
            created_millis: now_millis(),
            progress: 0.0,
            sealed: false,
            active: true,
            committed: false,
            asked: false,
            failed: false,
            error_code: 0,
            error_message: None,
            status_receiver: None,
            staging,
            kept: false,
            digest: None,
            splits: BTreeMap::new(),
            bridges: Vec::new(),
        })
    }

    fn write_info(&self, reply: &mut Writer) {
        // Exact field order of PackageInstaller.SessionInfo.writeToParcel (android-15.0.0_r1).
        reply.i32(self.id).i32(0); // sessionId, userId
        reply.string(&self.installer_package);
        write_nullable_string(reply, self.installer_attribution_tag.as_deref());
        // resolvedBaseCodePath (never expose host filesystem path to guest)
        write_nullable_string(reply, None);
        reply.f32(self.progress);
        reply.i32(i32::from(self.sealed)).i32(i32::from(self.active));
        reply
            .i32(self.params.mode)
            .i32(self.params.install_reason)
            .i32(self.params.install_scenario)
            .i64(self.params.size_bytes);
        write_nullable_string(reply, self.params.app_package_name.as_deref());
        reply.i32(-1); // appIcon = null
        write_nullable_string(reply, self.params.app_label.as_deref());
        reply.i32(self.params.install_location);
        PlainUri::write(self.params.originating_uri.as_ref(), reply);
        reply.i32(self.params.originating_uid);
        PlainUri::write(self.params.referrer_uri.as_ref(), reply);
        reply.i32(-1); // grantedRuntimePermissions = null
        match &self.params.whitelisted_restricted_permissions {
            Some(list) => {
                reply.i32(list.len() as i32);
                for item in list {
                    reply.string(item);
                }
            }
            None => {
                reply.i32(-1);
            }
        }
        reply
            .i32(self.params.auto_revoke_permissions_mode)
            .i32(self.params.install_flags)
            .i32(i32::from(self.params.is_multi_package))
            .i32(i32::from(self.params.is_staged))
            .i32(i32::from(self.params.force_queryable_override))
            .i32(-1) // parentSessionId = INVALID_ID
            .i32(0) // childSessionIds = []
            .i32(0) // isSessionApplied
            .i32(i32::from(self.sealed && !self.failed)) // isSessionReady
            .i32(i32::from(self.failed)) // isSessionFailed
            .i32(self.error_code);
        write_nullable_string(reply, self.error_message.as_deref());
        reply
            .i32(i32::from(self.committed))
            .i32(0) // isPreapprovalRequested
            .i32(self.params.rollback_data_policy)
            .i64(self.params.rollback_lifetime_millis)
            .i32(self.params.rollback_impact_level)
            .i64(self.created_millis)
            .i32(self.params.require_user_action)
            .i32(self.installer_uid as i32)
            .i32(self.params.package_source)
            .i32(i32::from(self.params.application_enabled_setting_persistent))
            .i32(0); // pendingUserActionReason
    }

    fn read_only(&self) -> io::Result<()> {
        for entry in std::fs::read_dir(&self.staging)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                std::fs::set_permissions(entry.path(), Permissions::from_mode(0o400))?;
            }
        }
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if !self.kept {
            let _ = std::fs::remove_dir_all(&self.staging);
        }
    }
}

/// Validates a multi-split APK set staged in a session:
/// - Every entry must parse as a valid APK with a verified v2/v3 signature;
/// - Exactly one entry must be the base APK (no `split` attribute) and every
///   other entry must declare a distinct non-empty `split` name;
/// - All APKs must share the exact same `package`, `versionCode`, and signer set.
///
/// Returns the digest of the set, which an installation then shows.
fn validate_split_set(staging: &Path, names: &[(String, u64)]) -> Result<String, String> {
    let mut base = String::new();
    let mut splits = std::collections::BTreeMap::new();
    let mut base_count = 0usize;
    let mut expected_pkg: Option<String> = None;
    let mut expected_code: Option<i64> = None;
    let mut expected_signers: Option<Vec<String>> = None;

    for (name, _) in names {
        let bytes = std::fs::read(staging.join(name))
            .map_err(|e| format!("Failed to read staged APK {name}: {e}"))?;
        let inventory = crate::android::package::inspect(&bytes)
            .map_err(|e| format!("Invalid APK {name}: {e}"))?;
        let sig_signers = split_signers(&bytes, name)?;
        let m = &inventory.manifest;
        match &m.split {
            None => {
                base_count += 1;
                base = inventory.sha256;
            }
            Some(split) if !split.is_empty() => {
                if splits.insert(split.clone(), inventory.sha256).is_some() {
                    return Err(format!("Duplicate split name {split:?} in session"));
                }
            }
            Some(_) => return Err(format!("Empty split name in {name}")),
        }
        match &expected_pkg {
            None => expected_pkg = Some(m.package.clone()),
            Some(pkg) if pkg != &m.package => {
                return Err(format!(
                    "Split package mismatch: expected {pkg}, got {} in {name}",
                    m.package
                ));
            }
            _ => {}
        }
        match expected_code {
            None => expected_code = m.version_code,
            Some(code) if m.version_code != Some(code) => {
                return Err(format!(
                    "Split versionCode mismatch in {name}: expected {code}, got {:?}",
                    m.version_code
                ));
            }
            _ => {}
        }
        match &expected_signers {
            None => expected_signers = Some(sig_signers),
            Some(signers) if signers != &sig_signers => {
                return Err(format!("Split signature mismatch in {name}"));
            }
            _ => {}
        }
    }
    if base_count != 1 {
        return Err(format!(
            "Split APK session requires exactly one base APK, found {base_count}"
        ));
    }
    let splits = splits.iter().map(|(name, digest)| (name.as_str(), digest.as_str()));
    Ok(crate::android::admission::set_digest(&base, splits))
}

#[cfg(feature = "keystore")]
fn split_signers(bytes: &[u8], name: &str) -> Result<Vec<String>, String> {
    let sig = crate::android::package::signature::verify_for_storage(bytes)
        .map_err(|e| format!("Invalid signature in {name}: {e}"))?
        .ok_or_else(|| format!("Split APK {name} requires a v2/v3 signature"))?;
    Ok(sig.signers)
}

#[cfg(not(feature = "keystore"))]
fn split_signers(_bytes: &[u8], name: &str) -> Result<Vec<String>, String> {
    Err(format!(
        "Split APK {name} signature verification requires the keystore feature"
    ))
}

pub(super) fn write_source_metadata(
    staging: &Path,
    installer: &str,
    package_source: i32,
) -> io::Result<()> {
    let source = package_source.clamp(0, 5);
    let escaped = installer.replace('\\', "\\\\").replace('"', "\\\"");
    let body = format!(r#"{{"installer":"{escaped}","package_source":{source}}}"#);
    let path = staging.join(SOURCE_METADATA_FILE);
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o400)
        .open(path)?;
    std::io::Write::write_all(&mut file, body.as_bytes())
}

/// Outcome of `IPackageInstallerSession.commit` for the authority to wire to
/// Aether Installer / Aether Settings.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum CommitOutcome {
    /// Target was already installed by this installer/update owner with compatible
    /// signature and met all Android 15 `UPDATE_PACKAGES_WITHOUT_USER_ACTION` rules.
    UpdatedSilently { id: i32, package: String },
    /// Ready for Aether Installer review (`staging` directory path, kept on success).
    OpenInstaller { id: i32 },
    /// The app has the intent that opens the question.
    NeedsUser { id: i32 },
    /// Terminal failure before leaving the authority.
    Failed {
        id: i32,
        status: i32,
        message: String,
    },
}

#[derive(Default)]
pub(super) struct PackageInstaller {
    sessions: BTreeMap<i32, Session>,
    next_id: i32,
    callbacks: Vec<u32>,
    /// The session that waits for the user to allow its source.
    allowing: Option<i32>,
}

impl PackageInstaller {
    pub(super) fn owns(node: u64) -> bool {
        node == PACKAGE_INSTALLER_NODE
            || (FIRST_SESSION_NODE..FIRST_SESSION_NODE + SESSION_NODE_RANGE).contains(&node)
    }

    pub(super) fn known(node: u64, code: u32) -> bool {
        if matches!(code, PING | INTERFACE) {
            return true;
        }
        if node == PACKAGE_INSTALLER_NODE {
            return matches!(
                code,
                CREATE_SESSION
                    | UPDATE_SESSION_APP_ICON
                    | UPDATE_SESSION_APP_LABEL
                    | ABANDON_SESSION
                    | OPEN_SESSION
                    | GET_SESSION_INFO
                    | GET_ALL_SESSIONS
                    | GET_MY_SESSIONS
                    | GET_STAGED_SESSIONS
                    | REGISTER_CALLBACK
                    | UNREGISTER_CALLBACK
            );
        }
        matches!(
            code,
            SET_CLIENT_PROGRESS
                | ADD_CLIENT_PROGRESS
                | GET_NAMES
                | OPEN_WRITE
                | OPEN_READ
                | WRITE
                | REMOVE_SPLIT
                | CLOSE
                | COMMIT
                | ABANDON
                | SEAL
                | IS_MULTI_PACKAGE
                | GET_CHILD_SESSION_IDS
                | GET_PARENT_SESSION_ID
                | IS_STAGED
                | GET_INSTALL_FLAGS
                | REQUEST_USER_PREAPPROVAL
                | IS_APP_ENABLED_PERSISTENT
                | IS_REQUEST_UPDATE_OWNERSHIP
        )
    }

    /// The folders of the sessions whose end is with the user.
    pub(super) fn awaited(&self) -> Vec<PathBuf> {
        (self.sessions.values())
            .filter(|session| session.kept)
            .map(|session| session.staging.clone())
            .collect()
    }

    fn session_id_for_node(&self, node: u64) -> Option<i32> {
        let offset = node.checked_sub(FIRST_SESSION_NODE)?;
        let id = i32::try_from(offset).ok()?;
        self.sessions.contains_key(&id).then_some(id)
    }

    fn notify(&self, app: &impl App, code: u32, payload: impl Fn(&mut Writer)) {
        for &callback in &self.callbacks {
            let mut w = Writer::default();
            w.interface(CALLBACK_DESCRIPTOR);
            payload(&mut w);
            let _ = app.send(callback, code, Parcel::new(w.bytes, Vec::new()));
        }
    }

    fn write_session_slice(&self, reply: &mut Writer, installer_package: &str) {
        let matching: Vec<&Session> = self
            .sessions
            .values()
            .filter(|s| s.installer_package == installer_package)
            .collect();
        reply.i32(1).i32(matching.len() as i32);
        if !matching.is_empty() {
            reply.string("android.content.pm.PackageInstaller$SessionInfo");
        }
        for session in matching {
            reply.i32(1);
            session.write_info(reply);
        }
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn package_installer_call(
        &mut self,
        call: &Call<'_>,
        input_file: Option<&File>,
    ) -> Parcel {
        if matches!(call.code, PING | INTERFACE) {
            let mut reply = Writer::default();
            if call.code == INTERFACE {
                reply.string(if call.node == PACKAGE_INSTALLER_NODE {
                    INSTALLER_DESCRIPTOR
                } else {
                    SESSION_DESCRIPTOR
                });
            }
            return Parcel::new(reply.bytes, Vec::new());
        }
        let mut reply = Writer::default();
        let mut offsets = Vec::new();
        let mut file_out = None;
        let result = if call.node == PACKAGE_INSTALLER_NODE {
            self.answer_installer(call, &mut reply, &mut offsets)
        } else {
            self.answer_session(call, input_file, &mut reply, &mut offsets, &mut file_out)
        };
        if let Err(Refusal::Exception(exception, reason)) = result {
            eprintln!(
                "package-installer: unanswered node={} code={} exception={exception} reason={reason:?}",
                call.node, call.code
            );
            let mut err = Writer::default();
            err.i32(exception).string(&reason).i32(0);
            return Parcel::new(err.bytes, Vec::new());
        }
        let mut parcel = Parcel::new(reply.bytes, offsets);
        match file_out {
            Some(Handed::Reading(file)) => {
                parcel.file = Some(Arc::new(file));
                parcel.document = true;
            }
            Some(Handed::Bridge(end)) => {
                parcel.file = Some(Arc::new(end));
                parcel.bridge = true;
            }
            None => {}
        }
        parcel
    }

    fn answer_installer(
        &mut self,
        call: &Call<'_>,
        reply: &mut Writer,
        offsets: &mut Vec<u64>,
    ) -> Result<(), Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request
            .interface(INSTALLER_DESCRIPTOR)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        let caller_pkg = self.start.bind.package_name.clone();
        let caller_uid = self.start.uid;
        match call.code {
            CREATE_SESSION => {
                let params = SessionParams::read(&mut request)?;
                let installer_pkg = request.nullable_string().map_err(malformed)?;
                let attr_tag = request.nullable_string().map_err(malformed)?;
                let user_id = request.i32().map_err(malformed)?;
                finish(&request)?;
                if user_id != 0 {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "user outside the admitted session".into(),
                    ));
                }
                if installer_pkg
                    .as_deref()
                    .is_some_and(|name| name != caller_pkg)
                {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "installerPackageName does not match caller".into(),
                    ));
                }
                if !matches!(params.mode, MODE_FULL_INSTALL | MODE_INHERIT_EXISTING) {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        format!("Invalid install mode: {}", params.mode),
                    ));
                }
                if self.installer.sessions.len() >= MAX_SESSIONS {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        "too many active install sessions".into(),
                    ));
                }
                self.installer.next_id = self.installer.next_id.checked_add(1).ok_or_else(|| {
                    Refusal::Exception(EX_ILLEGAL_ARGUMENT, "session id exhausted".into())
                })?;
                let id = self.installer.next_id;
                let session = Session::create(
                    id,
                    caller_pkg,
                    attr_tag,
                    caller_uid,
                    params,
                    &std::env::temp_dir(),
                )
                .map_err(|e| unanswered(format!("create staging dir: {e}")))?;
                self.installer.sessions.insert(id, session);
                self.installer
                    .notify(self.app, ON_SESSION_CREATED, |w| {
                        w.i32(id);
                    });
                reply.i32(0).i32(id);
            }
            UPDATE_SESSION_APP_ICON => {
                let id = request.i32().map_err(malformed)?;
                if request.i32().map_err(malformed)? != 0 {
                    skip_bitmap(&mut request).map_err(malformed)?;
                }
                finish(&request)?;
                self.own_session(id)?;
                reply.i32(0);
            }
            UPDATE_SESSION_APP_LABEL => {
                let id = request.i32().map_err(malformed)?;
                let label = request.nullable_string().map_err(malformed)?;
                finish(&request)?;
                let session = self.own_session_mut(id)?;
                session.params.app_label = label.map(|s| s.chars().take(128).collect());
                reply.i32(0);
            }
            ABANDON_SESSION => {
                let id = request.i32().map_err(malformed)?;
                finish(&request)?;
                self.abandon_session(id)?;
                reply.i32(0);
            }
            OPEN_SESSION => {
                let id = request.i32().map_err(malformed)?;
                finish(&request)?;
                let node = {
                    let session = self.own_session(id)?;
                    if session.committed {
                        return Err(Refusal::Exception(
                            EX_SECURITY,
                            "Session already committed".into(),
                        ));
                    }
                    session.node
                };
                reply.i32(0);
                push_binder(reply, offsets, node);
            }
            GET_SESSION_INFO => {
                let id = request.i32().map_err(malformed)?;
                finish(&request)?;
                reply.i32(0);
                match self
                    .installer
                    .sessions
                    .get(&id)
                    .filter(|s| s.installer_package == caller_pkg)
                {
                    Some(session) => {
                        reply.i32(1);
                        session.write_info(reply);
                    }
                    None => {
                        reply.i32(0);
                    }
                }
            }
            GET_ALL_SESSIONS => {
                let user_id = request.i32().map_err(malformed)?;
                finish(&request)?;
                if user_id != 0 {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "user outside the admitted session".into(),
                    ));
                }
                reply.i32(0);
                self.installer.write_session_slice(reply, &caller_pkg);
            }
            GET_MY_SESSIONS => {
                let pkg = request.string().map_err(malformed)?;
                let user_id = request.i32().map_err(malformed)?;
                finish(&request)?;
                if user_id != 0 || pkg != caller_pkg {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "sessions of another package or user".into(),
                    ));
                }
                reply.i32(0);
                self.installer.write_session_slice(reply, &caller_pkg);
            }
            GET_STAGED_SESSIONS => {
                finish(&request)?;
                reply.i32(0).i32(1).i32(0); // empty ParceledListSlice
            }
            REGISTER_CALLBACK => {
                let handle = request.handle().map_err(malformed)?;
                let user_id = request.i32().map_err(malformed)?;
                finish(&request)?;
                if user_id != 0 {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "user outside the admitted session".into(),
                    ));
                }
                if self.installer.callbacks.len() >= MAX_CALLBACKS {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        "too many PackageInstaller callbacks".into(),
                    ));
                }
                if !self.installer.callbacks.contains(&handle) {
                    self.installer.callbacks.push(handle);
                }
                reply.i32(0);
            }
            UNREGISTER_CALLBACK => {
                let handle = request.handle().map_err(malformed)?;
                finish(&request)?;
                self.installer.callbacks.retain(|&h| h != handle);
                reply.i32(0);
            }
            _ => return Err(unanswered("IPackageInstaller operation")),
        }
        Ok(())
    }

    fn answer_session(
        &mut self,
        call: &Call<'_>,
        input_file: Option<&File>,
        reply: &mut Writer,
        offsets: &mut Vec<u64>,
        file_out: &mut Option<Handed>,
    ) -> Result<(), Refusal> {
        let Some(id) = self.installer.session_id_for_node(call.node) else {
            return Err(Refusal::Exception(EX_SECURITY, "unknown session".into()));
        };
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request
            .interface(SESSION_DESCRIPTOR)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        match call.code {
            SET_CLIENT_PROGRESS => {
                let progress = f32::from_bits(request.i32().map_err(malformed)? as u32);
                finish(&request)?;
                let clamped = if progress.is_finite() {
                    progress.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                self.own_session_mut(id)?.progress = clamped;
                self.installer
                    .notify(self.app, ON_SESSION_PROGRESS_CHANGED, |w| {
                        w.i32(id).f32(clamped);
                    });
                reply.i32(0);
            }
            ADD_CLIENT_PROGRESS => {
                let delta = f32::from_bits(request.i32().map_err(malformed)? as u32);
                finish(&request)?;
                let progress = {
                    let s = self.own_session_mut(id)?;
                    let add = if delta.is_finite() { delta } else { 0.0 };
                    s.progress = (s.progress + add).clamp(0.0, 1.0);
                    s.progress
                };
                self.installer
                    .notify(self.app, ON_SESSION_PROGRESS_CHANGED, |w| {
                        w.i32(id).f32(progress);
                    });
                reply.i32(0);
            }
            GET_NAMES => {
                finish(&request)?;
                let session = self.own_session(id)?;
                reply.i32(0).i32(session.splits.len() as i32);
                for name in session.splits.keys() {
                    reply.string(name);
                }
            }
            OPEN_WRITE => {
                let name = request.string().map_err(malformed)?;
                let offset = request.i64().map_err(malformed)?;
                let length = request.i64().map_err(malformed)?;
                finish(&request)?;
                validate_split_name(&name)?;
                if !(-1..=MAX_SPLIT_BYTES as i64).contains(&length)
                    || !(0..=MAX_SPLIT_BYTES as i64).contains(&offset)
                {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        "invalid split length".into(),
                    ));
                }
                let session = self.own_session_mut(id)?;
                if session.sealed || session.committed {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "Session already sealed".into(),
                    ));
                }
                if !session.splits.contains_key(&name) && session.splits.len() >= MAX_SPLITS {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        "too many APK splits in session".into(),
                    ));
                }
                let path = session.staging.join(&name);
                let file = OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create(true)
                    .truncate(false)
                    .mode(0o600)
                    .open(&path)
                    .and_then(|mut file| {
                        file.seek(io::SeekFrom::Start(offset as u64)).map(|_| file)
                    })
                    .map_err(|e| unanswered(format!("openWrite: {e}")))?;
                let size = file.metadata().map_or(0, |m| m.len());
                let (bridge, end) = FileBridge::start(file, MAX_SPLIT_BYTES - offset as u64)
                    .map_err(|e| unanswered(format!("openWrite: {e}")))?;
                session.bridges.retain(|bridge| !bridge.is_closed());
                session.bridges.push(bridge);
                session.splits.insert(name, size);
                // A `ParcelFileDescriptor` without a status channel.
                reply.i32(0).i32(1).i32(0);
                offsets.push(reply.bytes.len() as u64);
                reply
                    .i32(crate::android::binder::TYPE_FD as i32)
                    .i32(0)
                    .i64(0)
                    .i64(1);
                *file_out = Some(Handed::Bridge(end));
            }
            OPEN_READ => {
                let name = request.string().map_err(malformed)?;
                finish(&request)?;
                validate_split_name(&name)?;
                let session = self.own_session(id)?;
                if !session.splits.contains_key(&name) {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        format!("Missing split: {name}"),
                    ));
                }
                let file = File::open(session.staging.join(&name))
                    .map_err(|e| unanswered(format!("openRead: {e}")))?;
                // A `ParcelFileDescriptor` without a status channel.
                reply.i32(0).i32(1).i32(0);
                offsets.push(reply.bytes.len() as u64);
                reply
                    .i32(crate::android::binder::TYPE_FD as i32)
                    .i32(0)
                    .i64(0)
                    .i64(1);
                *file_out = Some(Handed::Reading(file));
            }
            WRITE => {
                let name = request.string().map_err(malformed)?;
                let offset = request.i64().map_err(malformed)?;
                let length = request.i64().map_err(malformed)?;
                request.file_object().map_err(malformed)?;
                finish(&request)?;
                validate_split_name(&name)?;
                let offset = u64::try_from(offset)
                    .map_err(|_| Refusal::Exception(EX_ILLEGAL_ARGUMENT, "negative offset".into()))?;
                if length > MAX_SPLIT_BYTES as i64 || length < -1 {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        "invalid split length".into(),
                    ));
                }
                let limit = if length >= 0 {
                    length as u64
                } else {
                    MAX_SPLIT_BYTES
                };
                if offset > MAX_SPLIT_BYTES
                    || (length >= 0
                        && offset
                            .checked_add(limit)
                            .is_none_or(|end| end > MAX_SPLIT_BYTES))
                {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        "split write exceeds size limit".into(),
                    ));
                }
                let Some(mut source) = input_file else {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        "missing input descriptor".into(),
                    ));
                };
                if source
                    .metadata()
                    .map_err(|e| unanswered(format!("write(fd) stat: {e}")))?
                    .is_dir()
                {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        "input descriptor is a directory".into(),
                    ));
                }
                let session = self.own_session_mut(id)?;
                if session.sealed || session.committed {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "Session already sealed".into(),
                    ));
                }
                if !session.splits.contains_key(&name) && session.splits.len() >= MAX_SPLITS {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        "too many APK splits in session".into(),
                    ));
                }
                let path = session.staging.join(&name);
                let mut dest = OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create(true)
                    .truncate(false)
                    .mode(0o600)
                    .open(&path)
                    .map_err(|e| unanswered(format!("write(fd) open: {e}")))?;
                use std::io::{Read, Seek, SeekFrom, Write};
                dest.seek(SeekFrom::Start(offset))
                    .map_err(|e| unanswered(format!("write(fd) seek: {e}")))?;
                let mut buf = vec![0u8; 64 * 1024];
                let mut written: u64 = 0;
                while written < limit {
                    let want = (limit - written).min(buf.len() as u64) as usize;
                    let n = source
                        .read(&mut buf[..want])
                        .map_err(|e| unanswered(format!("write(fd) read: {e}")))?;
                    if n == 0 {
                        break;
                    }
                    let next = written + n as u64;
                    if offset
                        .checked_add(next)
                        .is_none_or(|end| end > MAX_SPLIT_BYTES)
                    {
                        return Err(Refusal::Exception(
                            EX_ILLEGAL_ARGUMENT,
                            "split write exceeds size limit".into(),
                        ));
                    }
                    dest.write_all(&buf[..n])
                        .map_err(|e| unanswered(format!("write(fd) write: {e}")))?;
                    written = next;
                }
                let size = dest
                    .metadata()
                    .map_err(|e| unanswered(format!("write(fd) size: {e}")))?
                    .len();
                session.splits.insert(name, size);
                reply.i32(0);
            }
            REMOVE_SPLIT => {
                let name = request.string().map_err(malformed)?;
                finish(&request)?;
                validate_split_name(&name)?;
                let session = self.own_session_mut(id)?;
                if session.sealed || session.committed {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "Session already sealed".into(),
                    ));
                }
                if session.splits.remove(&name).is_some() {
                    let _ = std::fs::remove_file(session.staging.join(&name));
                }
                reply.i32(0);
            }
            CLOSE => {
                finish(&request)?;
                let _ = self.own_session(id)?;
                reply.i32(0);
            }
            SEAL => {
                finish(&request)?;
                let session = self.own_session_mut(id)?;
                if session.bridges.iter().any(|bridge| !bridge.is_closed()) {
                    return Err(Refusal::Exception(EX_SECURITY, "Files still open".into()));
                }
                session.sealed = true;
                reply.i32(0);
            }
            ABANDON => {
                finish(&request)?;
                self.abandon_session(id)?;
                reply.i32(0);
            }
            COMMIT => {
                let status_receiver = match request.i32().map_err(malformed)? {
                    0 => None,
                    1 => {
                        let node = request.nullable_local_binder().map_err(malformed)?;
                        node.filter(|&n| self.senders.owns(Some(n)))
                    }
                    _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
                };
                let for_transferred = request.i32().map_err(malformed)? != 0;
                finish(&request)?;
                if for_transferred {
                    return Err(unanswered("PackageInstaller.commit(forTransferred=true)"));
                }
                self.own_session_mut(id)?.status_receiver = status_receiver;
                let outcome = self.commit_session(id)?;
                eprintln!("package-installer: commit outcome={outcome:?}");
                reply.i32(0);
            }
            // The Aether Installer asks once, with the files in hand. Android
            // answers the same where the approval ahead is turned off, and
            // the store goes on to the download and the commit.
            REQUEST_USER_PREAPPROVAL => {
                read_preapproval_details(&mut request).map_err(malformed)?;
                let receiver = match request.i32().map_err(malformed)? {
                    1 => request.nullable_local_binder().map_err(malformed)?,
                    _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
                };
                finish(&request)?;
                let receiver = receiver.filter(|&node| self.senders.owns(Some(node)));
                let session = self.own_session(id)?;
                if session.sealed || session.committed {
                    return Err(Refusal::Exception(EX_SECURITY, "Session already sealed".into()));
                }
                let package = session.params.app_package_name.clone();
                let fill = status_fill_intent(
                    id,
                    STATUS_FAILURE_BLOCKED,
                    Some("-129: Request user pre-approval is currently not available."),
                    package.as_deref(),
                    Some(PRE_APPROVAL_NOT_AVAILABLE),
                );
                self.send_status(receiver, fill);
                reply.i32(0);
            }
            IS_MULTI_PACKAGE | IS_STAGED | IS_REQUEST_UPDATE_OWNERSHIP => {
                finish(&request)?;
                let _ = self.own_session(id)?;
                reply.i32(0).i32(0);
            }
            GET_CHILD_SESSION_IDS => {
                finish(&request)?;
                let _ = self.own_session(id)?;
                reply.i32(0).i32(0);
            }
            GET_PARENT_SESSION_ID => {
                finish(&request)?;
                let _ = self.own_session(id)?;
                reply.i32(0).i32(-1);
            }
            GET_INSTALL_FLAGS => {
                finish(&request)?;
                let flags = self.own_session(id)?.params.install_flags;
                reply.i32(0).i32(flags);
            }
            IS_APP_ENABLED_PERSISTENT => {
                finish(&request)?;
                let flag = self
                    .own_session(id)?
                    .params
                    .application_enabled_setting_persistent;
                reply.i32(0).i32(i32::from(flag));
            }
            _ => return Err(unanswered("IPackageInstallerSession operation")),
        }
        Ok(())
    }

    fn own_session(&self, id: i32) -> Result<&Session, Refusal> {
        let pkg = self.start.bind.package_name.as_str();
        self.installer
            .sessions
            .get(&id)
            .filter(|s| s.installer_package == pkg)
            .ok_or_else(|| Refusal::Exception(EX_SECURITY, format!("Unknown session {id}")))
    }

    fn own_session_mut(&mut self, id: i32) -> Result<&mut Session, Refusal> {
        let pkg = self.start.bind.package_name.as_str();
        self.installer
            .sessions
            .get_mut(&id)
            .filter(|s| s.installer_package == pkg)
            .ok_or_else(|| Refusal::Exception(EX_SECURITY, format!("Unknown session {id}")))
    }

    fn abandon_session(&mut self, id: i32) -> Result<(), Refusal> {
        let pkg = self.start.bind.package_name.as_str();
        let owned = self
            .installer
            .sessions
            .get(&id)
            .is_some_and(|s| s.installer_package == pkg);
        if !owned {
            return Err(Refusal::Exception(
                EX_SECURITY,
                format!("Unknown session {id}"),
            ));
        }
        self.installer.sessions.remove(&id);
        self.installer
            .notify(self.app, ON_SESSION_ACTIVE_CHANGED, |w| {
                w.i32(id).i32(0);
            });
        self.installer
            .notify(self.app, ON_SESSION_FINISHED, |w| {
                w.i32(id).i32(0);
            });
        Ok(())
    }

    fn commit_session(&mut self, id: i32) -> Result<CommitOutcome, Refusal> {
        let uid = self.start.uid;
        let declared = self.start.permissions.may_offer_installs(uid);
        if declared.is_none() {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "Need android.permission.REQUEST_INSTALL_PACKAGES to commit install session".into(),
            ));
        }
        let session = self.own_session_mut(id)?;
        if session.committed {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "Session already committed".into(),
            ));
        }
        // `assertNoWriteFileTransfersOpenLocked`.
        if session.bridges.iter().any(|bridge| !bridge.is_closed()) {
            return Err(Refusal::Exception(EX_SECURITY, "Files still open".into()));
        }
        session.sealed = true;
        // Profiles that only the ahead-of-time compiler of r1 reads, which
        // are optional there too (`DexMetadataHelper`).
        session.splits.retain(|name, _| {
            let profile = name.ends_with(".dm");
            if profile {
                let _ = std::fs::remove_file(session.staging.join(name));
            }
            !profile
        });
        // Refresh actual file sizes on disk (covers openWrite callers).
        let mut names = Vec::new();
        for (name, recorded) in &mut session.splits {
            let path = session.staging.join(name);
            *recorded = std::fs::metadata(&path).map_or(0, |m| m.len());
            names.push((name.clone(), *recorded));
        }
        if names.is_empty() {
            session.failed = true;
            session.error_code = STATUS_FAILURE_INVALID;
            session.error_message = Some("No APK files staged".into());
            self.installer.notify(self.app, ON_SESSION_FINISHED, |w| {
                w.i32(id).i32(0);
            });
            self.deliver_status(id, STATUS_FAILURE_INVALID, Some("No APK files staged"));
            return Ok(CommitOutcome::Failed {
                id,
                status: STATUS_FAILURE_INVALID,
                message: "No APK files staged".into(),
            });
        }
        for (name, size) in &names {
            let path = session.staging.join(name);
            let valid = *size >= 4
                && File::open(&path)
                    .and_then(|f| is_zip_archive(&f))
                    .unwrap_or(false);
            if !valid {
                let message = format!("Invalid APK archive: {name}");
                session.failed = true;
                session.error_code = STATUS_FAILURE_INVALID;
                session.error_message = Some(message.clone());
                self.installer.notify(self.app, ON_SESSION_FINISHED, |w| {
                    w.i32(id).i32(0);
                });
                self.deliver_status(id, STATUS_FAILURE_INVALID, Some(&message));
                return Ok(CommitOutcome::Failed {
                    id,
                    status: STATUS_FAILURE_INVALID,
                    message,
                });
            }
        }
        if names.len() > 1 {
            let staging = self.own_session(id)?.staging.clone();
            let message = match validate_split_set(&staging, &names) {
                Err(reason) => reason,
                Ok(digest) => return self.install_staged(id, None, digest),
            };
            let session = self.own_session_mut(id)?;
            session.failed = true;
            session.error_code = STATUS_FAILURE_INCOMPATIBLE;
            session.error_message = Some(message.clone());
            self.installer.notify(self.app, ON_SESSION_FINISHED, |w| {
                w.i32(id).i32(0);
            });
            self.deliver_status(id, STATUS_FAILURE_INCOMPATIBLE, Some(&message));
            return Ok(CommitOutcome::Failed {
                id,
                status: STATUS_FAILURE_INCOMPATIBLE,
                message,
            });
        }
        let (single, _) = &names[0];
        let digest = File::open(self.own_session(id)?.staging.join(single))
            .and_then(|file| sha256_stream_hex(&file, MAX_SPLIT_BYTES))
            .map_err(|e| unanswered(format!("digest of the staged apk: {e}")))?;
        self.install_staged(id, Some(single), digest)
    }

    /// Updates the app when no question is needed, or gives the files to the
    /// Aether Installer. Without `single`, the session has all the APKs of an
    /// app that comes in several, and `digest` is of the set.
    fn install_staged(
        &mut self,
        id: i32,
        single: Option<&str>,
        digest: String,
    ) -> Result<CommitOutcome, Refusal> {
        let uid = self.start.uid;
        // The store role never updates without the user.
        let source = self.install_packages_allowed();
        let (staging, apk_path, installer_pkg, require_user_action, package_source) = {
            let session = self.own_session_mut(id)?;
            // An installation reads the files with this extension.
            for name in session.splits.keys() {
                if name.to_ascii_lowercase().ends_with(".apk") {
                    continue;
                }
                let named = match single {
                    Some(_) => "package.apk".to_owned(),
                    None => format!("{name}.apk"),
                };
                std::fs::rename(session.staging.join(name), session.staging.join(named))
                    .map_err(|e| unanswered(format!("rename staged apk: {e}")))?;
            }
            let apk_path = match single {
                Some(name) if name.to_ascii_lowercase().ends_with(".apk") => {
                    session.staging.join(name)
                }
                Some(_) => session.staging.join("package.apk"),
                None => session.staging.clone(),
            };
            session
                .read_only()
                .map_err(|e| unanswered(format!("chmod staged apk: {e}")))?;
            (
                session.staging.clone(),
                apk_path,
                session.installer_package.clone(),
                session.params.require_user_action,
                session.params.package_source,
            )
        };
        let declares_update = self
            .start
            .permissions
            .declares(uid, UPDATE_PACKAGES_WITHOUT_USER_ACTION);
        let caller_target_sdk = self.start.bind.info.target_sdk_version;
        let pre_eligible = silent_update_eligible(
            source,
            declares_update,
            source,
            true, // verified against installed container in `Others::silent_update`
            true, // verified against `install_source` in `Others::silent_update`
            true, // verified cryptographically in `Others::silent_update`
            require_user_action,
            caller_target_sdk,
        );
        if pre_eligible
            && let Some(others) = self.start.others.as_mut()
        {
            match others.silent_update(&apk_path, &installer_pkg, package_source) {
                Ok(SilentUpdateOutcome::Updated { package }) => {
                    {
                        let session = self.own_session_mut(id)?;
                        session.committed = true;
                        session.params.app_package_name = Some(package.clone());
                    }
                    self.installer.notify(self.app, ON_SESSION_FINISHED, |w| {
                        w.i32(id).i32(1);
                    });
                    self.deliver_status(id, STATUS_SUCCESS, None);
                    return Ok(CommitOutcome::UpdatedSilently { id, package });
                }
                Ok(SilentUpdateOutcome::Incompatible(reason)) => {
                    let session = self.own_session_mut(id)?;
                    session.failed = true;
                    session.error_code = STATUS_FAILURE_INCOMPATIBLE;
                    session.error_message = Some(reason.clone());
                    self.installer.notify(self.app, ON_SESSION_FINISHED, |w| {
                        w.i32(id).i32(0);
                    });
                    self.deliver_status(id, STATUS_FAILURE_INCOMPATIBLE, Some(&reason));
                    return Ok(CommitOutcome::Failed {
                        id,
                        status: STATUS_FAILURE_INCOMPATIBLE,
                        message: reason,
                    });
                }
                Ok(SilentUpdateOutcome::NeedsUserAction) => {}
                Err(error) => {
                    eprintln!("package-installer: silent update check failed: {error}");
                }
            }
        }
        let _ = write_source_metadata(&staging, &installer_pkg, package_source);
        let session = self.own_session_mut(id)?;
        session.committed = true;
        session.digest = Some(digest);
        // A store that r1 trusts never has to show the question, so it hears
        // only of the end. Another one shows it when it sees fit.
        if self.start.permissions.store(uid) {
            return self.hand_to_installer(id);
        }
        self.own_session_mut(id)?.asked = true;
        self.deliver_question(id);
        Ok(CommitOutcome::NeedsUser { id })
    }

    /// The session whose question `intent` opens (`ACTION_CONFIRM_INSTALL`).
    pub(super) fn confirmation_of(&self, intent: &Intent) -> Option<i32> {
        if intent.action.as_deref() != Some(CONFIRM_INSTALL)
            || intent.component.is_some()
            || intent.uri.is_some()
            || !matches!(intent.package.as_deref(), None | Some(INSTALLER_PACKAGE))
        {
            return None;
        }
        let entries = intent.extras.as_ref()?.asked_entries().ok()?;
        entries.iter().find_map(|(key, value)| match value {
            Extra::Integer(id) if key == EXTRA_SESSION_ID => Some(*id),
            _ => None,
        })
    }

    /// `InstallStart` of r1: a source that the user has not allowed leads to
    /// the settings first, and from there on to the question.
    pub(super) fn confirm_install(
        &mut self,
        id: i32,
        wanted: Option<i32>,
    ) -> Result<i32, Refusal> {
        let token = self.token();
        if !self.installer.sessions.get(&id).is_some_and(|session| session.asked) {
            eprintln!("package-installer: session {id} has no question");
            if let Some(request) = wanted {
                self.deliver(token, request, 0, None)?;
            }
            return Ok(0);
        }
        if self.installs_offered() {
            self.hand_to_installer(id)?;
            if let Some(request) = wanted {
                self.deliver(token, request, 0, None)?;
            }
            return Ok(0);
        }
        let package = self.start.bind.package_name.clone();
        let shown = (self.start.actions.as_mut())
            .map(|actions| actions.open_settings_for(&package, Some("install_packages")));
        Ok(match shown {
            Some(Ok(true)) => {
                self.installer.allowing = Some(id);
                self.away = Some((token, wanted));
                0
            }
            Some(Ok(false)) => START_ABORTED,
            _ => START_INTENT_NOT_RESOLVED,
        })
    }

    /// Back from the settings, where the user could allow this source.
    pub(super) fn source_answered(&mut self) {
        let Some(id) = self.installer.allowing.take() else {
            return;
        };
        if !self.installer.sessions.get(&id).is_some_and(|session| session.asked) {
            return;
        }
        if self.installs_offered() {
            if let Err(Refusal::Exception(_, reason)) = self.hand_to_installer(id) {
                eprintln!("package-installer: {reason}");
            }
        } else {
            self.end_session(id, STATUS_FAILURE_ABORTED, Some(REJECTED));
        }
    }

    /// The Aether Installer gets the files and asks the user.
    fn hand_to_installer(&mut self, id: i32) -> Result<CommitOutcome, Refusal> {
        let staging = self.own_session(id)?.staging.clone();
        let handed = match &mut self.start.actions {
            Some(actions) => actions.open_installer(&staging).unwrap_or(false),
            None => false,
        };
        // A script cannot use the Aether Installer. Whoever runs it installs
        // the staged files with the command line.
        #[cfg(feature = "counter-audit")]
        let handed = handed | {
            let kept = std::env::var_os("AETHER_AUDIT_INSTALL").is_some();
            if kept {
                eprintln!("package-installer: staged in {}", staging.display());
            }
            kept
        };
        let session = self.own_session_mut(id)?;
        session.asked = false;
        if handed {
            session.kept = true;
            return Ok(CommitOutcome::OpenInstaller { id });
        }
        let message = "Aether Installer handoff aborted";
        self.end_session(id, STATUS_FAILURE_ABORTED, Some(message));
        Ok(CommitOutcome::Failed {
            id,
            status: STATUS_FAILURE_ABORTED,
            message: message.into(),
        })
    }

    fn end_session(&mut self, id: i32, status: i32, message: Option<&str>) {
        eprintln!("package-installer: session {id} ended status={status}");
        self.deliver_status(id, status, message);
        if let Some(mut session) = self.installer.sessions.remove(&id) {
            session.kept = false;
        }
        self.installer.notify(self.app, ON_SESSION_FINISHED, |w| {
            w.i32(id).i32(i32::from(status == STATUS_SUCCESS));
        });
    }

    /// `sendOnUserActionRequired`.
    fn deliver_question(&mut self, id: i32) {
        let mut extras = Writer::default();
        bundle::write(&mut extras, vec![(EXTRA_SESSION_ID, Reply::Integer(id))]);
        let question = Intent {
            action: Some(CONFIRM_INSTALL.into()),
            package: Some(INSTALLER_PACKAGE.into()),
            extras: PrivateExtras::read(&mut Reader::new(&extras.bytes)).ok().flatten(),
            ..Default::default()
        };
        let receiver = self.installer.sessions.get(&id).and_then(|s| s.status_receiver);
        self.send_status(receiver, question_fill_intent(id, &question));
    }

    /// Tells how the sessions ended that the Aether Installer had.
    pub(super) fn finish_installs(&mut self) {
        let Some(others) = &self.start.others else {
            return;
        };
        let ended: Vec<(i32, bool)> = (self.installer.sessions.iter())
            .filter(|(_, session)| session.kept)
            .filter_map(|(id, session)| {
                let digest = session.digest.as_deref();
                if digest.is_some_and(|digest| others.has_apk(digest)) {
                    return Some((*id, true));
                }
                // The user closed the installer without installing.
                let there = |entry: io::Result<std::fs::DirEntry>| {
                    entry.is_ok_and(|e| e.path().extension().is_some_and(|x| x == "apk"))
                };
                let waiting = std::fs::read_dir(&session.staging)
                    .is_ok_and(|mut entries| entries.any(there));
                (!waiting).then_some((*id, false))
            })
            .collect();
        for (id, installed) in ended {
            let (status, message) = if installed {
                (STATUS_SUCCESS, None)
            } else {
                (STATUS_FAILURE_ABORTED, Some(REJECTED))
            };
            self.end_session(id, status, message);
        }
    }

    fn deliver_status(&mut self, id: i32, status: i32, message: Option<&str>) {
        let Some((receiver, pkg)) = self.installer.sessions.get(&id).and_then(|s| {
            Some((s.status_receiver?, s.params.app_package_name.clone()))
        }) else {
            return;
        };
        let fill = status_fill_intent(id, status, message, pkg.as_deref(), None);
        self.send_status(Some(receiver), fill);
    }

    fn send_status(&mut self, receiver: Option<u64>, fill: Option<Intent>) {
        let (Some(receiver), Some(fill)) = (receiver, fill) else {
            eprintln!("package-installer: a status has no receiver or no extras");
            return;
        };
        if let Err(refusal) = self.send_pending(Some(receiver), Some(fill), None) {
            eprintln!("package-installer: status not delivered: {refusal:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::activity::authority::captured_start;
    use std::io::Write;

    struct NoopApp;
    impl App for NoopApp {
        fn watch(&self, _handle: u32) -> io::Result<()> {
            Ok(())
        }
        fn forget(&self, _handle: u32, _died: bool) -> io::Result<()> {
            Ok(())
        }
        fn send(&self, _handle: u32, _code: u32, _parcel: Parcel) -> io::Result<()> {
            Ok(())
        }
        fn ask(
            &self,
            _handle: u32,
            _code: u32,
            _parcel: &Parcel,
            _expected: &mut dyn FnMut(&Call<'_>) -> Option<Parcel>,
        ) -> io::Result<Parcel> {
            Err(io::ErrorKind::Unsupported.into())
        }
    }

    fn write_params(w: &mut Writer, mode: i32, app_pkg: Option<&str>) {
        write_params_with(w, mode, app_pkg, |w| {
            w.i32(-1);
        });
    }

    fn write_params_with(
        w: &mut Writer,
        mode: i32,
        app_pkg: Option<&str>,
        icon: impl FnOnce(&mut Writer),
    ) {
        w.i32(1) // non-null SessionParams
            .i32(mode)
            .i32(0) // installFlags
            .i32(0) // installLocation
            .i32(0) // installReason
            .i32(0) // installScenario
            .i64(1234); // sizeBytes
        write_nullable_string(w, app_pkg);
        icon(w);
        write_nullable_string(w, Some("Test App"));
        // As `writeParcelable` has a Uri, and a null one.
        w.string("android.net.Uri$StringUri").i32(1).string8(Some("market://details"));
        w.i32(-1); // originatingUid
        w.i32(-1); // referrerUri
        write_nullable_string(w, None); // abiOverride
        write_nullable_string(w, None); // volumeUuid
        w.i32(-1); // mPermissionStates
        w.i32(-1); // whitelistedRestrictedPermissions
        w.i32(0); // autoRevokePermissionsMode
        write_nullable_string(w, None); // installerPackageName
        w.i32(0).i32(0).i32(0).i64(-1); // multi, staged, forceQueryable, reqVersion
        w.i32(-1); // dataLoaderParams
        w.i32(0).i64(0).i32(0).i32(0).i32(0).i32(0).i32(0).i32(-1);
        write_nullable_string(w, None); // dexoptCompilerFilter
    }

    fn owner(app: &NoopApp) -> ActivityAuthority<'_, NoopApp> {
        ActivityAuthority::new(app, captured_start())
    }

    fn create_session(
        authority: &mut ActivityAuthority<'_, NoopApp>,
        mode: i32,
        installer_pkg: Option<&str>,
        user_id: i32,
    ) -> Result<i32, i32> {
        let mut w = Writer::default();
        w.interface(INSTALLER_DESCRIPTOR);
        write_params(&mut w, mode, Some("dev.example.target"));
        write_nullable_string(&mut w, installer_pkg);
        write_nullable_string(&mut w, None);
        w.i32(user_id);
        let call = Call {
            node: PACKAGE_INSTALLER_NODE,
            pid: 2,
            security_context: b"",
            code: CREATE_SESSION,
            uid: 10_009,
            parcel: &w.bytes,
            objects: &[],
        };
        let reply = authority.package_installer_call(&call, None);
        let mut r = Reader::new(&reply.bytes);
        let exc = r.i32().unwrap();
        if exc == 0 {
            Ok(r.i32().unwrap())
        } else {
            Err(exc)
        }
    }

    #[test]
    fn a_session_does_not_commit_while_the_app_writes() {
        use std::io::{Read, Write};
        let app = NoopApp;
        let mut authority = owner(&app);
        let id = create_session(&mut authority, MODE_FULL_INSTALL, None, 0).unwrap();
        let mut ask = |code, body: &dyn Fn(&mut Writer)| {
            let mut w = Writer::default();
            w.interface(SESSION_DESCRIPTOR);
            body(&mut w);
            authority.package_installer_call(
                &Call {
                    node: FIRST_SESSION_NODE + id as u64,
                    pid: 2,
                    security_context: b"",
                    code,
                    uid: 10_009,
                    parcel: &w.bytes,
                    objects: &[],
                },
                None,
            )
        };
        let status = |reply: &Parcel| Reader::new(&reply.bytes).i32().unwrap();
        let outside = ask(OPEN_WRITE, &|w| {
            w.string("a.apk").i64(-1).i64(-1);
        });
        assert_eq!(status(&outside), EX_ILLEGAL_ARGUMENT);
        let mut reply = ask(OPEN_WRITE, &|w| {
            w.string("stream..dev.app.apk").i64(0).i64(2);
        });
        // No exception, present, without a status channel, then the socket.
        assert_eq!(reply.bytes[..12], [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!((reply.offsets.as_slice(), reply.bytes.len()), (&[12][..], 36));
        assert!(reply.bridge && !reply.document);
        let end = Arc::try_unwrap(reply.file.take().unwrap()).unwrap();
        let mut stream = std::os::unix::net::UnixStream::from(std::os::fd::OwnedFd::from(end));
        assert_eq!(status(&ask(SEAL, &|_| {})), EX_SECURITY);
        stream.write_all(&[0, 0, 0, 1, 0, 0, 0, 2]).unwrap();
        stream.write_all(b"PK").unwrap();
        stream.write_all(&[0, 0, 0, 3, 0, 0, 0, 0]).unwrap();
        stream.read_exact(&mut [0; 8]).unwrap();
        let read = ask(OPEN_READ, &|w| {
            w.string("stream..dev.app.apk");
        });
        assert!(read.document && !read.bridge);
        let mut content = Vec::new();
        (&**read.file.as_ref().unwrap()).read_to_end(&mut content).unwrap();
        assert_eq!(content, b"PK");
        assert_eq!(status(&ask(SEAL, &|_| {})), 0);
    }

    /// One app is installed, with this digest.
    struct Installed(&'static str);
    impl Others for Installed {
        fn uid(&mut self, _: &str) -> io::Result<Option<u32>> {
            Ok(None)
        }
        fn service(
            &mut self,
            _: &Intent,
            _: &dyn Fn(&str) -> bool,
        ) -> io::Result<Option<Result<String, String>>> {
            Ok(None)
        }
        fn provider(
            &mut self,
            _: &str,
            _: &dyn Fn(&str) -> bool,
        ) -> io::Result<Option<OtherProvider>> {
            Ok(None)
        }
        fn installed(
            &mut self,
            _: &str,
        ) -> io::Result<Option<crate::android::package::authority::Other>> {
            Ok(None)
        }
        fn has_apk(&self, digest: &str) -> bool {
            digest == self.0
        }
        fn package(&self, _: u32) -> Option<String> {
            None
        }
        fn reach(&mut self, _: &str) -> io::Result<()> {
            Ok(())
        }
        fn ready(&mut self) {}
        fn admits(&mut self, _: u32, _: Option<&str>) -> bool {
            false
        }
    }

    #[test]
    fn a_session_ends_as_the_user_answers_the_installer() {
        let app = NoopApp;
        let mut start = captured_start();
        start.others = Some(Box::new(Installed("aa")));
        let mut authority = ActivityAuthority::new(&app, start);
        let mut hand = |digest: &str| {
            let id = create_session(&mut authority, MODE_FULL_INSTALL, None, 0).unwrap();
            let session = authority.installer.sessions.get_mut(&id).unwrap();
            std::fs::write(session.staging.join("a.apk"), b"PK").unwrap();
            session.kept = true;
            session.digest = Some(digest.into());
            (id, session.staging.clone())
        };
        let (installed, first) = hand("aa");
        let (waiting, second) = hand("bb");
        assert_eq!(authority.installer.awaited().len(), 2);
        authority.finish_installs();
        assert!(!authority.installer.sessions.contains_key(&installed) && !first.exists());
        assert!(authority.installer.sessions.contains_key(&waiting) && second.exists());
        // The installer closed, and its files went with it.
        std::fs::remove_dir_all(&second).unwrap();
        authority.finish_installs();
        assert!(authority.installer.sessions.is_empty());
    }

    /// The parcels of r1: an icon in the parcel, one whose shared memory was
    /// withheld, one that ends early and another object in its place.
    #[test]
    fn a_session_with_an_icon_is_read_to_its_end() {
        const BITMAP: &str = "android.graphics.Bitmap";
        let head = |w: &mut Writer| {
            w.string(BITMAP).i32(0).i32(4).i32(2).i32(6).i32(7).i32(8);
            w.i32(2).i32(1).i32(8).i32(320);
        };
        type Icon<'a> = &'a dyn Fn(&mut Writer);
        let inline: Icon = &|w| {
            head(w);
            w.i32(0).i32(8).i64(-1).i32(0);
        };
        let withheld: Icon = &|w| {
            head(w);
            w.i32(1).i32(8).i32(1).i32(0).i64(0).i64(0).i64(0).i32(0);
        };
        let other: Icon = &|w| {
            w.string("android.graphics.Rect");
        };
        for (icon, read) in [(inline, true), (withheld, true), (other, false)] {
            let mut w = Writer::default();
            write_params_with(&mut w, MODE_FULL_INSTALL, Some("dev.example.target"), icon);
            let mut request = Reader::new(&w.bytes);
            let params = SessionParams::read(&mut request);
            assert_eq!(params.is_ok(), read);
            if let Ok(params) = params {
                assert!(request.is_empty());
                assert_eq!(params.app_label.as_deref(), Some("Test App"));
                assert_eq!(params.originating_uri.unwrap().text, "market://details");
            }
        }
        let mut short = Writer::default();
        head(&mut short);
        assert!(skip_bitmap(&mut Reader::new(&short.bytes)).is_err());
    }

    #[test]
    fn a_preapproval_is_read_to_its_end_and_told_as_not_available() {
        let details = |icon: bool, kind: i32| {
            let mut w = Writer::default();
            w.i32(1).i32(i32::from(icon));
            if icon {
                w.i32(0).i32(4).i32(2).i32(-1).i32(1).i32(1).i32(4).i32(320);
                w.i32(0).i32(4).i32(-1).i32(0);
            }
            w.i32(kind).string8(Some("Target")).string8(Some("en_US"));
            w.string8(Some("dev.example.target"));
            w
        };
        for (w, read) in [(details(false, 1), true), (details(true, 1), true), (details(false, 0), false)] {
            let mut request = Reader::new(&w.bytes);
            assert_eq!(read_preapproval_details(&mut request).is_ok(), read);
            assert!(!read || request.is_empty());
        }
        let app = NoopApp;
        let mut authority = owner(&app);
        let id = create_session(&mut authority, MODE_FULL_INSTALL, None, 0).unwrap();
        let mut ask = |sealed: bool| {
            authority.installer.sessions.get_mut(&id).unwrap().sealed = sealed;
            let mut w = Writer::default();
            w.interface(SESSION_DESCRIPTOR);
            w.bytes.extend_from_slice(&details(true, 1).bytes);
            w.i32(1).null_binder();
            let call = Call {
                node: FIRST_SESSION_NODE + id as u64,
                pid: 2,
                security_context: b"",
                code: REQUEST_USER_PREAPPROVAL,
                uid: 10_009,
                parcel: &w.bytes,
                objects: &[],
            };
            let reply = authority.package_installer_call(&call, None);
            Reader::new(&reply.bytes).i32().unwrap()
        };
        assert_eq!((ask(false), ask(true)), (0, EX_SECURITY));
        let told = status_fill_intent(id, STATUS_FAILURE_BLOCKED, None, None, Some(-129)).unwrap();
        let told = told.extras.as_ref().unwrap().entries().unwrap();
        assert!(told.iter().any(|(name, _)| name == EXTRA_PRE_APPROVAL));
        assert!(told.iter().any(|(name, _)| name == EXTRA_LEGACY_STATUS));
    }

    #[test]
    fn a_question_is_an_intent_that_leads_back_to_its_session() {
        let app = NoopApp;
        let mut authority = owner(&app);
        let id = create_session(&mut authority, MODE_FULL_INSTALL, None, 0).unwrap();
        let mut extras = Writer::default();
        bundle::write(&mut extras, vec![(EXTRA_SESSION_ID, Reply::Integer(id))]);
        let question = Intent {
            action: Some(CONFIRM_INSTALL.into()),
            package: Some(INSTALLER_PACKAGE.into()),
            extras: PrivateExtras::read(&mut Reader::new(&extras.bytes)).unwrap(),
            ..Default::default()
        };
        assert_eq!(authority.confirmation_of(&question), Some(id));
        let told = question_fill_intent(id, &question).unwrap();
        let told = told.extras.as_ref().unwrap().asked_entries().unwrap();
        let (_, Extra::Parcelable(object)) = &told[2] else {
            panic!("no intent");
        };
        let mut object = Reader::new(object);
        assert_eq!(object.string().unwrap(), "android.content.Intent");
        let read = Intent::read_pending(&mut object).unwrap();
        assert!(object.is_empty());
        assert_eq!(authority.confirmation_of(&read), Some(id));
        for change in [
            Intent { action: None, ..question.clone() },
            Intent { package: Some("dev.example".into()), ..question.clone() },
            Intent { component: Some(("a".into(), "b".into())), ..question.clone() },
            Intent { extras: None, ..question.clone() },
        ] {
            assert_eq!(authority.confirmation_of(&change), None);
        }
        // Back from the settings without the permission is a no.
        authority.installer.allowing = Some(id);
        authority.source_answered();
        assert!(authority.installer.sessions.contains_key(&id), "it asked nothing");
        authority.installer.sessions.get_mut(&id).unwrap().asked = true;
        authority.installer.allowing = Some(id);
        authority.source_answered();
        assert!(authority.installer.sessions.is_empty());
    }

    #[test]
    fn split_names_reject_traversal_and_unsafe_characters() {
        assert!(validate_split_name("base.apk").is_ok());
        assert!(validate_split_name("stream..dev.app.apk").is_ok());
        assert!(validate_split_name("split_config.arm64_v8a.apk").is_ok());
        for bad in [
            "",
            ".hidden.apk",
            "../escape.apk",
            "dir/base.apk",
            "a\0b.apk",
            "a b.apk",
            "..",
            &"a".repeat(256),
        ] {
            assert!(validate_split_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn session_lifecycle_enforces_user_caller_and_cleans_staging_on_abandon() {
        let app = NoopApp;
        let mut authority = owner(&app);
        // Negative controls: wrong user, spoofed installer package, invalid mode.
        assert_eq!(create_session(&mut authority, MODE_FULL_INSTALL, None, 10), Err(EX_SECURITY));
        assert_eq!(
            create_session(&mut authority, MODE_FULL_INSTALL, Some("com.evil"), 0),
            Err(EX_SECURITY)
        );
        assert_eq!(
            create_session(&mut authority, 99, None, 0),
            Err(EX_ILLEGAL_ARGUMENT)
        );

        let id = create_session(&mut authority, MODE_FULL_INSTALL, None, 0).unwrap();
        let staging = authority.installer.sessions.get(&id).unwrap().staging.clone();
        assert!(staging.is_dir());

        // Write a non-ZIP file and verify commit rejects it (when permission is declared).
        let mut bad = File::create(staging.join("base.apk")).unwrap();
        bad.write_all(b"not-a-zip").unwrap();
        authority
            .installer
            .sessions
            .get_mut(&id)
            .unwrap()
            .splits
            .insert("base.apk".into(), 9);
        assert!(matches!(
            authority.commit_session(id),
            Err(Refusal::Exception(EX_SECURITY, _))
        ));

        // Abandon cleans up staging directory on disk.
        authority.abandon_session(id).unwrap();
        assert!(!staging.exists());
        assert!(authority.installer.sessions.is_empty());
    }

    #[test]
    fn status_fill_intent_encodes_all_package_installer_extras() {
        let intent = status_fill_intent(
            42,
            STATUS_FAILURE_INVALID,
            Some("bad apk"),
            Some("dev.example.target"),
            None,
        )
        .expect("fill intent");
        let entries = intent.extras.as_ref().unwrap().entries().unwrap();
        assert!(entries.contains(&(
            EXTRA_SESSION_ID.to_string(),
            crate::android::binder::bundle::Extra::Integer(42)
        )));
        assert!(entries.contains(&(
            EXTRA_STATUS.to_string(),
            crate::android::binder::bundle::Extra::Integer(STATUS_FAILURE_INVALID)
        )));
        assert!(entries.contains(&(
            EXTRA_STATUS_MESSAGE.to_string(),
            crate::android::binder::bundle::Extra::Text("bad apk".into())
        )));
        assert!(entries.contains(&(
            EXTRA_PACKAGE_NAME.to_string(),
            crate::android::binder::bundle::Extra::Text("dev.example.target".into())
        )));
    }

    #[test]
    fn silent_update_requires_all_eight_android_15_conditions() {
        assert!(silent_update_eligible(
            true,
            true,
            true,
            true,
            true,
            true,
            USER_ACTION_NOT_REQUIRED,
            35
        ));
        // Flip every single condition to prove none can be bypassed.
        assert!(!silent_update_eligible(false, true, true, true, true, true, 2, 35));
        assert!(!silent_update_eligible(true, false, true, true, true, true, 2, 35));
        assert!(!silent_update_eligible(true, true, false, true, true, true, 2, 35));
        assert!(!silent_update_eligible(true, true, true, false, true, true, 2, 35)); // first install!
        assert!(!silent_update_eligible(true, true, true, true, false, true, 2, 35)); // other installer!
        assert!(!silent_update_eligible(true, true, true, true, true, false, 2, 35)); // signature mismatch!
        assert!(!silent_update_eligible(true, true, true, true, true, true, 1, 35)); // USER_ACTION_REQUIRED
        assert!(!silent_update_eligible(true, true, true, true, true, true, 2, 30)); // pre-Android 12
    }

    #[test]
    fn split_validation_rejects_corrupt_or_mismatched_splits() {
        let dir = std::env::temp_dir().join(format!("aether-pi-splits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("base.apk"), b"PK\x03\x04not-a-valid-apk").unwrap();
        std::fs::write(dir.join("config.arm64.apk"), b"PK\x03\x04also-invalid").unwrap();
        let err = validate_split_set(
            &dir,
            &[
                ("base.apk".into(), 20),
                ("config.arm64.apk".into(), 16),
            ],
        )
        .unwrap_err();
        assert!(err.contains("Invalid APK"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_source_metadata_creates_read_only_provenance_file() {
        let dir = std::env::temp_dir().join(format!("aether-pi-src-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        write_source_metadata(&dir, "com.example.store", 2).unwrap();
        let path = dir.join(SOURCE_METADATA_FILE);
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, r#"{"installer":"com.example.store","package_source":2}"#);
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o400);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn get_package_installer_and_my_sessions_route_through_activity_authority() {
        let app = NoopApp;
        let mut authority = owner(&app);
        authority.start.packages = Some(crate::subsystems::android::package::authority::captured_packages());
        authority.state = State::Resumed;
        assert_eq!(authority.reply_flags(PACKAGE_NODE, GET_PACKAGE_INSTALLER), 0);
        assert_eq!(authority.reply_flags(PACKAGE_INSTALLER_NODE, GET_MY_SESSIONS), 0);
        let mut w = Writer::default();
        w.interface(INSTALLER_DESCRIPTOR);
        write_nullable_string(&mut w, Some(&authority.start.bind.package_name));
        w.i32(0); // userId
        let call = Call {
            node: PACKAGE_INSTALLER_NODE,
            pid: authority.start.pid,
            security_context: b"",
            code: GET_MY_SESSIONS,
            uid: authority.start.uid,
            parcel: &w.bytes,
            objects: &[],
        };
        let reply = authority.answer(&call);
        let mut r = Reader::new(&reply.bytes);
        // Must hit PackageInstaller (exc == 0), never fall through to facades (-74).
        assert_eq!(r.i32().unwrap(), 0);
    }

    #[test]
    fn session_write_fd_copies_regular_file_and_enforces_limits_and_seal() {
        let app = NoopApp;
        let mut authority = owner(&app);
        authority.start.packages =
            Some(crate::subsystems::android::package::authority::captured_packages());
        authority.state = State::Resumed;
        let pkg = authority.start.bind.package_name.clone();
        let session_id = create_session(&mut authority, MODE_FULL_INSTALL, Some(&pkg), 0).unwrap();
        let (node, staging) = {
            let s = authority.installer.sessions.get(&session_id).unwrap();
            (s.node, s.staging.clone())
        };
        assert!(is_session_write(node, WRITE));
        assert!(!is_session_write(PACKAGE_INSTALLER_NODE, WRITE));
        assert!(!is_session_write(node, COMMIT));

        let src_path = staging.join("_src.bin");
        std::fs::write(&src_path, b"PK\x03\x04payload-0123456789").unwrap();
        let make_write_call = |name: &str, off: i64, len: i64| {
            let mut w = Writer::default();
            w.interface(SESSION_DESCRIPTOR);
            w.string(name);
            w.i64(off);
            w.i64(len);
            let off_fd = w.bytes.len() as u64;
            w.i32(crate::android::binder::TYPE_FD as i32)
                .i32(0)
                .i64(0)
                .i64(1);
            (w.bytes, vec![off_fd])
        };

        // Missing descriptor is refused.
        let (bytes, objs) = make_write_call("base.apk", 0, -1);
        let call = Call {
            node,
            pid: authority.start.pid,
            security_context: b"",
            code: WRITE,
            uid: authority.start.uid,
            parcel: &bytes,
            objects: &objs,
        };
        let r_missing = authority.answer_with_file(&call, None);
        assert_eq!(Reader::new(&r_missing.bytes).i32().unwrap(), EX_ILLEGAL_ARGUMENT);

        // Full copy with length = -1 succeeds.
        let src = File::open(&src_path).unwrap();
        let r_ok = authority.answer_with_file(&call, Some(&src));
        assert_eq!(Reader::new(&r_ok.bytes).i32().unwrap(), 0);
        assert_eq!(
            std::fs::read(staging.join("base.apk")).unwrap(),
            b"PK\x03\x04payload-0123456789"
        );

        // Partial overwrite at offset 4 with length 3.
        let src_part_path = staging.join("_part.bin");
        std::fs::write(&src_part_path, b"XYZ_IGNORED").unwrap();
        let src_part = File::open(&src_part_path).unwrap();
        let (bytes2, objs2) = make_write_call("base.apk", 4, 3);
        let call2 = Call {
            node,
            pid: authority.start.pid,
            security_context: b"",
            code: WRITE,
            uid: authority.start.uid,
            parcel: &bytes2,
            objects: &objs2,
        };
        let r_part = authority.answer_with_file(&call2, Some(&src_part));
        assert_eq!(Reader::new(&r_part.bytes).i32().unwrap(), 0);
        assert_eq!(
            std::fs::read(staging.join("base.apk")).unwrap(),
            b"PK\x03\x04XYZload-0123456789"
        );

        // Sealed session rejects further writes with EX_SECURITY.
        authority.installer.sessions.get_mut(&session_id).unwrap().sealed = true;
        let r_sealed = authority.answer_with_file(&call, Some(&src));
        assert_eq!(Reader::new(&r_sealed.bytes).i32().unwrap(), EX_SECURITY);
        let _ = std::fs::remove_dir_all(&staging);
    }
}
