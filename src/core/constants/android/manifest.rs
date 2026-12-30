//! Atributos de manifesto Android. Os leitores aceitam o nome ou o ID de recurso.
//! IDs públicos de core/res/res/values/public-final.xml da referência r1.

#[derive(Clone, Copy, Debug)]
pub(crate) struct AndroidAttr {
    pub(crate) name: &'static str,
    pub(crate) id: u32,
}

const fn attr(name: &'static str, id: u32) -> AndroidAttr {
    AndroidAttr { name, id }
}

pub(crate) const ACCOUNT_TYPE: AndroidAttr = attr("accountType", 0x0101_028f);
pub(crate) const ALLOW_BACKUP: AndroidAttr = attr("allowBackup", 0x0101_0280);
pub(crate) const ALLOW_CLEAR_ON_FAILED_RESTORE: AndroidAttr =
    attr("allowClearUserDataOnFailedRestore", 0x0101_0600);
pub(crate) const ALLOW_CLEAR_USER_DATA: AndroidAttr = attr("allowClearUserData", 0x0101_0005);
pub(crate) const ALLOW_EMBEDDED: AndroidAttr = attr("allowEmbedded", 0x0101_03f5);
pub(crate) const ALLOW_NATIVE_HEAP_POINTER_TAGGING: AndroidAttr =
    attr("allowNativeHeapPointerTagging", 0x0101_0612);
pub(crate) const ALLOW_TASK_REPARENTING: AndroidAttr = attr("allowTaskReparenting", 0x0101_0204);
pub(crate) const ALLOW_UNTRUSTED_ACTIVITY_EMBEDDING: AndroidAttr =
    attr("allowUntrustedActivityEmbedding", 0x0101_0669);
pub(crate) const ALWAYS_RETAIN_TASK_STATE: AndroidAttr = attr("alwaysRetainTaskState", 0x0101_0203);
pub(crate) const ANY_DENSITY: AndroidAttr = attr("anyDensity", 0x0101_026c);
pub(crate) const APP_CATEGORY: AndroidAttr = attr("appCategory", 0x0101_0545);
pub(crate) const APP_COMPONENT_FACTORY: AndroidAttr = attr("appComponentFactory", 0x0101_057a);
pub(crate) const ATTRIBUTIONS_USER_VISIBLE: AndroidAttr =
    attr("attributionsAreUserVisible", 0x0101_064b);
pub(crate) const ATTRIBUTION_TAGS: AndroidAttr = attr("attributionTags", 0x0101_0642);
pub(crate) const AUDIO_PLAYBACK_CAPTURE: AndroidAttr =
    attr("allowAudioPlaybackCapture", 0x0101_0601);
pub(crate) const AUTHORITIES: AndroidAttr = attr("authorities", 0x0101_0018);
pub(crate) const AUTO_REMOVE: AndroidAttr = attr("autoRemoveFromRecents", 0x0101_0447);
/// Atributo interno da plataforma.
pub(crate) const BACKGROUND: AndroidAttr = attr("backgroundPermission", 0x0112_0019);
pub(crate) const BACKUP_AGENT: AndroidAttr = attr("backupAgent", 0x0101_027f);
pub(crate) const BACKUP_IN_FOREGROUND: AndroidAttr = attr("backupInForeground", 0x0101_051a);
pub(crate) const BANNER: AndroidAttr = attr("banner", 0x0101_03f2);
pub(crate) const CANT_SAVE_STATE: AndroidAttr = attr("cantSaveState", 0x0101_056e);
pub(crate) const CLASS_LOADER: AndroidAttr = attr("classLoader", 0x0101_056b);
pub(crate) const CLEARTEXT_TRAFFIC: AndroidAttr = attr("usesCleartextTraffic", 0x0101_04ec);
pub(crate) const CLEAR_TASK_ON_LAUNCH: AndroidAttr = attr("clearTaskOnLaunch", 0x0101_0015);
pub(crate) const COLOR_MODE: AndroidAttr = attr("colorMode", 0x0101_054a);
pub(crate) const COMPATIBLE_WIDTH_LIMIT: AndroidAttr = attr("compatibleWidthLimitDp", 0x0101_0365);
pub(crate) const COMPILE_SDK: AndroidAttr = attr("compileSdkVersion", 0x0101_0572);
pub(crate) const COMPILE_SDK_CODENAME: AndroidAttr = attr("compileSdkVersionCodename", 0x0101_0573);
pub(crate) const CONFIG_CHANGES: AndroidAttr = attr("configChanges", 0x0101_001f);
pub(crate) const CROSS_PROFILE: AndroidAttr = attr("crossProfile", 0x0101_060e);
pub(crate) const CROSS_UID_SWITCH_FROM_BELOW: AndroidAttr =
    attr("allowCrossUidActivitySwitchFromBelow", 0x0101_06a1);
