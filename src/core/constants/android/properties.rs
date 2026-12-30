//! Nomes das propriedades Android e prefixos de persistência.

pub(crate) const PERSIST_PREFIX: &str = "persist.";
pub(crate) const NEXT_BOOT_PREFIX: &str = "next_boot.";
#[cfg(feature = "keystore")]
pub(crate) const DEBUGGABLE: &str = "ro.debuggable";
