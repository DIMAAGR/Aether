pub(crate) const PING: u32 = 0x5f50_4e47;
pub(crate) const INTERFACE: u32 = 0x5f4e_5446;
pub(crate) const UNKNOWN_TRANSACTION: i32 = -74;
pub(crate) const INVALID_OPERATION: i32 = -38;
pub(crate) const TYPE_HANDLE: u32 = 0x7368_2a85;
pub(crate) const TYPE_BINDER: u32 = 0x7362_2a85;
pub(crate) const TYPE_FD: u32 = 0x6664_2a85;
pub(crate) const OBJECT_SIZE: usize = 24;
pub(crate) const FLAT_BINDER_FLAG_ACCEPTS_FDS: u32 = 0x100;
pub(crate) const FLAT_BINDER_FLAG_TXN_SECURITY_CTX: u32 = 0x1000;

/// Transações reservadas pelo AIDL estável.
pub(crate) const INTERFACE_VERSION: u32 = 0x00ff_ffff;
pub(crate) const INTERFACE_HASH: u32 = 0x00ff_fffe;

/// Status nativo retornado pelos serviços Binder.
pub(crate) const PERMISSION_DENIED: i32 = -1;
pub(crate) const RETAIN: u8 = 2;
pub(crate) const RELEASE: u8 = 3;
pub(crate) const GET_SERVICE: u32 = 1;
pub(crate) const APP_OPS_CHECK_PACKAGE: u32 = 15;