pub(crate) const CUSTOM_TOKENS: AndroidAttr = attr("customTokens", 0x0101_033b);
pub(crate) const DATA_EXTRACTION_RULES: AndroidAttr = attr("dataExtractionRules", 0x0101_063e);
pub(crate) const DEBUGGABLE: AndroidAttr = attr("debuggable", 0x0101_000f);
pub(crate) const DEFAULT: AndroidAttr = attr("defaultLocale", 0x0101_0688);
pub(crate) const DEFAULT_TO_DE_STORAGE: AndroidAttr =
    attr("defaultToDeviceProtectedStorage", 0x0101_0504);
pub(crate) const DESCRIPTION: AndroidAttr = attr("description", 0x0101_0020);
pub(crate) const DIRECT_BOOT_AWARE: AndroidAttr = attr("directBootAware", 0x0101_0505);
pub(crate) const DOCUMENT_MODE: AndroidAttr = attr("documentLaunchMode", 0x0101_0445);
pub(crate) const ENABLED: AndroidAttr = attr("enabled", 0x0101_000e);
pub(crate) const ENABLE_VR_MODE: AndroidAttr = attr("enableVrMode", 0x0101_0525);
pub(crate) const EXCLUDE_FROM_RECENTS: AndroidAttr = attr("excludeFromRecents", 0x0101_0017);
pub(crate) const EXPORTED: AndroidAttr = attr("exported", 0x0101_0010);
pub(crate) const EXTRACT_NATIVE_LIBS: AndroidAttr = attr("extractNativeLibs", 0x0101_04ea);
pub(crate) const FINISH_ON_CLOSE_SYSTEM_DIALOGS: AndroidAttr =
    attr("finishOnCloseSystemDialogs", 0x0101_02a7);
pub(crate) const FINISH_ON_TASK_LAUNCH: AndroidAttr = attr("finishOnTaskLaunch", 0x0101_0014);
pub(crate) const FLAGS: AndroidAttr = attr("permissionFlags", 0x0101_03c7);
pub(crate) const FORCE_QUERYABLE: AndroidAttr = attr("forceQueryable", 0x0101_0608);
pub(crate) const FOREGROUND_SERVICE_TYPE: AndroidAttr = attr("foregroundServiceType", 0x0101_0599);
pub(crate) const FULL_BACKUP_CONTENT: AndroidAttr = attr("fullBackupContent", 0x0101_04eb);
pub(crate) const FULL_BACKUP_ONLY: AndroidAttr = attr("fullBackupOnly", 0x0101_0473);
pub(crate) const GL_ES_VERSION: AndroidAttr = attr("glEsVersion", 0x0101_0281);
pub(crate) const GRANT_URI_PERMISSIONS: AndroidAttr = attr("grantUriPermissions", 0x0101_001b);
pub(crate) const GROUP: AndroidAttr = attr("permissionGroup", 0x0101_000a);
pub(crate) const GWP_ASAN_MODE: AndroidAttr = attr("gwpAsanMode", 0x0101_0616);
pub(crate) const HARDWARE_ACCELERATED: AndroidAttr = attr("hardwareAccelerated", 0x0101_02d3);
pub(crate) const HAS_CODE: AndroidAttr = attr("hasCode", 0x0101_000c);
pub(crate) const HAS_FRAGILE_USER_DATA: AndroidAttr = attr("hasFragileUserData", 0x0101_059a);
pub(crate) const HOST: AndroidAttr = attr("host", 0x0101_0028);
pub(crate) const ICON: AndroidAttr = attr("icon", 0x0101_0002);
pub(crate) const IMMERSIVE: AndroidAttr = attr("immersive", 0x0101_02c0);
pub(crate) const INHERIT_SHOW_WHEN_LOCKED: AndroidAttr = attr("inheritShowWhenLocked", 0x0101_059c);
pub(crate) const INIT_ORDER: AndroidAttr = attr("initOrder", 0x0101_001a);
pub(crate) const INSTALL_LOCATION: AndroidAttr = attr("installLocation", 0x0101_02b7);
pub(crate) const ISOLATED_SPLITS: AndroidAttr = attr("isolatedSplits", 0x0101_054b);
pub(crate) const IS_GAME: AndroidAttr = attr("isGame", 0x0101_03f4);
pub(crate) const IS_SPLIT_REQUIRED: AndroidAttr = attr("isSplitRequired", 0x0101_0591);
pub(crate) const KILL_AFTER_RESTORE: AndroidAttr = attr("killAfterRestore", 0x0101_029c);
pub(crate) const KNOWN_EMBEDDING_CERTS: AndroidAttr =
    attr("knownActivityEmbeddingCerts", 0x0101_066a);
