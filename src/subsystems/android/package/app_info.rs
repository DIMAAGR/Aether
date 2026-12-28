//! Android 15 r1 `ApplicationInfo` and `PackageInfo` of an installed package
//! (AET-169 G6), derived as `PackageInfoUtils.generateApplicationInfo` does:
//! the manifest with the `ParsingPackageUtils` defaults, then the install
//! state and the state of user 0.
//!
//! Every value either follows the r1 rule or is refused as unsupported. A
//! declaration this module does not model (`Declared::unmodelled`), an
//! attribute given as a resource reference where r1 would resolve it, or a
//! request flag that asks for components, signatures or permissions is never
//! answered as if it were absent.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]
use super::{
    Manifest,
    axml::{Attribute, Value},
    manifest::{AndroidAttr, DIRECT_BOOT_AWARE, find},
    parcel_info::{ApplicationInfo, ItemInfo, PackageInfo},
    system_config::AbsentOptionalLibraries,
};
use std::io::{self, ErrorKind};

const fn attr(name: &'static str, id: u32) -> AndroidAttr {
    AndroidAttr { name, id }
}

// Identifiers from the r1 core/res/res/values/public-final.xml.
const NAME: AndroidAttr = attr("name", 0x0101_0003);
const LABEL: AndroidAttr = attr("label", 0x0101_0001);
const ICON: AndroidAttr = attr("icon", 0x0101_0002);
pub(super) const THEME: AndroidAttr = attr("theme", 0x0101_0000);
const PERMISSION: AndroidAttr = attr("permission", 0x0101_0006);
const PROCESS: AndroidAttr = attr("process", 0x0101_0011);
const TASK_AFFINITY: AndroidAttr = attr("taskAffinity", 0x0101_0012);
const ALLOW_BACKUP: AndroidAttr = attr("allowBackup", 0x0101_0280);
const ALLOW_CLEAR_USER_DATA: AndroidAttr = attr("allowClearUserData", 0x0101_0005);
const ALLOW_CLEAR_ON_FAILED_RESTORE: AndroidAttr =
    attr("allowClearUserDataOnFailedRestore", 0x0101_0600);
const ALLOW_NATIVE_HEAP_POINTER_TAGGING: AndroidAttr =
    attr("allowNativeHeapPointerTagging", 0x0101_0612);
const ENABLED: AndroidAttr = attr("enabled", 0x0101_000e);
const EXTRACT_NATIVE_LIBS: AndroidAttr = attr("extractNativeLibs", 0x0101_04ea);
const HAS_CODE: AndroidAttr = attr("hasCode", 0x0101_000c);
const ALLOW_TASK_REPARENTING: AndroidAttr = attr("allowTaskReparenting", 0x0101_0204);
const CANT_SAVE_STATE: AndroidAttr = attr("cantSaveState", 0x0101_056e);
const CROSS_PROFILE: AndroidAttr = attr("crossProfile", 0x0101_060e);
const DEBUGGABLE: AndroidAttr = attr("debuggable", 0x0101_000f);
const DEFAULT_TO_DE_STORAGE: AndroidAttr = attr("defaultToDeviceProtectedStorage", 0x0101_0504);
const IS_GAME: AndroidAttr = attr("isGame", 0x0101_03f4);
const HAS_FRAGILE_USER_DATA: AndroidAttr = attr("hasFragileUserData", 0x0101_059a);
const LARGE_HEAP: AndroidAttr = attr("largeHeap", 0x0101_035a);
const MULTI_ARCH: AndroidAttr = attr("multiArch", 0x0101_048e);
const SUPPORTS_RTL: AndroidAttr = attr("supportsRtl", 0x0101_03af);
const TEST_ONLY: AndroidAttr = attr("testOnly", 0x0101_0272);
const USE_EMBEDDED_DEX: AndroidAttr = attr("useEmbeddedDex", 0x0101_059e);
const USES_NON_SDK_API: AndroidAttr = attr("usesNonSdkApi", 0x0101_058e);
const VM_SAFE_MODE: AndroidAttr = attr("vmSafeMode", 0x0101_02b8);
const ATTRIBUTIONS_USER_VISIBLE: AndroidAttr = attr("attributionsAreUserVisible", 0x0101_064b);
const ON_BACK_INVOKED: AndroidAttr = attr("enableOnBackInvokedCallback", 0x0101_066c);
const AUDIO_PLAYBACK_CAPTURE: AndroidAttr = attr("allowAudioPlaybackCapture", 0x0101_0601);
const HARDWARE_ACCELERATED: AndroidAttr = attr("hardwareAccelerated", 0x0101_02d3);
const LEGACY_EXTERNAL_STORAGE: AndroidAttr = attr("requestLegacyExternalStorage", 0x0101_0603);
const CLEARTEXT_TRAFFIC: AndroidAttr = attr("usesCleartextTraffic", 0x0101_04ec);
const UI_OPTIONS: AndroidAttr = attr("uiOptions", 0x0101_0398);
const APP_CATEGORY: AndroidAttr = attr("appCategory", 0x0101_0545);
const BANNER: AndroidAttr = attr("banner", 0x0101_03f2);
const DESCRIPTION: AndroidAttr = attr("description", 0x0101_0020);
const LOGO: AndroidAttr = attr("logo", 0x0101_02be);
const NETWORK_SECURITY_CONFIG: AndroidAttr = attr("networkSecurityConfig", 0x0101_0527);
const ROUND_ICON: AndroidAttr = attr("roundIcon", 0x0101_052c);
const DATA_EXTRACTION_RULES: AndroidAttr = attr("dataExtractionRules", 0x0101_063e);
const LOCALE_CONFIG: AndroidAttr = attr("localeConfig", 0x0101_065b);
const CLASS_LOADER: AndroidAttr = attr("classLoader", 0x0101_056b);
const ZYGOTE_PRELOAD_NAME: AndroidAttr = attr("zygotePreloadName", 0x0101_059d);
const CROSS_UID_SWITCH_FROM_BELOW: AndroidAttr =
    attr("allowCrossUidActivitySwitchFromBelow", 0x0101_06a1);
const MANAGE_SPACE_ACTIVITY: AndroidAttr = attr("manageSpaceActivity", 0x0101_0004);
const BACKUP_AGENT: AndroidAttr = attr("backupAgent", 0x0101_027f);
const KILL_AFTER_RESTORE: AndroidAttr = attr("killAfterRestore", 0x0101_029c);
const RESTORE_ANY_VERSION: AndroidAttr = attr("restoreAnyVersion", 0x0101_02ba);
const FULL_BACKUP_ONLY: AndroidAttr = attr("fullBackupOnly", 0x0101_0473);
const BACKUP_IN_FOREGROUND: AndroidAttr = attr("backupInForeground", 0x0101_051a);
const FULL_BACKUP_CONTENT: AndroidAttr = attr("fullBackupContent", 0x0101_04eb);
const PERSISTENT: AndroidAttr = attr("persistent", 0x0101_000d);
const RESIZEABLE_ACTIVITY: AndroidAttr = attr("resizeableActivity", 0x0101_04f6);
const APP_COMPONENT_FACTORY: AndroidAttr = attr("appComponentFactory", 0x0101_057a);
const GWP_ASAN_MODE: AndroidAttr = attr("gwpAsanMode", 0x0101_0616);
const MEMTAG_MODE: AndroidAttr = attr("memtagMode", 0x0101_0624);
const NATIVE_HEAP_ZERO_INIT: AndroidAttr = attr("nativeHeapZeroInitialized", 0x0101_0625);
const RAW_EXTERNAL_STORAGE: AndroidAttr = attr("requestRawExternalStorageAccess", 0x0101_0645);
const KNOWN_EMBEDDING_CERTS: AndroidAttr = attr("knownActivityEmbeddingCerts", 0x0101_066a);
// <manifest>
const VERSION_CODE: AndroidAttr = attr("versionCode", 0x0101_021b);
const VERSION_CODE_MAJOR: AndroidAttr = attr("versionCodeMajor", 0x0101_0576);
const VERSION_NAME: AndroidAttr = attr("versionName", 0x0101_021c);
const COMPILE_SDK: AndroidAttr = attr("compileSdkVersion", 0x0101_0572);
const COMPILE_SDK_CODENAME: AndroidAttr = attr("compileSdkVersionCodename", 0x0101_0573);
const INSTALL_LOCATION: AndroidAttr = attr("installLocation", 0x0101_02b7);
const TARGET_SANDBOX: AndroidAttr = attr("targetSandboxVersion", 0x0101_054c);
const ISOLATED_SPLITS: AndroidAttr = attr("isolatedSplits", 0x0101_054b);
// <supports-screens>
const SMALL_SCREENS: AndroidAttr = attr("smallScreens", 0x0101_0284);
const NORMAL_SCREENS: AndroidAttr = attr("normalScreens", 0x0101_0285);
const LARGE_SCREENS: AndroidAttr = attr("largeScreens", 0x0101_0286);
const XLARGE_SCREENS: AndroidAttr = attr("xlargeScreens", 0x0101_02bf);
const RESIZEABLE: AndroidAttr = attr("resizeable", 0x0101_028d);
const ANY_DENSITY: AndroidAttr = attr("anyDensity", 0x0101_026c);
const REQUIRES_SMALLEST_WIDTH: AndroidAttr = attr("requiresSmallestWidthDp", 0x0101_0364);
const COMPATIBLE_WIDTH_LIMIT: AndroidAttr = attr("compatibleWidthLimitDp", 0x0101_0365);
const LARGEST_WIDTH_LIMIT: AndroidAttr = attr("largestWidthLimitDp", 0x0101_0366);
// <profileable>
const PROFILEABLE_SHELL: AndroidAttr = attr("shell", 0x0101_0594);

