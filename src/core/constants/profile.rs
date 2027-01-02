//! Caminhos e bibliotecas do perfil Android.

#[cfg(feature = "keystore")]
pub(crate) const AOSP_PROFILE: &str = "essentials/android/aosp-profile";
#[cfg(feature = "keystore")]
pub(crate) const APEX_PREFIX: &str = "/apex/";
#[cfg(feature = "keystore")]
pub(crate) const BASE_LIBRARY: &str = "/system/lib64/libbase.so";
pub(crate) const FRAMEWORK_DIR: &str = "/system/framework/";
#[cfg(feature = "keystore")]
pub(crate) const ICU_DATA: &str = "/apex/com.android.i18n/etc/icu/icudt75l.dat";
#[cfg(feature = "keystore")]
pub(crate) const LEGACY_HTTP_JAR: &str = "/system/framework/org.apache.http.legacy.jar";
#[cfg(feature = "keystore")]
pub(crate) const PERMISSIONS_DIR: &str = "/etc/permissions/";
#[cfg(feature = "keystore")]
pub(crate) const SHA256_STORE: &str = "essentials/android/store/sha256";
#[cfg(feature = "keystore")]
pub(crate) const STORE: &str = "essentials/android/store";
#[cfg(feature = "keystore")]
pub(crate) const SYSTEM_PREFIX: &str = "/system/";