pub(crate) const LABEL: AndroidAttr = attr("label", 0x0101_0001);
pub(crate) const LARGEST_WIDTH_LIMIT: AndroidAttr = attr("largestWidthLimitDp", 0x0101_0366);
pub(crate) const LARGE_HEAP: AndroidAttr = attr("largeHeap", 0x0101_035a);
pub(crate) const LARGE_SCREENS: AndroidAttr = attr("largeScreens", 0x0101_0286);
pub(crate) const LAUNCH_MODE: AndroidAttr = attr("launchMode", 0x0101_001d);
pub(crate) const LEGACY_EXTERNAL_STORAGE: AndroidAttr =
    attr("requestLegacyExternalStorage", 0x0101_0603);
pub(crate) const LOCALE_CONFIG: AndroidAttr = attr("localeConfig", 0x0101_065b);
pub(crate) const LOCK_TASK_MODE: AndroidAttr = attr("lockTaskMode", 0x0101_04ed);
pub(crate) const LOGO: AndroidAttr = attr("logo", 0x0101_02be);
pub(crate) const MANAGE_SPACE_ACTIVITY: AndroidAttr = attr("manageSpaceActivity", 0x0101_0004);
pub(crate) const MAX_ASPECT_RATIO: AndroidAttr = attr("maxAspectRatio", 0x0101_0560);
pub(crate) const MAX_RECENTS: AndroidAttr = attr("maxRecents", 0x0101_0446);
pub(crate) const MAX_SDK: AndroidAttr = attr("maxSdkVersion", 0x0101_0271);
pub(crate) const MEMTAG_MODE: AndroidAttr = attr("memtagMode", 0x0101_0624);
pub(crate) const MIME_TYPE: AndroidAttr = attr("mimeType", 0x0101_0026);
pub(crate) const MIN_ASPECT_RATIO: AndroidAttr = attr("minAspectRatio", 0x0101_059b);
pub(crate) const MIN_SDK: AndroidAttr = attr("minSdkVersion", 0x0101_020c);
pub(crate) const MULTIPROCESS: AndroidAttr = attr("multiprocess", 0x0101_0013);
pub(crate) const MULTI_ARCH: AndroidAttr = attr("multiArch", 0x0101_048e);
pub(crate) const NAME: AndroidAttr = attr("name", 0x0101_0003);
pub(crate) const NATIVE_HEAP_ZERO_INIT: AndroidAttr =
    attr("nativeHeapZeroInitialized", 0x0101_0625);
pub(crate) const NETWORK_SECURITY_CONFIG: AndroidAttr = attr("networkSecurityConfig", 0x0101_0527);
pub(crate) const NORMAL_SCREENS: AndroidAttr = attr("normalScreens", 0x0101_0285);
pub(crate) const NO_HISTORY: AndroidAttr = attr("noHistory", 0x0101_022d);
pub(crate) const ON_BACK_INVOKED: AndroidAttr = attr("enableOnBackInvokedCallback", 0x0101_066c);
pub(crate) const PARENT_ACTIVITY: AndroidAttr = attr("parentActivityName", 0x0101_03a7);
pub(crate) const PATH: AndroidAttr = attr("path", 0x0101_002a);
pub(crate) const PATH_PATTERN: AndroidAttr = attr("pathPattern", 0x0101_002c);
pub(crate) const PATH_PREFIX: AndroidAttr = attr("pathPrefix", 0x0101_002b);
pub(crate) const PERMISSION: AndroidAttr = attr("permission", 0x0101_0006);
pub(crate) const PERSISTABLE_MODE: AndroidAttr = attr("persistableMode", 0x0101_042d);
pub(crate) const PERSISTENT: AndroidAttr = attr("persistent", 0x0101_000d);
pub(crate) const PERSISTENT_WHEN_FEATURE_AVAILABLE: AndroidAttr =
    attr("persistentWhenFeatureAvailable", 0x0101_0563);
