pub(crate) const EMULATED_ROOT: &str = "/storage/emulated/0";
pub(crate) const SYSTEM_DATA: &str = "u:object_r:system_data_file:s0";
pub(crate) const PROFILE_DATA: &str = "u:object_r:user_profile_data_file:s0";

pub(crate) const APP_DIR_PREFIX: &str = "/data/app/";
pub(crate) const CE_ROLLBACK: &str = "misc_ce/0/rollback";
pub(crate) const CE_SDK_SANDBOX: &str = "misc_ce/0/sdksandbox";
pub(crate) const CURRENT_PROFILES: &str = "misc/profiles/cur/0";
pub(crate) const DE_SDK_SANDBOX: &str = "misc_de/0/sdksandbox";
pub(crate) const PACKAGE_PRIMARY: &str = "/data/system/packages.xml";
pub(crate) const PACKAGE_BACKUP: &str = "/data/system/packages-backup.xml";
pub(crate) const PACKAGE_RESERVE: &str = "/data/system/packages.xml.reservecopy";
pub(crate) const REFERENCE_PROFILES: &str = "misc/profiles/ref";
pub(crate) const RESTRICTIONS_PRIMARY: &str = "/data/system/users/0/package-restrictions.xml";
pub(crate) const RESTRICTIONS_BACKUP: &str = "/data/system/users/0/package-restrictions-backup.xml";
pub(crate) const RESTRICTIONS_RESERVE: &str =
    "/data/system/users/0/package-restrictions.xml.reservecopy";
#[cfg(feature = "keystore")]
pub(crate) const SECURE_SETTINGS: &str = "settings_secure.xml";
pub(crate) const SYSTEM_DATA_DIR: &str = "/data/system";
#[cfg(feature = "keystore")]
pub(crate) const SYSTEM_SETTINGS: &str = "settings_system.xml";
pub(crate) const USER_DE: &str = "user_de/0";
pub(crate) const DATA_DIR: &str = "/data";
pub(crate) const ACCOUNTS_INDEX: &str = "index.tsv";

/// Atributo estendido que guarda a identidade Android de um inode da sessão.
pub(crate) const INODE_ATTRIBUTE: &std::ffi::CStr = c"aether.android.inode";

#[cfg(feature = "keystore")]
pub(crate) const GLOBAL_SETTINGS: &str = "settings_global.xml";
#[cfg(feature = "keystore")]
pub(crate) const CONFIG_SETTINGS: &str = "settings_config.xml";
/// Limite por arquivo XML de configurações do usuário.
#[cfg(feature = "keystore")]
pub(crate) const MAX_SETTINGS_XML: usize = crate::core::constants::units::MIB as usize;

pub(crate) const APK_DATA: &str = "u:object_r:apk_data_file:s0";
pub(crate) const APK_TEMP: &str = "u:object_r:apk_tmp_file:s0";
pub(crate) const TRUSTED_ROOTS: &str = "/apex/com.android.conscrypt/cacerts";

/// Tag, UID, SDK de destino e inodes CE e DE, sem o nome do pacote.
pub(crate) const INSTALL_RECEIPT_HEADER_BYTES: usize =
    4 + size_of::<u32>() + size_of::<i32>() + 2 * size_of::<u64>();
