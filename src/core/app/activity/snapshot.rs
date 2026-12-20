//! Per-worker property snapshots. Only the two readiness areas are copied
//! from the running session into the independent shell projection.
use super::*;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};

const SIZE: u64 = 128 * 1024;
const READY: &[u8] = b"u:object_r:servicemanager_prop:s0";
const SERIAL: &[u8] = b"properties_serial";

pub(super) fn read_area(dir: &File, name: &[u8]) -> io::Result<Vec<u8>> {
    let file = private_files::open(dir, name, true, false, false)?;
    let mut data = Vec::new();
    if !file.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    file.take(SIZE + 1).read_to_end(&mut data)?;
    if data.len() as u64 != SIZE {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(data)
}

fn areas(snapshot: &File) -> io::Result<File> {
    let dev = private_files::open_directory(snapshot, b"dev")?;
    private_files::open_directory(&dev, b"__properties__")
}

/// # Safety
/// The session owner must keep these private clones fixed in size until
/// broker shutdown and grant only read-only views to hosted workers.
pub(super) unsafe fn visual_readiness(
    logs: &Path,
    app: AdmittedApp,
) -> io::Result<crate::android::properties::Readiness> {
    use crate::android::properties::{Readiness, SessionAreas, SessionProduct};
    let root = private_files::open_directory(&package_cache::directory(logs)?, b"session")?;
    let dir = areas(&root)?;
    let context = private_files::open(&dir, READY, true, true, false)?;
    let serial = private_files::open(&dir, SERIAL, true, true, false)?;
    use std::os::unix::ffi::OsStrExt;
    let path =
        std::path::PathBuf::from(std::ffi::OsStr::from_bytes(&private_files::path_of(&dir)?));
    let product = SessionAreas::open(path)?;
    // SAFETY: both files belong to the session pinned above. Readiness
    // checks size and link count. The caller owns their lifetime and writes.
    unsafe { Readiness::new(context, serial)? }.with_session(
        product,
        None,
        SessionProduct::Visual(app),
        true,
    )
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Role {
    System,
    Installer,
    App,
}
pub(super) fn create(logs: &Path, role: Role) -> io::Result<()> {
    if role == Role::System {
        fs::DirBuilder::new().mode(0o700).create(logs)?;
    }
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/differential");
    let artifacts = File::open(base.join("aet-030-storage/property-areas"))?;
    let parent = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY)
        .open(logs)?;
    let name: &[u8] = match role {
        Role::System => b"session",
        Role::Installer => b"installer-session",
        Role::App => b"app-session",
    };
    let source = File::open(base.join("aet-029"))?;
    private_files::clone_directory(&source, b"property-snapshot", &parent, name)?;
    let snapshot = private_files::open_directory(&parent, name)?;
    let target = areas(&snapshot)?;
    for (context, digest) in [
        (
            "servicemanager_prop",
            "c40df0c5c6230e467ca230adf4ab2954974910b1bb17b6ae6ad5adcb390d09fd",
        ),
        (
            "property_service_version_prop",
            "dda9b82b73d02e1203084e19060ab54350b898c3308d0e1c8afdda3aa043e66d",
        ),
    ] {
        let data = read_area(&artifacts, context.as_bytes())?;
        if sha256_hex(&data) != digest {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let entry = format!("u:object_r:{context}:s0");
        private_files::open(&target, entry.as_bytes(), false, true, true)?.write_all(&data)?;
        if entry.as_bytes() != READY {
            let mut manifest = private_files::open_for_append(&snapshot, b"manifest.txt", false)?;
            writeln!(manifest, "file /dev/__properties__/{entry} {digest} 0 0")?;
        }
    }
    if role != Role::System {
        let current = areas(&private_files::open_directory(&parent, b"session")?)?;
        for name in [READY, SERIAL] {
            let bytes = read_area(&current, name)?;
            let mut file = private_files::open(&target, name, false, true, false)?;
            if !file.metadata()?.is_file() || file.metadata()?.len() != SIZE {
                return Err(io::ErrorKind::InvalidData.into());
            }
            file.write_all(&bytes)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_partial_and_trailing_property_bytes() -> io::Result<()> {
        let dir = std::env::temp_dir();
        let root = File::open(&dir)?;
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let name = format!("area-{:x}", u128::from_le_bytes(nonce));
        let file = private_files::open(&root, name.as_bytes(), false, true, true)?;
        for n in [SIZE - 1, SIZE, SIZE + 1] {
            file.set_len(n)?;
            assert_eq!(read_area(&root, name.as_bytes()).is_ok(), n == SIZE);
        }
        private_files::remove(&root, name.as_bytes())
    }
}