// android.os.Build.VERSION_CODES used by the parser defaults.
const DONUT: i32 = 4;
const GINGERBREAD: i32 = 9;
const ICE_CREAM_SANDWICH: i32 = 14;
const N: i32 = 24;
const P: i32 = 28;
const Q: i32 = 29;
const R: i32 = 30;

pub(crate) const APPLICATION_UIDS: std::ops::RangeInclusive<u32> = 10_000..=19_999;
// ApplicationInfo.flags
pub(super) const FLAG_SYSTEM: i32 = 1;
const FLAG_PERSISTENT: i32 = 1 << 3;
const FLAG_HAS_CODE: i32 = 1 << 2;
const FLAG_ALLOW_TASK_REPARENTING: i32 = 1 << 5;
const FLAG_ALLOW_CLEAR_USER_DATA: i32 = 1 << 6;
const FLAG_TEST_ONLY: i32 = 1 << 8;
pub(super) const FLAG_DEBUGGABLE: i32 = 1 << 1;
const FLAG_SUPPORTS_SMALL_SCREENS: i32 = 1 << 9;
const FLAG_SUPPORTS_NORMAL_SCREENS: i32 = 1 << 10;
const FLAG_SUPPORTS_LARGE_SCREENS: i32 = 1 << 11;
const FLAG_RESIZEABLE_FOR_SCREENS: i32 = 1 << 12;
const FLAG_SUPPORTS_SCREEN_DENSITIES: i32 = 1 << 13;
const FLAG_VM_SAFE_MODE: i32 = 1 << 14;
const FLAG_ALLOW_BACKUP: i32 = 1 << 15;
const FLAG_KILL_AFTER_RESTORE: i32 = 1 << 16;
const FLAG_RESTORE_ANY_VERSION: i32 = 1 << 17;
const FLAG_SUPPORTS_XLARGE_SCREENS: i32 = 1 << 19;
const FLAG_LARGE_HEAP: i32 = 1 << 20;
const FLAG_STOPPED: i32 = 1 << 21;
const FLAG_SUPPORTS_RTL: i32 = 1 << 22;
const FLAG_INSTALLED: i32 = 1 << 23;
const FLAG_IS_GAME: i32 = 1 << 25;
const FLAG_FULL_BACKUP_ONLY: i32 = 1 << 26;
const FLAG_USES_CLEARTEXT_TRAFFIC: i32 = 1 << 27;
pub(super) const FLAG_EXTRACT_NATIVE_LIBS: i32 = 1 << 28;
const FLAG_HARDWARE_ACCELERATED: i32 = 1 << 29;
const FLAG_MULTIARCH: i32 = 1 << 31;
// ApplicationInfo.privateFlags
pub(super) const PRIVATE_FLAG_PRIVILEGED: i32 = 1 << 3;
#[cfg(feature = "keystore")]
pub(super) const PRIVATE_FLAG_PRODUCT: i32 = 1 << 19;
const PRIVATE_FLAG_CANT_SAVE_STATE: i32 = 1 << 1;
pub(super) const PRIVATE_FLAG_DEFAULT_TO_DE_STORAGE: i32 = 1 << 5;
const PRIVATE_FLAG_DIRECT_BOOT_AWARE: i32 = 1 << 6;
pub(super) const PRIVATE_FLAG_SIGNED_WITH_PLATFORM_KEY: i32 = 1 << 20;
const PRIVATE_FLAG_PARTIALLY_DIRECT_BOOT_AWARE: i32 = 1 << 8;
const PRIVATE_FLAG_INSTANT: i32 = 1 << 7;
const PRIVATE_FLAG_RESIZEABLE: i32 = 1 << 10;
const PRIVATE_FLAG_UNRESIZEABLE: i32 = 1 << 11;
const PRIVATE_FLAG_RESIZEABLE_VIA_SDK_VERSION: i32 = 1 << 12;
const PRIVATE_FLAG_BACKUP_IN_FOREGROUND: i32 = 1 << 13;
const PRIVATE_FLAG_USES_NON_SDK_API: i32 = 1 << 22;
pub(super) const PRIVATE_FLAG_PROFILEABLE_BY_SHELL: i32 = 1 << 23;
const PRIVATE_FLAG_HAS_FRAGILE_USER_DATA: i32 = 1 << 24;
const PRIVATE_FLAG_USE_EMBEDDED_DEX: i32 = 1 << 25;
const PRIVATE_FLAG_CLEAR_ON_FAILED_RESTORE: i32 = 1 << 26;
const PRIVATE_FLAG_AUDIO_PLAYBACK_CAPTURE: i32 = 1 << 27;
const PRIVATE_FLAG_LEGACY_EXTERNAL_STORAGE: i32 = 1 << 29;
const PRIVATE_FLAG_NATIVE_HEAP_POINTER_TAGGING: i32 = 1 << 31;

impl ApplicationInfo {
    /// Settings.writePackageListLPrInternal, for a regular installation
    /// of user 0. The permission owner supplies the GIDs in Android order.
    /// A complete list also needs the system packages before publication.
    pub(crate) fn package_list_row(
        &self,
        gids: &[u32],
        installer: Option<&str>,
    ) -> io::Result<String> {
        use super::manifest::is_package_name;
        let package = self
            .item
            .package_name
            .as_deref()
            .ok_or_else(|| invalid("missing package name"))?;
        if !is_package_name(package)
            || !APPLICATION_UIDS.contains(&(self.uid as u32))
            || self.flags & FLAG_INSTALLED == 0
            || self.is_system_or_platform_signed()
            || installer.is_some_and(|name| !is_package_name(name))
            || gids.iter().any(|&gid| gid > i32::MAX as u32)
        {
            return Err(invalid("unsupported package list identity"));
        }
        let root = if self.private_flags & PRIVATE_FLAG_DEFAULT_TO_DE_STORAGE != 0 {
            "/data/user_de/0"
        } else {
            "/data/user/0"
        };
        let path = format!("{root}/{package}");
        let se_info = default_se_info(self.target_sdk_version);
        if self.data_dir.as_ref() != Some(&path) || self.se_info.as_ref() != Some(&se_info) {
            return Err(invalid("package list installation mismatch"));
        }
        let groups = if gids.is_empty() {
            "none".to_owned()
        } else {
            gids.iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(",")
        };
        Ok(format!(
            "{package} {} {} {path} {se_info} {groups} {} {} {} {}\n",
            self.uid,
            u8::from(self.flags & FLAG_DEBUGGABLE != 0),
            u8::from(self.private_flags & PRIVATE_FLAG_PROFILEABLE_BY_SHELL != 0),
            self.long_version_code,
            u8::from(self.private_flags_ext & PRIVATE_FLAG_EXT_PROFILEABLE != 0),
            installer.unwrap_or("@null")
        ))
    }

    /// The modern fullscreen subset of r1 CompatibilityInfo. Refuse size
    /// limits and legacy layouts instead of assuming the device density.
    pub(crate) fn supports_native_display(&self) -> bool {
        const NATIVE: i32 = FLAG_SUPPORTS_LARGE_SCREENS
            | FLAG_SUPPORTS_XLARGE_SCREENS
            | FLAG_RESIZEABLE_FOR_SCREENS
            | FLAG_SUPPORTS_SCREEN_DENSITIES;
        self.target_sdk_version >= 26
            && self.requires_smallest_width_dp == 0
            && self.compatible_width_limit_dp == 0
            && self.largest_width_limit_dp == 0
            && self.flags & NATIVE == NATIVE
    }

    pub(crate) fn is_test_only(&self) -> bool {
        self.flags & FLAG_TEST_ONLY != 0
    }

    pub(crate) fn is_system_or_platform_signed(&self) -> bool {
        self.flags & FLAG_SYSTEM != 0
            || self.private_flags & PRIVATE_FLAG_SIGNED_WITH_PLATFORM_KEY != 0
    }

    /// r1 ActivityManagerService.attachApplicationLocked uses the legacy
    /// Build.SERIAL only for non-instant apps targeting an API before P.
    pub(crate) fn needs_legacy_build_serial(&self) -> bool {
        self.target_sdk_version < P && self.private_flags & PRIVATE_FLAG_INSTANT == 0
    }
}

