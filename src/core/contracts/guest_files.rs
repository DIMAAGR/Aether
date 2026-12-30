//! Identidade e caminhos do Android no contrato de arquivos do convidado.
//! As operações sobre descritores comparam caminhos em bytes, sem NUL.

use crate::core::constants::android::{apk, identity, storage};

/// Inclui IDs isolados e outras faixas acima dos aplicativos regulares.
pub(crate) const fn at_or_above_app_uid(uid: u32) -> bool {
    uid % identity::PER_USER_RANGE >= identity::FIRST_APPLICATION_UID
}

pub(crate) const SYSTEM_UID: u32 = identity::SYSTEM_UID;
pub(crate) const APK_DATA: &str = storage::APK_DATA;
pub(crate) const APK_TEMP: &str = storage::APK_TEMP;
pub(crate) const SYSTEM_DATA: &str = storage::SYSTEM_DATA;
pub(crate) const SYSTEM: &[u8] = storage::SYSTEM_DATA_DIR.as_bytes();
pub(crate) const TRUSTED_ROOTS: &[u8] = storage::TRUSTED_ROOTS.as_bytes();
pub(crate) const FRAMEWORK_RES_APK: &[u8] = apk::FRAMEWORK_RES_APK.as_bytes();
