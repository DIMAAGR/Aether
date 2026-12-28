//! Erros positivos da ABI Linux AArch64 compartilhados pelos handlers.

pub(super) const ENOENT: i64 = 2;
pub(super) const EFAULT: i64 = 14;
pub(super) const EACCES: i64 = 13;
pub(super) const EBADF: i64 = 9;
pub(super) const EINVAL: i64 = 22;

pub(crate) use crate::subsystems::guest_abi::errno::of;