// ApplicationInfo.privateFlagsExt
const PRIVATE_FLAG_EXT_PROFILEABLE: i32 = 1 << 0;
const PRIVATE_FLAG_EXT_ATTRIBUTIONS_USER_VISIBLE: i32 = 1 << 2;
const PRIVATE_FLAG_EXT_ON_BACK_INVOKED: i32 = 1 << 3;

/// `PackageManager` request flags this module answers. The `MATCH_*`
/// filters never hide an installed, enabled package of user 0; the others
/// change nothing while the package declares no metadata or libraries.
pub(crate) const GET_META_DATA: i64 = 0x80;
const MATCH_DISABLED_COMPONENTS: i64 = 0x200;
pub(crate) const GET_SHARED_LIBRARY_FILES: i64 = 0x400;
const MATCH_DIRECT_BOOT_UNAWARE: i64 = 0x4_0000;
const MATCH_DIRECT_BOOT_AWARE: i64 = 0x8_0000;
pub(super) const ANSWERED_FLAGS: i64 = GET_META_DATA
    | MATCH_DISABLED_COMPONENTS
    | GET_SHARED_LIBRARY_FILES
    | 0x2000 // MATCH_UNINSTALLED_PACKAGES
    | 0x8000 // MATCH_DISABLED_UNTIL_USED_COMPONENTS
    | MATCH_DIRECT_BOOT_UNAWARE
    | MATCH_DIRECT_BOOT_AWARE
    | 0x1000_0000; // MATCH_DIRECT_BOOT_AUTO

/// `StorageManager.UUID_DEFAULT`, the internal volume:
/// 41217664-9172-527a-b3d5-edabb50a7d69.
const UUID_DEFAULT: (i64, i64) = (0x4121_7664_9172_527a, 0xb3d5_edab_b50a_7d69_u64 as i64);
/// `UserHandle.USER_NULL`, the `showUserIcon` default.
const USER_NULL: i32 = -10000;
/// `ApplicationInfo.HIDDEN_API_ENFORCEMENT_DEFAULT`.
const HIDDEN_API_DEFAULT: i32 = -1;
/// `ApplicationInfo.CATEGORY_UNDEFINED`.
const CATEGORY_UNDEFINED: i32 = -1;

fn unsupported(what: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::Unsupported, what.into())
}
fn invalid(what: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, what.into())
}

/// The install record PackageManager keeps for a package (`PackageSetting`)
/// and the state of user 0, as far as the answers here need them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PackageState {
    /// `/data/app/~~<random>/<package>-<random>`, see [`code_path`].
    pub(crate) code_path: String,
    pub(crate) app_id: i32,
    /// `SELinuxMMAC.getSeInfo`, chosen at install.
    pub(crate) se_info: String,
    pub(crate) primary_cpu_abi: Option<String>,
    pub(crate) first_install_time: i64,
    pub(crate) last_update_time: i64,
    /// `PackageUserState.isStopped`: set at install, cleared when the
    /// activity authority first starts the package.
    pub(crate) stopped: bool,
    /// The other APKs. Android reads them from the code directory, not from
    /// its settings, and here they come from the admitted app.
    pub(crate) splits: Vec<crate::android::admission::Split>,
}

/// `PackageManagerServiceUtils.getNextCodePath`: two levels named from 16
/// random bytes each, URL-safe Base64 with padding.
pub(crate) fn code_path(package: &str, first: &[u8; 16], second: &[u8; 16]) -> String {
    format!(
        "/data/app/~~{}/{package}-{}",
        base64_url(first),
        base64_url(second)
    )
}

fn base64_url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[(n >> (18 - 6 * i)) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// `SELinuxMMAC.getSeInfo` for a package that matches no signature stanza,
/// is not privileged and is not on a system partition.
pub(crate) fn default_se_info(seinfo_target_sdk: i32) -> String {
    format!("default:targetSdkVersion={seinfo_target_sdk}")
}

/// The declared attributes of one element, read with r1 `TypedArray` rules.
struct Element<'a> {
    tag: &'static str,
    attributes: &'a [Attribute],
}

impl Element<'_> {
    fn value(&self, attr: AndroidAttr) -> Option<&Value> {
        find(self.attributes, attr)
    }
    fn reference(&self, attr: AndroidAttr) -> io::Error {
        unsupported(format!(
            "<{}> android:{} is a resource reference",
            self.tag, attr.name
        ))
    }
    fn bool(&self, default: bool, attr: AndroidAttr) -> io::Result<bool> {
        match self.value(attr) {
            None => Ok(default),
            Some(Value::Bool(value)) => Ok(*value),
            Some(Value::Int(value)) => Ok(*value != 0),
            Some(_) => Err(self.reference(attr)),
        }
    }
    /// `TypedArray.getInt`: a boolean reads as -1 (true) or 0.
    fn int(&self, default: i32, attr: AndroidAttr) -> io::Result<i32> {
        match self.value(attr) {
            None => Ok(default),
            Some(Value::Int(value)) => Ok(*value as i32),
            Some(Value::Bool(value)) => Ok(-i32::from(*value)),
            Some(_) => Err(self.reference(attr)),
        }
    }
    fn resource(&self, attr: AndroidAttr) -> io::Result<i32> {
        match self.value(attr) {
            None => Ok(0),
            Some(Value::Reference(id)) => Ok(*id as i32),
            Some(_) => Err(unsupported(format!(
                "<{}> android:{} is not a resource",
                self.tag, attr.name
            ))),
        }
    }
    fn string(&self, attr: AndroidAttr) -> io::Result<Option<String>> {
        match self.value(attr) {
            None => Ok(None),
            Some(Value::Str(value)) => Ok(Some(value.clone())),
            Some(_) => Err(self.reference(attr)),
        }
    }
    /// `anInt(1, …)` then `PackageImpl.set…Supported(int)`: 1 leaves the
    /// value unset, a negative value is true.
    fn tristate(&self, attr: AndroidAttr) -> io::Result<Option<bool>> {
        Ok(match self.int(1, attr)? {
            1 => None,
            value => Some(value < 0),
        })
    }
}

/// `ParsingUtils.buildClassName`.
fn class_name(package: &str, name: Option<String>) -> Option<String> {
    let name = name.filter(|name| !name.is_empty())?;
    Some(if name.starts_with('.') {
        format!("{package}{name}")
    } else if !name.contains('.') {
        format!("{package}.{name}")
    } else {
        name
    })
}

