//! Nomes, prefixos de persistência e protocolo do serviço de propriedades Android.

pub(crate) const PERSIST_PREFIX: &str = "persist.";
pub(crate) const NEXT_BOOT_PREFIX: &str = "next_boot.";
#[cfg(feature = "keystore")]
pub(crate) const DEBUGGABLE: &str = "ro.debuggable";

/// Comando de energia publicado exclusivamente por request_power.
pub(crate) const POWER_CONTROL: &str = "sys.powerctl";

// Comando e respostas do protocolo Bionic do serviço de propriedades.
pub(crate) const SETPROP2: u32 = 0x0002_0001;
pub(crate) const ERROR_READ_CMD: u32 = 0x0004;
pub(crate) const ERROR_READ_DATA: u32 = 0x0008;
pub(crate) const ERROR_READ_ONLY: u32 = 0x000b;
pub(crate) const ERROR_INVALID_NAME: u32 = 0x0010;
pub(crate) const ERROR_INVALID_VALUE: u32 = 0x0014;
pub(crate) const ERROR_PERMISSION_DENIED: u32 = 0x0018;
pub(crate) const ERROR_INVALID_CMD: u32 = 0x001b;
pub(crate) const ERROR_CONTROL: u32 = 0x0020;
pub(crate) const ERROR_SET_FAILED: u32 = 0x0024;
