//! Erros positivos da ABI Linux AArch64 compartilhados pelos handlers.

pub(super) const ENOENT: i64 = 2;
pub(super) const EFAULT: i64 = 14;
pub(super) const EACCES: i64 = 13;
pub(super) const EBADF: i64 = 9;
pub(super) const EINVAL: i64 = 22;

/// The Linux number of an error the host reported. The low numbers are the
/// ones both systems inherited.
pub(crate) fn of(error: &std::io::Error) -> i64 {
    const EIO: i64 = 5;
    match error.raw_os_error() {
        Some(libc::EAGAIN) => 11,
        Some(libc::EDEADLK) => 35,
        Some(libc::ENAMETOOLONG) => 36,
        Some(libc::ENOLCK) => 37,
        Some(libc::ENOTEMPTY) => 39,
        Some(libc::ELOOP) => 40,
        Some(libc::EOVERFLOW) => 75,
        Some(libc::ENOTSUP) => 95,
        Some(libc::EDQUOT) => 122,
        Some(libc::EMSGSIZE) => 90,
        Some(libc::EADDRINUSE) => 98,
        Some(libc::EADDRNOTAVAIL) => 99,
        Some(libc::ENETDOWN) => 100,
        Some(libc::ENETUNREACH) => 101,
        Some(libc::ENETRESET) => 102,
        Some(libc::ECONNABORTED) => 103,
        Some(libc::ECONNRESET) => 104,
        Some(libc::ENOBUFS) => 105,
        Some(libc::EISCONN) => 106,
        Some(libc::ENOTCONN) => 107,
        Some(libc::ETIMEDOUT) => 110,
        Some(libc::ECONNREFUSED) => 111,
        Some(libc::EHOSTDOWN) => 112,
        Some(libc::EHOSTUNREACH) => 113,
        Some(code @ 1..=34) => i64::from(code),
        _ => EIO,
    }
}