/// `FrameworkParsingPackageUtils.validateName` without file name checks.
fn valid_name(name: &str, require_separator: bool) -> bool {
    // An empty segment passes, so `.ReminderActivity` is a task affinity.
    (!require_separator || name.contains('.'))
        && name.split('.').all(|segment| {
            let mut chars = segment.chars();
            chars.next().is_none_or(|c| c.is_ascii_alphabetic())
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

/// `ComponentParseUtils.buildCompoundName`.
/// `ComponentParseUtils.buildProcessName`: the process a component declares,
/// or that of its application.
fn component_process(
    manifest: &Manifest,
    app: &ApplicationInfo,
    component: &Element<'_>,
) -> io::Result<Option<String>> {
    match component.string(PROCESS)?.filter(|name| !name.is_empty()) {
        None => Ok(app.process_name.clone()),
        Some(name) => compound_name(&manifest.package, &name, "process").map(Some),
    }
}

/// Whether a component of the package runs outside the process of the app.
pub(crate) fn has_other_process(manifest: &Manifest, app: &ApplicationInfo) -> bool {
    (manifest.processes.iter()).any(|name| {
        compound_name(&manifest.package, name, "process")
            .ok()
            .as_ref()
            != app.process_name.as_ref()
    })
}

fn reserved_global_process(package: &str, name: &str) -> bool {
    if name == package {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    matches!(lower.as_str(), "system" | "android" | "com.android" | "dev.aether")
        || lower.starts_with("android.")
        || lower.starts_with("com.android.")
        || lower.starts_with("dev.aether.")
}

/// Validates and resolves an `android:process` declaration according to Android
/// 15 `FrameworkParsingPackageUtils.validateName` / `ComponentParseUtils.buildProcessName`
/// and ADR 110. Global names must be valid dot-separated identifiers and never
/// alias reserved platform namespaces.
pub(crate) fn valid_process_name(package: &str, name: &str) -> Result<String, &'static str> {
    if name.is_empty() {
        return Err("processo inválido");
    }
    if let Some(sub) = name.strip_prefix(':') {
        if sub.is_empty() || !valid_name(sub, false) {
            return Err("processo inválido");
        }
        return Ok(format!("{package}{name}"));
    }
    if reserved_global_process(package, name) {
        return Err("processo global reservado");
    }
    if !valid_name(name, true) {
        return Err("processo inválido");
    }
    Ok(name.to_owned())
}

/// Exact set of resolved process names declared in the signed manifest of an
/// app (ADR 110). Used as the trust boundary instead of package-prefix checks.
pub(crate) fn declared_processes(manifest: &Manifest) -> Result<Vec<String>, &'static str> {
    let mut resolved = vec![manifest.package.clone()];
    for raw in &manifest.processes {
        let name = valid_process_name(&manifest.package, raw)?;
        if !resolved.contains(&name) {
            resolved.push(name);
        }
    }
    Ok(resolved)
}

fn compound_name(package: &str, name: &str, kind: &str) -> io::Result<String> {
    if let Some(sub) = name.strip_prefix(':') {
        if sub.is_empty() || !valid_name(sub, false) {
            return Err(invalid(format!("bad {kind} name {name}")));
        }
        return Ok(format!("{package}{name}"));
    }
    if name != "system" && !valid_name(name, true) {
        return Err(invalid(format!("bad {kind} name {name}")));
    }
    Ok(name.to_owned())
}

fn sdk_level(value: Option<&str>, default: i32, what: &str) -> io::Result<i32> {
    match value {
        None => Ok(default),
        Some(value) => value
            .parse()
            .map_err(|_| unsupported(format!("{what} codename {value}"))),
    }
}

/// The parts of the r1 `AndroidPackage` the answers read.
struct Parsed {
    info: ApplicationInfo,
    version_code: i32,
    version_code_major: i32,
    version_name: Option<String>,
    compile_sdk: i32,
    compile_sdk_codename: Option<String>,
    install_location: i32,
    application_metadata: Vec<Vec<Attribute>>,
    resolved_libraries: Vec<super::system_config::ResolvedJavaLibrary>,
}

fn parse_with_libraries(
    manifest: &Manifest,
    libraries: Option<&AbsentOptionalLibraries>,
) -> io::Result<Parsed> {
    // Admission takes no app with one. The platform has the UID of the system.
    if manifest.shared_user_id.is_some() && manifest.package != "android" {
        return Err(unsupported("sharedUserId is not modelled"));
    }
    parse_declarations_with_libraries(manifest, libraries)
}

fn parse_declarations(manifest: &Manifest) -> io::Result<Parsed> {
    parse_declarations_with_libraries(manifest, None)
}

fn parse_declarations_with_libraries(
    manifest: &Manifest,
    libraries: Option<&AbsentOptionalLibraries>,
) -> io::Result<Parsed> {
    let resolved_libraries = if let Some(libraries) = libraries {
        libraries.check(manifest)?;
        libraries.resolved().to_vec()
    } else if manifest.has_requested_java_libraries() {
        return Err(unsupported("Java shared-library resolution missing"));
    } else {
        Vec::new()
    };
    if !manifest.declared.provided_java_libraries.is_empty() {
        // Validate every `<library android:name="..." />` declaration on the
        // provider package (Android 15 r1 ParsingPackageUtils); declaring a
        // dynamic shared library does not alter the provider's ApplicationInfo.
        manifest.provided_java_library_names()?;
    }
    if manifest.declared.has_migration {
        return Err(unsupported("application migration"));
    }
    if manifest.declared.has_processes {
        return Err(unsupported("application <processes>"));
    }
    super::authority::check_properties(manifest)?;
    let package = manifest.package.as_str();
    let declared = &manifest.declared;
    let base = parse_base(manifest)?;
    let long_version_code = base.version();
    let Base {
        root,
        app,
        screens,
        min_sdk,
        target_sdk,
        flags,
        private,
        profileable,
        backup_agent_name,
        version_code,
        version_code_major,
    } = base;
    let mut ext = 0;
    // ParsingPackageUtils.parseBaseApplication: the label is a literal or a
    // resource; a literal fills nonLocalizedLabel.
    let (label_res, non_localized_label) = match app.value(LABEL) {
        None => (0, None),
        Some(Value::Reference(id)) => (*id as i32, None),
        Some(Value::Str(label)) => (0, Some(label.clone())),
        Some(_) => return Err(unsupported("android:label of another type")),
    };
    let mut full_backup_content = 0;
    if flags & FLAG_ALLOW_BACKUP != 0 {
        // "false" is -1, "true" is 0, otherwise the resource.
        full_backup_content = match app.value(FULL_BACKUP_CONTENT) {
            None => 0,
            Some(Value::Reference(id)) => *id as i32,
            Some(Value::Bool(value)) => i32::from(*value) - 1,
            Some(_) => return Err(unsupported("android:fullBackupContent of another type")),
        };
    }
    let task_affinity = match app.string(TASK_AFFINITY)? {
        None => Some(package.to_owned()),
        Some(name) if name.is_empty() => None,
        Some(name) => Some(compound_name(package, &name, "taskAffinity")?),
    };
    let process_name = match app.string(PROCESS)? {
        None => package.to_owned(),
        Some(name) if name.is_empty() => package.to_owned(),
        Some(name) => compound_name(package, &name, "process")?,
    };
    if app.bool(false, CANT_SAVE_STATE)? && process_name != package {
        return Err(invalid(
            "cantSaveState applications can not use custom processes",
        ));
    }
    let class_loader_name = app.string(CLASS_LOADER)?;
    if class_loader_name.as_deref().is_some_and(|name| {
        !matches!(
            name,
            "dalvik.system.PathClassLoader" | "dalvik.system.DelegateLastClassLoader"
        )
    }) {
        return Err(invalid("invalid class loader name"));
    }
    let native_heap_zero_initialized = match app.value(NATIVE_HEAP_ZERO_INIT) {
        None => 0,
        Some(_) => i32::from(app.bool(false, NATIVE_HEAP_ZERO_INIT)?),
    };
    // Parcelling.BuiltIn.ForBoolean: 1 for null, 0 false, -1 true.
    let request_raw_external_storage_access = match app.value(RAW_EXTERNAL_STORAGE) {
        None => 1,
        Some(_) => -i32::from(app.bool(false, RAW_EXTERNAL_STORAGE)?),
    };

    // The hidden API allowlist of SystemConfig holds only system packages.
    for (on, bit) in [
        (profileable, PRIVATE_FLAG_EXT_PROFILEABLE),
        (
            app.bool(false, ATTRIBUTIONS_USER_VISIBLE)?,
            PRIVATE_FLAG_EXT_ATTRIBUTIONS_USER_VISIBLE,
        ),
        (
            app.bool(false, ON_BACK_INVOKED)?,
            PRIVATE_FLAG_EXT_ON_BACK_INVOKED,
        ),
    ] {
        set(&mut ext, on, bit);
    }

    let icon_res = app.resource(ICON)?;
    let class = class_name(package, app.string(NAME)?);
    let info = ApplicationInfo {
        item: ItemInfo {
            name: class.clone(),
            package_name: Some(package.to_owned()),
            label_res,
            non_localized_label,
            icon: icon_res,
            logo: app.resource(LOGO)?,
            banner: app.resource(BANNER)?,
            show_user_icon: USER_NULL,
            archived: false,
            metadata: None,
        },
        task_affinity,
        permission: app.string(PERMISSION)?,
        process_name: Some(process_name),
        class_name: class,
        theme: app.resource(THEME)?,
        flags,
        private_flags: private,
        private_flags_ext: ext,
        requires_smallest_width_dp: screens.int(0, REQUIRES_SMALLEST_WIDTH)?,
        compatible_width_limit_dp: screens.int(0, COMPATIBLE_WIDTH_LIMIT)?,
        largest_width_limit_dp: screens.int(0, LARGEST_WIDTH_LIMIT)?,
        storage_uuid: Some(UUID_DEFAULT),
        native_library_root_requires_isa: true,
        min_sdk_version: min_sdk,
        target_sdk_version: target_sdk,
        enabled: app.bool(true, ENABLED)?,
        install_location: root.int(-1, INSTALL_LOCATION)?,
        manage_space_activity_name: class_name(package, app.string(MANAGE_SPACE_ACTIVITY)?),
        backup_agent_name,
        description_res: app.resource(DESCRIPTION)?,
        ui_options: app.int(0, UI_OPTIONS)?,
        full_backup_content,
        data_extraction_rules_res: app.resource(DATA_EXTRACTION_RULES)?,
        cross_profile: app.bool(false, CROSS_PROFILE)?,
        network_security_config_res: app.resource(NETWORK_SECURITY_CONFIG)?,
        category: app.int(CATEGORY_UNDEFINED, APP_CATEGORY)?,
        target_sandbox_version: root.int(1, TARGET_SANDBOX)?,
        class_loader_name,
        compile_sdk_version: root.int(0, COMPILE_SDK)?,
        compile_sdk_version_codename: root.string(COMPILE_SDK_CODENAME)?,
        app_component_factory: class_name(package, app.string(APP_COMPONENT_FACTORY)?),
        icon_res,
        round_icon_res: app.resource(ROUND_ICON)?,
        hidden_api_policy: HIDDEN_API_DEFAULT,
        zygote_preload_name: app.string(ZYGOTE_PRELOAD_NAME)?,
        gwp_asan_mode: app.int(-1, GWP_ASAN_MODE)?,
        memtag_mode: app.int(-1, MEMTAG_MODE)?,
        native_heap_zero_initialized,
        request_raw_external_storage_access,
        locale_config_res: app.resource(LOCALE_CONFIG)?,
        allow_cross_uid_activity_switch_from_below: app.bool(true, CROSS_UID_SWITCH_FROM_BELOW)?,
        ..ApplicationInfo::default()
    };
    Ok(Parsed {
        version_name: root.string(VERSION_NAME)?,
        compile_sdk: info.compile_sdk_version,
        compile_sdk_codename: info.compile_sdk_version_codename.clone(),
        install_location: info.install_location,
        application_metadata: declared.application_metadata.clone(),
        resolved_libraries,
        version_code,
        version_code_major,
        info: ApplicationInfo {
            long_version_code,
            ..info
        },
    })
}

fn set(target: &mut i32, on: bool, bit: i32) {
    if on {
        *target |= bit;
    }
}

struct Base<'a> {
    root: Element<'a>,
    app: Element<'a>,
    screens: Element<'a>,
    min_sdk: i32,
    target_sdk: i32,
    flags: i32,
    private: i32,
    profileable: bool,
    backup_agent_name: Option<String>,
    version_code: i32,
    version_code_major: i32,
}

impl Base<'_> {
    fn version(&self) -> i64 {
        (i64::from(self.version_code_major) << 32) | i64::from(self.version_code as u32)
    }
}

