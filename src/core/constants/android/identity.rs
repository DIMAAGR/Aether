pub(crate) const ROOT_UID: u32 = 0;
pub(crate) const FIRST_APPLICATION_UID: u32 = 10_000;
pub(crate) const LAST_APPLICATION_UID: u32 = 19_999;
pub(crate) const APPLICATION_UIDS: std::ops::RangeInclusive<u32> =
    FIRST_APPLICATION_UID..=LAST_APPLICATION_UID;
pub(crate) const SYSTEM_UID: u32 = 1000;
pub(crate) const PER_USER_RANGE: u32 = 100_000;
pub(crate) const PLATFORM_PACKAGE: &str = "android";

pub(crate) const SHELL_PACKAGE: &str = "com.android.shell";
pub(crate) const SETTINGS_PACKAGE: &str = "com.android.providers.settings";
pub(crate) const FUSED_LOCATION_PACKAGE: &str = "com.android.location.fused";
pub(crate) const SYSTEM_SHARED_USER: &str = "android.uid.system";
#[cfg(feature = "keystore")]
pub(crate) const SHELL_SHARED_USER: &str = "android.uid.shell";

#[cfg(feature = "keystore")]
pub(crate) const SHELL_UID: u32 = 2000;

/// Contextos SELinux com o terminador NUL incluído no protocolo Binder.
pub(crate) const SYSTEM_SERVER_CONTEXT: &[u8] = b"u:r:system_server:s0\0";
pub(crate) const SYSTEM_APP_CONTEXT: &[u8] = b"u:r:system_app:s0\0";

#[cfg(feature = "keystore")]
pub(crate) const AD_SERVICES: &str = "com.android.adservices.api";
#[cfg(feature = "keystore")]
pub(crate) const CONNECTIVITY_RESOURCES: &str = "com.android.connectivity.resources";
#[cfg(feature = "keystore")]
pub(crate) const EXT_SERVICES: &str = "android.ext.services";
#[cfg(feature = "keystore")]
pub(crate) const EXT_SHARED: &str = "android.ext.shared";
#[cfg(feature = "keystore")]
pub(crate) const MODULE_METADATA: &str = "com.android.modulemetadata";
pub(crate) const PACKAGE_INSTALLER: &str = "com.android.packageinstaller";
#[cfg(feature = "keystore")]
pub(crate) const PERMISSION_CONTROLLER: &str = "com.android.permissioncontroller";
#[cfg(feature = "keystore")]
pub(crate) const SAFETY_CENTER_RESOURCES: &str = "com.android.safetycenter.resources";
#[cfg(feature = "keystore")]
pub(crate) const SDK_SANDBOX: &str = "com.android.sdksandbox";
