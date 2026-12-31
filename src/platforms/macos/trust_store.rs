//! Read the macOS system bundle without consulting user keychains.

pub(crate) fn system_roots_pem() -> std::io::Result<String> {
    std::fs::read_to_string("/etc/ssl/cert.pem")
}