fn parse_base(manifest: &Manifest) -> io::Result<Base<'_>> {
    let declared = &manifest.declared;
    if let Some(element) = declared.unmodelled.first() {
        return Err(unsupported(format!("{element} is not modelled")));
    }
    let package = manifest.package.as_str();
    let root = Element {
        tag: "manifest",
        attributes: &declared.manifest,
    };
    let app = Element {
        tag: "application",
        attributes: declared.application.as_deref().unwrap_or(&[]),
    };
    if declared.application.is_none() {
        return Err(unsupported("a package without <application>"));
    }
    let screens = Element {
        tag: "supports-screens",
        attributes: declared.supports_screens.as_deref().unwrap_or(&[]),
    };
    if root.bool(false, ISOLATED_SPLITS)? {
        return Err(unsupported("isolatedSplits"));
    }
    if app.value(KNOWN_EMBEDDING_CERTS).is_some() {
        return Err(unsupported("knownActivityEmbeddingCerts"));
    }
    let min_sdk = sdk_level(manifest.min_sdk.as_deref(), 1, "minSdkVersion")?;
    let target_sdk = sdk_level(manifest.target_sdk.as_deref(), min_sdk, "targetSdkVersion")?;

    // This image has no `public.libraries` list of a vendor, so none of them
    // exists. `SharedLibrariesImpl` passes over an optional one, and asks for
    // the others only of an app for API 31 or later.
    for attributes in &declared.native_libraries {
        let library = Element {
            tag: "uses-native-library",
            attributes,
        };
        let name = library.string(NAME)?;
        if let Some(name) = name
            && target_sdk > R
            && library.bool(true, attr("required", 0x0101_028e))?
        {
            return Err(unsupported(format!("the native library {name}, which it requires")));
        }
    }

    let backup = app.bool(true, ALLOW_BACKUP)?;
    let mut flags = 0;
    let mut private = 0;
    set(
        &mut private,
        declared.partially_direct_boot_aware,
        PRIVATE_FLAG_PARTIALLY_DIRECT_BOOT_AWARE,
    );
    let mut backup_agent_name = None;
    if backup {
        backup_agent_name = class_name(package, app.string(BACKUP_AGENT)?);
        if backup_agent_name.is_some() {
            set(
                &mut flags,
                app.bool(true, KILL_AFTER_RESTORE)?,
                FLAG_KILL_AFTER_RESTORE,
            );
            set(
                &mut flags,
                app.bool(false, RESTORE_ANY_VERSION)?,
                FLAG_RESTORE_ANY_VERSION,
            );
            set(
                &mut flags,
                app.bool(false, FULL_BACKUP_ONLY)?,
                FLAG_FULL_BACKUP_ONLY,
            );
            set(
                &mut private,
                app.bool(false, BACKUP_IN_FOREGROUND)?,
                PRIVATE_FLAG_BACKUP_IN_FOREGROUND,
            );
        }
    }
    let persistent = app.bool(false, PERSISTENT)?;
    if persistent {
        // The pinned framework has unconditional persistence. Never infer
        // persistence for an ordinary package or a feature-dependent entry.
        if manifest.package != "android"
            || manifest.shared_user_id.as_deref() != Some("android.uid.system")
            || app
                .value(attr("persistentWhenFeatureAvailable", 0x0101_0563))
                .is_some()
        {
            return Err(unsupported("persistent applications"));
        }
        flags |= FLAG_PERSISTENT;
    }
    match app.value(RESIZEABLE_ACTIVITY) {
        None => set(
            &mut private,
            target_sdk >= N,
            PRIVATE_FLAG_RESIZEABLE_VIA_SDK_VERSION,
        ),
        Some(_) => {
            let bit = if app.bool(true, RESIZEABLE_ACTIVITY)? {
                PRIVATE_FLAG_RESIZEABLE
            } else {
                PRIVATE_FLAG_UNRESIZEABLE
            };
            private |= bit;
        }
    }
    // PackageInfoUtils.appInfoFlags, before the state flags.
    let screen = |value: Option<bool>, since: i32| value.unwrap_or(target_sdk >= since);
    let small = screen(screens.tristate(SMALL_SCREENS)?, DONUT);
    let normal = screens.tristate(NORMAL_SCREENS)?.unwrap_or(true);
    let large = screen(screens.tristate(LARGE_SCREENS)?, DONUT);
    let xlarge = screen(screens.tristate(XLARGE_SCREENS)?, GINGERBREAD);
    let resizeable = screen(screens.tristate(RESIZEABLE)?, DONUT);
    let any_density = screen(screens.tristate(ANY_DENSITY)?, DONUT);
    if target_sdk < DONUT || !(small || normal || large || xlarge || resizeable || any_density) {
        // adjustPackageToBeUnresizeableAndUnpipable also rewrites activities.
        return Err(unsupported("packages that are not resizeable for screens"));
    }
    for (on, bit) in [
        (
            app.bool(target_sdk >= ICE_CREAM_SANDWICH, HARDWARE_ACCELERATED)?,
            FLAG_HARDWARE_ACCELERATED,
        ),
        (backup, FLAG_ALLOW_BACKUP),
        (app.bool(false, DEBUGGABLE)?, FLAG_DEBUGGABLE),
        (app.bool(false, VM_SAFE_MODE)?, FLAG_VM_SAFE_MODE),
        (app.bool(true, HAS_CODE)?, FLAG_HAS_CODE),
        (
            app.bool(false, ALLOW_TASK_REPARENTING)?,
            FLAG_ALLOW_TASK_REPARENTING,
        ),
        (
            app.bool(true, ALLOW_CLEAR_USER_DATA)?,
            FLAG_ALLOW_CLEAR_USER_DATA,
        ),
        (app.bool(false, LARGE_HEAP)?, FLAG_LARGE_HEAP),
        (
            app.bool(target_sdk < P, CLEARTEXT_TRAFFIC)?,
            FLAG_USES_CLEARTEXT_TRAFFIC,
        ),
        (app.bool(false, SUPPORTS_RTL)?, FLAG_SUPPORTS_RTL),
        (app.bool(false, TEST_ONLY)?, FLAG_TEST_ONLY),
        (app.bool(false, MULTI_ARCH)?, FLAG_MULTIARCH),
        (
            app.bool(true, EXTRACT_NATIVE_LIBS)?,
            FLAG_EXTRACT_NATIVE_LIBS,
        ),
        (app.bool(false, IS_GAME)?, FLAG_IS_GAME),
        (small, FLAG_SUPPORTS_SMALL_SCREENS),
        (normal, FLAG_SUPPORTS_NORMAL_SCREENS),
        (large, FLAG_SUPPORTS_LARGE_SCREENS),
        (xlarge, FLAG_SUPPORTS_XLARGE_SCREENS),
        (resizeable, FLAG_RESIZEABLE_FOR_SCREENS),
        (any_density, FLAG_SUPPORTS_SCREEN_DENSITIES),
    ] {
        set(&mut flags, on, bit);
    }
    let mut profileable = true;
    let mut profileable_by_shell = false;
    for attributes in &declared.profileable {
        let element = Element {
            tag: "profileable",
            attributes,
        };
        profileable_by_shell |= element.bool(false, PROFILEABLE_SHELL)?;
        profileable &= element.bool(true, ENABLED)?;
    }
    let default_to_de = app.bool(false, DEFAULT_TO_DE_STORAGE)?;
    for (on, bit) in [
        (
            profileable && profileable_by_shell,
            PRIVATE_FLAG_PROFILEABLE_BY_SHELL,
        ),
        (
            app.bool(false, USE_EMBEDDED_DEX)?,
            PRIVATE_FLAG_USE_EMBEDDED_DEX,
        ),
        (default_to_de, PRIVATE_FLAG_DEFAULT_TO_DE_STORAGE),
        (
            app.bool(false, DIRECT_BOOT_AWARE)?,
            PRIVATE_FLAG_DIRECT_BOOT_AWARE,
        ),
        (
            app.bool(true, ALLOW_CLEAR_ON_FAILED_RESTORE)?,
            PRIVATE_FLAG_CLEAR_ON_FAILED_RESTORE,
        ),
        (
            app.bool(target_sdk >= Q, AUDIO_PLAYBACK_CAPTURE)?,
            PRIVATE_FLAG_AUDIO_PLAYBACK_CAPTURE,
        ),
        (
            app.bool(target_sdk < Q, LEGACY_EXTERNAL_STORAGE)?,
            PRIVATE_FLAG_LEGACY_EXTERNAL_STORAGE,
        ),
        (
            app.bool(false, USES_NON_SDK_API)?,
            PRIVATE_FLAG_USES_NON_SDK_API,
        ),
        (
            app.bool(false, HAS_FRAGILE_USER_DATA)?,
            PRIVATE_FLAG_HAS_FRAGILE_USER_DATA,
        ),
        (
            app.bool(false, CANT_SAVE_STATE)?,
            PRIVATE_FLAG_CANT_SAVE_STATE,
        ),
        (
            app.bool(true, ALLOW_NATIVE_HEAP_POINTER_TAGGING)?,
            PRIVATE_FLAG_NATIVE_HEAP_POINTER_TAGGING,
        ),
    ] {
        set(&mut private, on, bit);
    }
    let version_code = root.int(0, VERSION_CODE)?;
    let version_code_major = root.int(0, VERSION_CODE_MAJOR)?;
    Ok(Base {
        root,
        app,
        screens,
        min_sdk,
        target_sdk,
        flags,
        private,
        profileable,
        backup_agent_name,
        version_code,
        version_code_major,
    })
}