pub(crate) const PICTURE_IN_PICTURE: AndroidAttr = attr("supportsPictureInPicture", 0x0101_04f7);
pub(crate) const PORT: AndroidAttr = attr("port", 0x0101_0029);
pub(crate) const PREFERENCES: AndroidAttr = attr("accountPreferences", 0x0101_029f);
pub(crate) const PREFER_MINIMAL_POST_PROCESSING: AndroidAttr =
    attr("preferMinimalPostProcessing", 0x0101_060c);
pub(crate) const PROCESS: AndroidAttr = attr("process", 0x0101_0011);
pub(crate) const PROFILEABLE_SHELL: AndroidAttr = attr("shell", 0x0101_0594);
pub(crate) const PROTECTION_LEVEL: AndroidAttr = attr("protectionLevel", 0x0101_0009);
pub(crate) const RAW_EXTERNAL_STORAGE: AndroidAttr =
    attr("requestRawExternalStorageAccess", 0x0101_0645);
pub(crate) const READ_PERMISSION: AndroidAttr = attr("readPermission", 0x0101_0007);
pub(crate) const RECREATE_ON: AndroidAttr = attr("recreateOnConfigChanges", 0x0101_0547);
pub(crate) const RELINQUISH_TASK_IDENTITY: AndroidAttr =
    attr("relinquishTaskIdentity", 0x0101_0476);
pub(crate) const REQUIRED: AndroidAttr = attr("required", 0x0101_028e);
pub(crate) const REQUIRED_DISPLAY_CATEGORY: AndroidAttr =
    attr("requiredDisplayCategory", 0x0101_0679);
pub(crate) const REQUIRED_FEATURE: AndroidAttr = attr("requiredFeature", 0x0101_0554);
pub(crate) const REQUIRED_NOT_FEATURE: AndroidAttr = attr("requiredNotFeature", 0x0101_0555);
pub(crate) const REQUIRED_SPLIT_TYPES: AndroidAttr = attr("requiredSplitTypes", 0x0101_064e);
pub(crate) const REQUIRES_SMALLEST_WIDTH: AndroidAttr =
    attr("requiresSmallestWidthDp", 0x0101_0364);
pub(crate) const REQUIRE_CONTENT_URI_PERMISSION_FROM_CALLER: AndroidAttr =
    attr("requireContentUriPermissionFromCaller", 0x0101_069b);
