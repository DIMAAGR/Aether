//! Which APKs had their code read and found fit to install by these rules.
//!
//! Only a verdict is kept, by the SHA-256 of the whole file, in the private
//! directory that already keeps the verified signatures. It never replaces
//! that hash, the signature, the manifest or the checks of the code that runs:
//! each opening does all of these again. It has no package name and no metadata
//! that could be used in place of the APK.
use super::signature::{cache_dir, hex_digest};
use crate::platforms::private_files;
use std::fs::File;

const LIMIT: usize = 64;

/// Changes with the source of any check, so another Aether examines again.
const RULES: u64 = {
    let hash = digest(0xcbf2_9ce4_8422_2325, include_bytes!("inspection/mod.rs"));
    let hash = digest(hash, include_bytes!("inspection/file.rs"));
    let hash = digest(hash, include_bytes!("inspection/native.rs"));
    let hash = digest(hash, include_bytes!("inspection/inventory.rs"));
    let hash = digest(hash, include_bytes!("dex.rs"));
    let hash = digest(hash, include_bytes!("inventory.rs"));
    let hash = digest(hash, include_bytes!("../../../core/app/doctor.rs"));
    let hash = digest(hash, include_bytes!("../../../core/app/admission_check.rs"));
    let hash = digest(hash, include_bytes!("../../execution/elf/mod.rs"));
    let hash = digest(hash, include_bytes!("../../execution/elf/headers/mod.rs"));
    let hash = digest(hash, include_bytes!("../../execution/elf/headers/layout.rs"));
    let hash = digest(hash, include_bytes!("../../execution/elf/headers/admission.rs"));
    let hash = digest(hash, include_bytes!("../../execution/elf/dynamic.rs"));
    let hash = digest(hash, include_bytes!("../../execution/elf/relocations.rs"));
    digest(hash, include_bytes!("../../execution/elf/symbols.rs"))
};

/// FNV-1a. It tells versions apart and proves nothing about them.
const fn digest(mut hash: u64, bytes: &[u8]) -> u64 {
    let mut at = 0;
    while at < bytes.len() {
        hash = (hash ^ bytes[at] as u64).wrapping_mul(0x0100_0000_01b3);
        at += 1;
    }
    hash
}

fn name(digest: &str) -> String {
    format!("{digest}.contents")
}

fn verdict() -> String {
    format!("RULES={RULES:016x}\n")
}

/// Whether the APK with this SHA-256 passed these same checks before.
pub(crate) fn examined(digest: &str) -> bool {
    hex_digest(digest) && cache_dir(false).is_some_and(|dir| kept(&dir, digest))
}

fn kept(dir: &File, digest: &str) -> bool {
    private_files::read_versioned_object(dir, name(digest).as_bytes(), LIMIT)
        .is_ok_and(|(bytes, _)| bytes == verdict().as_bytes())
}

/// Without the record the next opening examines the APK again.
pub(crate) fn remember(digest: &str) {
    if hex_digest(digest)
        && let Some(dir) = cache_dir(true)
        && !kept(&dir, digest)
    {
        let _ = keep(&dir, digest);
    }
}

fn keep(dir: &File, digest: &str) -> std::io::Result<()> {
    private_files::publish(dir, name(digest).as_bytes(), verdict().as_bytes(), true).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    #[test]
    fn a_verdict_holds_for_one_apk_one_set_of_rules_and_a_private_file() -> std::io::Result<()> {
        let path = std::env::temp_dir().join(format!("aether-contents-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::DirBuilder::new().mode(0o700).create(&path)?;
        let dir = File::open(&path)?;
        let (one, other) = ("a".repeat(64), "b".repeat(64));
        assert!(!kept(&dir, &one));
        keep(&dir, &one)?;
        assert!(kept(&dir, &one) && !kept(&dir, &other));
        let file = path.join(name(&one));
        // Another set of rules, and a file that others could have written.
        std::fs::write(&file, "RULES=0000000000000000\n")?;
        assert!(!kept(&dir, &one));
        keep(&dir, &one)?;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o666))?;
        assert!(!kept(&dir, &one));
        std::fs::remove_file(&file)?;
        std::os::unix::fs::symlink("/dev/null", &file)?;
        assert!(!kept(&dir, &one));
        assert!(!examined("not a digest"));
        std::fs::remove_dir_all(&path)
    }
}