#[cfg(feature = "keystore")]
pub(super) struct ImageFields {
    pub(super) flags: i32,
    pub(super) private_flags: i32,
    pub(super) target_sdk_version: i32,
    pub(super) long_version_code: i64,
}

/// A fresh image has no previous package to migrate.
/// Library, process and application property declarations do not enter
/// these four PackageSetting fields. Never return this as ApplicationInfo.
#[cfg(feature = "keystore")]
pub(super) fn image_info(manifest: &Manifest) -> io::Result<ImageFields> {
    let info = parse_base(manifest)?;
    Ok(ImageFields {
        flags: info.flags,
        private_flags: info.private,
        target_sdk_version: info.target_sdk,
        long_version_code: info.version(),
    })
}

/// PackageSetting flags precede user-specific installed and stopped flags.
#[cfg(all(test, feature = "keystore"))]
pub(super) fn scan_info(manifest: &Manifest) -> io::Result<ApplicationInfo> {
    scan_info_with_libraries(manifest, None)
}

#[cfg(feature = "keystore")]
pub(super) fn scan_info_with_libraries(
    manifest: &Manifest,
    libraries: Option<&AbsentOptionalLibraries>,
) -> io::Result<ApplicationInfo> {
    Ok(parse_with_libraries(manifest, libraries)?.info)
}

/// `android:debuggable` as the parser reads it.
#[cfg(feature = "keystore")]
pub(crate) fn debuggable(manifest: &Manifest) -> io::Result<bool> {
    let Some(attributes) = &manifest.declared.application else {
        return Ok(false);
    };
    let app = Element {
        tag: "application",
        attributes,
    };
    app.bool(false, DEBUGGABLE)
}

/// The effective `targetSdkVersion` of a manifest, as the parser reads it.
pub(crate) fn target_sdk(manifest: &Manifest) -> io::Result<i32> {
    let min_sdk = sdk_level(manifest.min_sdk.as_deref(), 1, "minSdkVersion")?;
    sdk_level(manifest.target_sdk.as_deref(), min_sdk, "targetSdkVersion")
}

fn check_flags(flags: i64) -> io::Result<()> {
    if flags & !ANSWERED_FLAGS != 0 {
        return Err(unsupported(format!(
            "request flags {:#x}",
            flags & !ANSWERED_FLAGS
        )));
    }
    Ok(())
}

/// Attaches verified platform shared Java libraries (`sharedLibraryFiles` and
/// `sharedLibraryInfos`) to an `ApplicationInfo`, matching Android 15 r1
/// `PackageInfoUtils` and `ActivityManagerService.STOCK_PM_FLAGS`.
pub(crate) fn apply_shared_libraries(
    info: &mut ApplicationInfo,
    libraries: &[super::system_config::ResolvedJavaLibrary],
) {
    if libraries.is_empty() {
        return;
    }
    info.shared_library_files = Some(libraries.iter().map(|lib| lib.path.clone()).collect());
    info.shared_library_infos = Some(
        libraries
            .iter()
            .map(|lib| {
                crate::android::package::parcel_info::SharedLibraryInfo::builtin(
                    &lib.name, &lib.path,
                )
            })
            .collect(),
    );
}

/// `generateApplicationInfo` for user 0, with the state applied.
fn application(
    parsed: &Parsed,
    state: &PackageState,
    flags: i64,
    create_timestamp: i64,
) -> io::Result<ApplicationInfo> {
    let code = state.code_path.as_str();
    // The platform stays where the image has it.
    let platform = parsed.info.item.package_name.as_deref() == Some("android")
        && code.starts_with("/system/framework/");
    if (!platform && !code.starts_with("/data/app/~~")) || code.ends_with('/') {
        return Err(invalid("code path outside /data/app"));
    }
    let mut info = parsed.info.clone();
    if flags & GET_META_DATA != 0 {
        info.item.metadata = app_metadata::bundle(&parsed.application_metadata)?;
    }
    if flags & GET_SHARED_LIBRARY_FILES != 0 {
        apply_shared_libraries(&mut info, &parsed.resolved_libraries);
    }
    // updateApplicationInfo with an installed, enabled user state.
    if state.stopped {
        info.flags |= FLAG_STOPPED;
    }
    install(
        &mut info,
        code,
        &format!("{code}/base.apk"),
        state.app_id,
        create_timestamp,
    );
    info.se_info = Some(state.se_info.clone());
    info.primary_cpu_abi = state.primary_cpu_abi.clone();
    if !state.splits.is_empty() {
        let paths: Vec<_> = (state.splits.iter())
            .map(|split| format!("{code}/{}", split.file()))
            .collect();
        info.split_names = Some(split_names(state));
        info.split_public_source_dirs = Some(paths.clone());
        info.split_source_dirs = Some(paths);
    }
    Ok(info)
}

fn split_names(state: &PackageState) -> Vec<String> {
    state.splits.iter().map(|split| split.name.clone()).collect()
}

fn install(info: &mut ApplicationInfo, code: &str, apk: &str, uid: i32, create_timestamp: i64) {
    let package = info.item.package_name.as_deref().unwrap_or_default();
    info.flags |= FLAG_INSTALLED;
    info.se_info_user = Some(":complete".into());
    // initForUser for USER_SYSTEM.
    info.uid = uid;
    let credential = format!("/data/user/0/{package}");
    let device = format!("/data/user_de/0/{package}");
    info.data_dir = Some(
        if info.private_flags & PRIVATE_FLAG_DEFAULT_TO_DE_STORAGE != 0 {
            device.clone()
        } else {
            credential.clone()
        },
    );
    info.credential_protected_data_dir = Some(credential);
    info.device_protected_data_dir = Some(device);
    // The scan sets code and native library paths.
    info.scan_source_dir = Some(code.to_owned());
    info.scan_public_source_dir = Some(code.to_owned());
    info.source_dir = Some(apk.to_owned());
    info.public_source_dir = Some(apk.to_owned());
    info.native_library_root_dir = Some(format!("{code}/lib"));
    info.native_library_dir = Some(format!("{code}/lib/arm64"));
    info.create_timestamp = create_timestamp;
}

#[path = "app_components.rs"]
mod app_components;
#[path = "app_metadata.rs"]
mod app_metadata;
#[path = "app_provider.rs"]
mod app_provider;
#[path = "app_service.rs"]
mod app_service;
#[path = "component_state.rs"]
mod component_state;
#[path = "launcher.rs"]
mod launcher;
pub(crate) use app_components::{PARTS, complete};
#[cfg(any(test, feature = "keystore"))]
pub(crate) use app_provider::binding_providers;
pub(super) use app_provider::provider_classes;
pub(crate) use app_provider::{
    GET_URI_PERMISSION_PATTERNS, offered_provider_with_libraries, process_providers,
    provider_class, provider_info,
};
pub(super) use component_state::ComponentStates;

#[path = "settings_provider.rs"]
mod settings_provider;
pub(crate) use app_service::{
    accepting_receivers, accepting_services, described_services, offered_activity, offered_with_libraries, receiver_info, service_info,
};
pub(super) use app_service::{matching_receivers, matching_services};
pub(crate) use launcher::{FLAG_NO_HISTORY, activity_info, launcher_info};
#[cfg(feature = "keystore")]
pub(crate) use settings_provider::{SETTINGS_APK, settings_provider};

