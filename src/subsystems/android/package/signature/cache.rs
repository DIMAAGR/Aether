//! Host cache I/O only. Interpretation of the verifier protocol stays
//! with the same parser used by the live invocation.
use super::*;

#[cfg(not(test))]
pub(in super::super) fn cache_dir(create: bool) -> Option<File> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    if !home.is_absolute() {
        return None;
    }
    open_cache_dir(&home, create).ok()
}

#[cfg(test)]
pub(in super::super) fn cache_dir(_create: bool) -> Option<File> {
    None
}

pub(super) fn open_cache_dir(home: &Path, create: bool) -> io::Result<File> {
    use crate::platforms::private_files;
    use std::os::unix::fs::MetadataExt;
    let mut parent = File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(home)?;
    // SAFETY: geteuid takes no arguments and transfers no ownership.
    let euid = unsafe { libc::geteuid() };
    for (name, private) in [
        (b"Library".as_slice(), false),
        (b"Application Support".as_slice(), false),
        (b"Aether".as_slice(), true),
        (b"Caches".as_slice(), true),
        (b"apksig-v1".as_slice(), true),
    ] {
        let opened = match private_files::open_directory(&parent, name) {
            Ok(dir) => dir,
            Err(e) if create && e.kind() == io::ErrorKind::NotFound => {
                match private_files::make_directory(&parent, name) {
                    Ok(()) => (),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
                    Err(e) => return Err(e),
                }
                private_files::open_directory(&parent, name)?
            }
            Err(e) => return Err(e),
        };
        let meta = opened.metadata()?;
        if !meta.is_dir() || meta.uid() != euid || (private && meta.mode() & 0o022 != 0) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        parent = opened;
    }
    let meta = parent.metadata()?;
    if meta.mode() & 0o7777 != 0o700 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(parent)
}

pub(super) fn format_cache_entry(digest: &str, verified: Option<&VerifiedSignature>) -> String {
    let mut text = format!("APKSIG={APKSIG}\nSHA256={digest}\n");
    match verified {
        None => text.push_str("KIND=storage-v1\n"),
        Some(sig) => {
            text.push_str("KIND=verified\n");
            text.push_str(&format!(
                "API=35 scheme={} SHA256={}\n",
                sig.scheme, sig.sha256
            ));
            for signer in &sig.signers {
                text.push_str(&format!("signer={signer}\n"));
            }
            for (ancestor, may) in &sig.lineage {
                text.push_str(&format!("lineage={ancestor} {may}\n"));
            }
        }
    }
    text
}

pub(super) fn read_cached(dir: &File, digest: &str, storage: bool) -> Option<Option<VerifiedSignature>> {
    if !hex_digest(digest) {
        return None;
    }
    let (bytes, _) =
        crate::platforms::private_files::read_versioned_object(dir, digest.as_bytes(), CACHE_ENTRY_LIMIT)
            .ok()?;
    let text = std::str::from_utf8(&bytes).ok()?;
    let rest = text
        .strip_prefix(&format!("APKSIG={APKSIG}\nSHA256={digest}\n"))?;
    if let Some(body) = rest.strip_prefix("KIND=verified\n") {
        return parse_verified(body.as_bytes(), digest).ok().map(Some);
    }
    if storage && rest == "KIND=storage-v1\n" {
        return Some(None);
    }
    None
}

pub(super) fn write_cached(dir: &File, digest: &str, verified: Option<&VerifiedSignature>) {
    if !hex_digest(digest) {
        return;
    }
    let payload = format_cache_entry(digest, verified);
    if payload.len() <= CACHE_ENTRY_LIMIT {
        let _ = crate::platforms::private_files::publish(
            dir,
            digest.as_bytes(),
            payload.as_bytes(),
            true,
        );
    }
}