pub(crate) const REQ_FIVE_WAY_NAV: AndroidAttr = attr("reqFiveWayNav", 0x0101_0232);
pub(crate) const REQ_HARD_KEYBOARD: AndroidAttr = attr("reqHardKeyboard", 0x0101_0229);
pub(crate) const REQ_KEYBOARD_TYPE: AndroidAttr = attr("reqKeyboardType", 0x0101_0228);
pub(crate) const REQ_NAVIGATION: AndroidAttr = attr("reqNavigation", 0x0101_022a);
pub(crate) const REQ_TOUCH_SCREEN: AndroidAttr = attr("reqTouchScreen", 0x0101_0227);
pub(crate) const RESIZEABLE: AndroidAttr = attr("resizeable", 0x0101_028d);
pub(crate) const RESIZEABLE_ACTIVITY: AndroidAttr = attr("resizeableActivity", 0x0101_04f6);
pub(crate) const RESOURCE: AndroidAttr = attr("resource", 0x0101_0025);
pub(crate) const RESTORE_ANY_VERSION: AndroidAttr = attr("restoreAnyVersion", 0x0101_02ba);
pub(crate) const RESUME_WHILE_PAUSING: AndroidAttr = attr("resumeWhilePausing", 0x0101_04b2);
pub(crate) const REVISION_CODE: AndroidAttr = attr("revisionCode", 0x0101_04d5);
pub(crate) const ROTATION_ANIMATION: AndroidAttr = attr("rotationAnimation", 0x0101_053a);
pub(crate) const ROUND_ICON: AndroidAttr = attr("roundIcon", 0x0101_052c);
pub(crate) const SCHEME: AndroidAttr = attr("scheme", 0x0101_0027);
pub(crate) const SCREEN_ORIENTATION: AndroidAttr = attr("screenOrientation", 0x0101_001e);
pub(crate) const SHARED_USER_ID: AndroidAttr = attr("sharedUserId", 0x0101_000b);
pub(crate) const SHOW_FOR_ALL_USERS: AndroidAttr = attr("showForAllUsers", 0x0101_04ef);
pub(crate) const SHOW_ON_LOCK_SCREEN: AndroidAttr = attr("showOnLockScreen", 0x0101_03c9);
pub(crate) const SHOW_WHEN_LOCKED: AndroidAttr = attr("showWhenLocked", 0x0101_0569);
pub(crate) const SINGLE_USER: AndroidAttr = attr("singleUser", 0x0101_03bf);
pub(crate) const SMALL_ICON: AndroidAttr = attr("smallIcon", 0x0101_029e);
pub(crate) const SMALL_SCREENS: AndroidAttr = attr("smallScreens", 0x0101_0284);
pub(crate) const SOFT_INPUT_MODE: AndroidAttr = attr("windowSoftInputMode", 0x0101_022b);
pub(crate) const SPLIT_NAME: AndroidAttr = attr("splitName", 0x0101_0549);
pub(crate) const SPLIT_TYPES: AndroidAttr = attr("splitTypes", 0x0101_064f);
pub(crate) const STATE_NOT_NEEDED: AndroidAttr = attr("stateNotNeeded", 0x0101_0016);
pub(crate) const STOP_WITH_TASK: AndroidAttr = attr("stopWithTask", 0x0101_036a);
pub(crate) const SUPPORTS_RTL: AndroidAttr = attr("supportsRtl", 0x0101_03af);
pub(crate) const SYNCABLE: AndroidAttr = attr("syncable", 0x0101_0019);
pub(crate) const SYSTEM_USER_ONLY: AndroidAttr = attr("systemUserOnly", 0x0101_068d);
pub(crate) const TARGET_ACTIVITY: AndroidAttr = attr("targetActivity", 0x0101_0202);
pub(crate) const TARGET_SANDBOX: AndroidAttr = attr("targetSandboxVersion", 0x0101_054c);
pub(crate) const TARGET_SDK: AndroidAttr = attr("targetSdkVersion", 0x0101_0270);
pub(crate) const TASK_AFFINITY: AndroidAttr = attr("taskAffinity", 0x0101_0012);
pub(crate) const TEST_ONLY: AndroidAttr = attr("testOnly", 0x0101_0272);
pub(crate) const THEME: AndroidAttr = attr("theme", 0x0101_0000);
pub(crate) const TURN_SCREEN_ON: AndroidAttr = attr("turnScreenOn", 0x0101_056a);
pub(crate) const UI_OPTIONS: AndroidAttr = attr("uiOptions", 0x0101_0398);
pub(crate) const USES_NON_SDK_API: AndroidAttr = attr("usesNonSdkApi", 0x0101_058e);
pub(crate) const USES_PERMISSION_FLAGS: AndroidAttr = attr("usesPermissionFlags", 0x0101_0644);
pub(crate) const USE_EMBEDDED_DEX: AndroidAttr = attr("useEmbeddedDex", 0x0101_059e);
pub(crate) const VALUE: AndroidAttr = attr("value", 0x0101_0024);
pub(crate) const VERSION: AndroidAttr = attr("version", 0x0101_0519);
pub(crate) const VERSION_CODE: AndroidAttr = attr("versionCode", 0x0101_021b);
pub(crate) const VERSION_CODE_MAJOR: AndroidAttr = attr("versionCodeMajor", 0x0101_0576);
pub(crate) const VERSION_NAME: AndroidAttr = attr("versionName", 0x0101_021c);
pub(crate) const VISIBLE_TO_INSTANT_APPS: AndroidAttr = attr("visibleToInstantApps", 0x0101_0531);
pub(crate) const VM_SAFE_MODE: AndroidAttr = attr("vmSafeMode", 0x0101_02b8);
pub(crate) const WRITE_PERMISSION: AndroidAttr = attr("writePermission", 0x0101_0008);
pub(crate) const XLARGE_SCREENS: AndroidAttr = attr("xlargeScreens", 0x0101_02bf);
pub(crate) const ZYGOTE_PRELOAD_NAME: AndroidAttr = attr("zygotePreloadName", 0x0101_059d);

pub(crate) const AUTO_VERIFY: AndroidAttr = attr("autoVerify", 0x0101_04ee);
pub(crate) const PRIORITY: AndroidAttr = attr("priority", 0x0101_001c);
pub(crate) const ORDER: AndroidAttr = attr("order", 0x0101_01ea);