/// `IPackageManager.getApplicationInfo` for user 0.
#[cfg(test)]
pub(crate) fn application_info(
    manifest: &Manifest,
    state: &PackageState,
    flags: i64,
    create_timestamp: i64,
) -> io::Result<ApplicationInfo> {
    application_info_with_libraries(manifest, state, flags, create_timestamp, None)
}

pub(crate) fn application_info_with_libraries(
    manifest: &Manifest,
    state: &PackageState,
    flags: i64,
    create_timestamp: i64,
    libraries: Option<&AbsentOptionalLibraries>,
) -> io::Result<ApplicationInfo> {
    let parsed = parse_with_libraries(manifest, libraries)?;
    check_flags(flags)?;
    application(&parsed, state, flags, create_timestamp)
}

/// `IPackageManager.getPackageInfo` for user 0
/// (`PackageInfoUtils.generateWithComponents` without components).
pub(crate) fn package_info(
    manifest: &Manifest,
    state: &PackageState,
    flags: i64,
    create_timestamp: i64,
) -> io::Result<PackageInfo> {
    package_info_with_libraries(manifest, state, flags, create_timestamp, None)
}

pub(crate) fn package_info_with_libraries(
    manifest: &Manifest,
    state: &PackageState,
    flags: i64,
    create_timestamp: i64,
    libraries: Option<&AbsentOptionalLibraries>,
) -> io::Result<PackageInfo> {
    let parsed = parse_with_libraries(manifest, libraries)?;
    check_flags(flags)?;
    let info = application(&parsed, state, flags, create_timestamp)?;
    Ok(PackageInfo {
        package_name: info.item.package_name.clone(),
        split_names: Some(split_names(state)),
        version_code: parsed.version_code,
        version_code_major: parsed.version_code_major,
        version_name: parsed.version_name.clone(),
        split_revision_codes: Some(state.splits.iter().map(|split| split.revision).collect()),
        shared_user_id: manifest.shared_user_id.clone(),
        application_info: Some(info),
        first_install_time: state.first_install_time,
        last_update_time: state.last_update_time,
        install_location: parsed.install_location,
        compile_sdk_version: parsed.compile_sdk,
        compile_sdk_version_codename: parsed.compile_sdk_codename.clone(),
        ..PackageInfo::default()
    })
}

#[cfg(test)]
mod tests {
    use super::super::{inspection, parcel_info};
    use super::*;

