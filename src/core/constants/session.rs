//! Arquivos da sessão, do snapshot e do volume de aplicativo.

#[cfg(feature = "keystore")]
pub(crate) const CORE_COLLECTED: &str = "session.core.collected";
#[cfg(feature = "keystore")]
pub(crate) const MANIFEST_NAME: &str = "manifest.txt";
#[cfg(feature = "keystore")]
pub(crate) const MANIFEST_PATH: &str = "/manifest.txt";
#[cfg(feature = "keystore")]
pub(crate) const PROJECTED_APEX: &str = "projected-apex.tsv";
#[cfg(feature = "keystore")]
pub(crate) const PROPERTIES_DIR: &str = "session/dev/__properties__";
#[cfg(feature = "keystore")]
pub(crate) const QUICKCORE_PLAN: &str = "quickcore.planned";
#[cfg(feature = "keystore")]
pub(crate) const REMOVE_PREFIX: &str = ".remove-";
#[cfg(feature = "keystore")]
pub(crate) const ROLE_APEX: &str = "role-apex.tsv";
pub(crate) const SERVICE_MANAGER_READY: &str = "servicemanager.ready";
#[cfg(feature = "keystore")]
pub(crate) const VOLUME_DIR: &str = "data/volume";