    const CAPTURES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/quickcore/r1-counter-captures.txt"
    ));

    /// The first reference reply for an `IPackageManager` code.
    fn reference(code: &str) -> Vec<u8> {
        let field = |line: &str, key: &str| {
            line.split(' ')
                .find_map(|part| part.strip_prefix(key)?.strip_prefix('='))
                .map(str::to_owned)
        };
        let id = CAPTURES
            .lines()
            .find(|line| {
                field(line, "dir").as_deref() == Some("request")
                    && field(line, "interface").as_deref()
                        == Some("android.content.pm.IPackageManager")
                    && field(line, "code").as_deref() == Some(code)
            })
            .and_then(|line| field(line, "id"))
            .unwrap();
        let reply = CAPTURES
            .lines()
            .find(|line| {
                field(line, "dir").as_deref() == Some("reply")
                    && field(line, "id").as_deref() == Some(&id)
            })
            .unwrap();
        let hex = field(reply, "hex").unwrap();
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect()
    }

    fn counter() -> Manifest {
        let apk = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/visual-probes/build/counter-unsigned.apk"
        );
        inspection::inspect_file(std::path::Path::new(apk))
            .unwrap()
            .manifest
    }

    fn java_library(name: &str, required: Option<bool>) -> Vec<Attribute> {
        let mut attributes = vec![Attribute {
            namespace: Some("http://schemas.android.com/apk/res/android".into()),
            name: "name".into(),
            resource_id: Some(0x0101_0003),
            value: Value::Str(name.into()),
        }];
        if let Some(required) = required {
            attributes.push(Attribute {
                namespace: Some("http://schemas.android.com/apk/res/android".into()),
                name: "required".into(),
                resource_id: Some(0x0101_028e),
                value: Value::Bool(required),
            });
        }
        attributes
    }

    #[test]
    fn optional_java_libraries_need_exact_absence_proof() -> io::Result<()> {
        use super::super::system_config::{Collector, Partition};
        let mut manifest = counter();
        let baseline = application_info(&manifest, &reference_state(), 0, 0)?;
        manifest.declared.requested_java_libraries =
            vec![java_library("example.absent", Some(false))];
        let mut config = Collector::new(false);
        assert!(application_info(&manifest, &reference_state(), 0, 0).is_err());
        let proof = config.resolve_absent_optional_libraries(&manifest, &[])?;
        assert_eq!(
            application_info_with_libraries(&manifest, &reference_state(), 0, 0, Some(&proof))?,
            baseline
        );
        assert!(baseline.shared_library_files.is_none());
        manifest.declared.has_processes = true;
        assert!(
            application_info_with_libraries(&manifest, &reference_state(), 0, 0, Some(&proof))
                .is_err()
        );
        manifest.declared.has_processes = false;
        manifest
            .declared
            .requested_java_libraries
            .push(java_library("example.absent", None));
        assert!(
            config
                .resolve_absent_optional_libraries(&manifest, &[])
                .is_err()
        );
        assert!(
            application_info_with_libraries(&manifest, &reference_state(), 0, 0, Some(&proof))
                .is_err()
        );
        manifest.declared.requested_java_libraries =
            vec![java_library("example.absent", Some(true))];
        assert!(
            config
                .resolve_absent_optional_libraries(&manifest, &[])
                .is_err()
        );
        manifest.declared.requested_java_libraries =
            vec![java_library("example.absent", Some(false))];
        assert!(
            config
                .resolve_absent_optional_libraries(&manifest, &["example.absent".into()])
                .is_err()
        );
        config.read(r#"<permissions><apex-library name="example.absent" file="/apex/x/javalib/a.jar"/></permissions>"#, Partition::Device)?;
        assert!(
            config
                .resolve_absent_optional_libraries(&manifest, &[])
                .is_err()
        );
        let mut config = Collector::new(false);
        config.read(
            r#"<permissions><library name="other"/></permissions>"#,
            Partition::Platform,
        )?;
        assert!(
            config
                .resolve_absent_optional_libraries(&manifest, &[])
                .is_err()
        );
        manifest.declared.requested_java_libraries = vec![java_library("../unsafe", Some(false))];
        assert!(
            Collector::new(false)
                .resolve_absent_optional_libraries(&manifest, &[])
                .is_err()
        );
        Ok(())
    }

    /// The install the reference PackageManager made in the capture session.
    fn reference_state() -> PackageState {
        let first = [
            0x0d, 0x18, 0x90, 0x65, 0xe5, 0xd5, 0xa7, 0xc2, 0x90, 0x5e, 0x05, 0x00, 0x52, 0xdd,
            0x15, 0x14,
        ];
        let second = [
            0x17, 0xf1, 0x1b, 0x05, 0x4f, 0xb5, 0x8a, 0xbf, 0x43, 0x1d, 0xb3, 0x45, 0xee, 0xa6,
            0x53, 0xe1,
        ];
        PackageState {
            code_path: code_path("dev.aether.probes.counter", &first, &second),
            app_id: 10009,
            // Observed in this environment's reference; see the task notes.
            se_info: default_se_info(10000),
            primary_cpu_abi: None,
            first_install_time: 1_797_572_248_884,
            last_update_time: 1_797_572_248_884,
            stopped: false,
            splits: Vec::new(),
        }
    }

    #[test]
    fn package_list_uses_installed_fields_and_keeps_permission_order() {
        let mut info = application_info(&counter(), &reference_state(), 0, 0).unwrap();
        assert!(
            info.package_list_row(&[], None).is_err(),
            "pre-AET-170 label"
        );
        info.se_info = Some(default_se_info(info.target_sdk_version));
        info.long_version_code = (1 << 32) + 1;
        info.private_flags |=
            PRIVATE_FLAG_PROFILEABLE_BY_SHELL | PRIVATE_FLAG_DEFAULT_TO_DE_STORAGE;
        info.data_dir = info.device_protected_data_dir.clone();
        let row = info
            .package_list_row(&[3003, 3001], Some("dev.aether.installer"))
            .unwrap();
        assert!(row.contains(" /data/user_de/0/dev.aether.probes.counter "));
        assert!(row.ends_with(" 3003,3001 1 4294967297 1 dev.aether.installer\n"));
        for installer in ["@system", "", "a.b\nother", "a.b c"] {
            assert!(info.package_list_row(&[], Some(installer)).is_err());
        }
        assert!(info.package_list_row(&[u32::MAX], None).is_err());
        info.data_dir = info.credential_protected_data_dir.clone();
        assert!(info.package_list_row(&[], None).is_err());
        info.data_dir = info.device_protected_data_dir.clone();
        info.uid = 1000;
        assert!(info.package_list_row(&[], None).is_err());
        info.uid = 10009;
        info.item.package_name = Some("a.b\nother".into());
        assert!(info.package_list_row(&[], None).is_err());
    }

    #[test]
    fn code_paths_use_the_r1_format() {
        let state = reference_state();
        assert_eq!(
            state.code_path,
            "/data/app/~~DRiQZeXVp8KQXgUAUt0VFA==/dev.aether.probes.counter-F_EbBU-1ir9DHbNF7qZT4Q=="
        );
        assert_eq!(base64_url(&[0xfb, 0xff]), "-_8=");
    }

    #[test]
    fn direct_launcher_requires_export_and_supported_attributes() {
        let mut manifest = counter();
        let app = application_info(&manifest, &reference_state(), 0, 0).unwrap();
        let info = launcher_info(&manifest, &app, false).unwrap();
        assert_eq!(info.task_affinity, app.task_affinity);
        let attrs = manifest.declared.launcher.as_mut().unwrap();
        let duplicate = attrs[0].clone();
        attrs.push(duplicate);
        assert!(launcher_info(&manifest, &app, false).is_err());
        let attrs = manifest.declared.launcher.as_mut().unwrap();
        attrs.pop();
        attrs
            .iter_mut()
            .find(|a| a.name == "exported")
            .unwrap()
            .value = Value::Bool(false);
        assert!(launcher_info(&manifest, &app, false).is_err());
    }

    #[test]
    fn counter_application_info_equals_the_reference_reply() {
        let reply = reference("9");
        let expected = parcel_info::read_application_reply(&reply)
            .unwrap()
            .unwrap();
        let built = application_info(
            &counter(),
            &reference_state(),
            GET_META_DATA,
            expected.create_timestamp,
        )
        .unwrap();
        assert_eq!(built, expected);
        assert_eq!(parcel_info::application_reply(Some(&built)), reply);
    }

    #[test]
    fn counter_package_info_equals_the_reference_reply() {
        let reply = reference("3");
        let expected = parcel_info::read_package_reply(&reply).unwrap().unwrap();
        let timestamp = expected.application_info.as_ref().unwrap().create_timestamp;
        let built = package_info(&counter(), &reference_state(), 0x1000_0000, timestamp).unwrap();
        assert_eq!(built, expected);
        assert_eq!(parcel_info::package_reply(Some(&built)), reply);
    }

    #[test]
    fn unanswered_requests_and_declarations_are_refused() {
        let manifest = counter();
        let state = reference_state();
        for flags in [0x1, 0x40, 0x100, 0x1000, 0x800_0000] {
            let error = package_info(&manifest, &state, flags, 0).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Unsupported, "{flags:#x}");
        }
        let mut declared = manifest.clone();
        declared
            .declared
            .unmodelled
            .push("<application>/<uses-library>".into());
        let error = application_info(&declared, &state, 0, 0).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Unsupported);
        let mut dependency = manifest.clone();
        dependency.declared.has_processes = true;
        assert!(application_info(&dependency, &state, 0, 0).is_err());
        #[cfg(feature = "keystore")]
        assert_eq!(
            image_info(&dependency).unwrap().flags,
            image_info(&manifest).unwrap().flags
        );
        let mut metadata = manifest.clone();
        metadata.declared.application_metadata = vec![Vec::new()];
        let plain = application_info(&metadata, &state, 0, 0).unwrap();
        assert_eq!(plain.item.metadata, None);
        // A declaration without a name is never answered as absent.
        let error = application_info(&metadata, &state, GET_META_DATA, 0).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidData);
    }

    #[test]
    fn a_missing_native_library_stops_only_who_requires_it() {
        let state = reference_state();
        let mut manifest = counter();
        let mut ask = |required: Option<bool>, target: &str| {
            let mut library = vec![Attribute {
                namespace: Some("http://schemas.android.com/apk/res/android".into()),
                name: "name".into(),
                resource_id: Some(0x0101_0003),
                value: Value::Str("libOpenCL.so".into()),
            }];
            library.extend(required.map(|required| Attribute {
                namespace: Some("http://schemas.android.com/apk/res/android".into()),
                name: "required".into(),
                resource_id: Some(0x0101_028e),
                value: Value::Bool(required),
            }));
            manifest.declared.native_libraries = vec![library];
            manifest.target_sdk = Some(target.into());
            application_info(&manifest, &state, 0, 0).map(|_| ()).map_err(|e| e.kind())
        };
        assert_eq!(ask(Some(false), "35"), Ok(()));
        assert_eq!(ask(None, "35"), Err(ErrorKind::Unsupported));
        assert_eq!(ask(Some(true), "31"), Err(ErrorKind::Unsupported));
        assert_eq!(ask(Some(true), "30"), Ok(()));
    }

    #[test]
    fn names_follow_the_r1_rules() {
        assert_eq!(
            class_name("a.b", Some(".App".into())).as_deref(),
            Some("a.b.App")
        );
        assert_eq!(
            class_name("a.b", Some("App".into())).as_deref(),
            Some("a.b.App")
        );
        assert_eq!(class_name("a.b", Some(String::new())), None);
        assert_eq!(compound_name("a.b", ":ui", "process").unwrap(), "a.b:ui");
        assert_eq!(compound_name("a.b", "system", "process").unwrap(), "system");
        let affinity = |name| compound_name("a.b", name, "taskAffinity");
        assert_eq!(affinity(".ReminderActivity").unwrap(), ".ReminderActivity");
        assert!(affinity("._x").is_err() && affinity(".9").is_err());
        assert!(compound_name("a.b", ":", "process").is_err());
        assert!(compound_name("a.b", "single", "process").is_err());
        assert!(compound_name("a.b", "x.9y", "taskAffinity").is_err());
    }

    #[test]
    fn verified_staged_java_libraries_populate_shared_library_fields_and_roundtrip() -> io::Result<()> {
        use super::super::system_config::{Collector, Partition};
        let mut config = Collector::new(false);
        config.read(
            r#"<permissions>
                <library name="com.android.location.provider" file="/system/framework/com.android.location.provider.jar" />
                <library name="com.example.unstaged" file="/system/framework/unstaged.jar" />
            </permissions>"#,
            Partition::Platform,
        )?;
        let staged = ["/system/framework/com.android.location.provider.jar"];

        let mut manifest = counter();
        manifest.declared.requested_java_libraries = vec![vec![
            Attribute {
                name: "name".into(),
                namespace: Some("http://schemas.android.com/apk/res/android".into()),
                resource_id: Some(NAME.id),
                value: Value::Str("com.android.location.provider".into()),
            },
            Attribute {
                name: "required".into(),
                namespace: Some("http://schemas.android.com/apk/res/android".into()),
                resource_id: Some(0x0101_028e),
                value: Value::Bool(true),
            },
        ]];

        // Required library without staged JAR is strictly refused.
        assert!(
            config
                .resolve_java_libraries(&manifest, &[], &[])
                .is_err()
        );

        // Required library with verified XML + staged JAR resolves cleanly.
        let proof = config.resolve_java_libraries(&manifest, &[], &staged)?;
        assert_eq!(proof.resolved().len(), 1);
        assert_eq!(proof.resolved()[0].name, "com.android.location.provider");
        assert_eq!(
            proof.resolved()[0].path,
            "/system/framework/com.android.location.provider.jar"
        );

        // Without GET_SHARED_LIBRARY_FILES, both fields remain None (r1 PackageInfoUtils).
        let plain = application_info_with_libraries(&manifest, &reference_state(), 0, 0, Some(&proof))?;
        assert!(plain.shared_library_files.is_none());
        assert!(plain.shared_library_infos.is_none());

        // With GET_SHARED_LIBRARY_FILES, both sharedLibraryFiles and sharedLibraryInfos populate
        // and round-trip identically through the Android 15 parcel format.
        let with_libs = application_info_with_libraries(
            &manifest,
            &reference_state(),
            GET_SHARED_LIBRARY_FILES,
            0,
            Some(&proof),
        )?;
        assert_eq!(
            with_libs.shared_library_files.as_deref(),
            Some(&["/system/framework/com.android.location.provider.jar".to_owned()][..])
        );
        assert_eq!(
            with_libs.shared_library_infos.as_deref(),
            Some(&[parcel_info::SharedLibraryInfo::builtin(
                "com.android.location.provider",
                "/system/framework/com.android.location.provider.jar",
            )][..])
        );
        let wire = parcel_info::application_reply(Some(&with_libs));
        let decoded = parcel_info::read_application_reply(&wire)?.unwrap();
        assert_eq!(decoded, with_libs);

        // Unstaged required or optional declared library must still be refused.
        manifest.declared.requested_java_libraries = vec![vec![
            Attribute {
                name: "name".into(),
                namespace: Some("http://schemas.android.com/apk/res/android".into()),
                resource_id: Some(NAME.id),
                value: Value::Str("com.example.unstaged".into()),
            },
            Attribute {
                name: "required".into(),
                namespace: Some("http://schemas.android.com/apk/res/android".into()),
                resource_id: Some(0x0101_028e),
                value: Value::Bool(false),
            },
        ]];
        assert!(
            config
                .resolve_java_libraries(&manifest, &[], &staged)
                .is_err()
        );
        Ok(())
    }
}
