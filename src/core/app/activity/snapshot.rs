//! Per-worker property snapshots. Only the two readiness areas are copied
//! from the running session into the independent shell projection.

use crate::core::constants::session as session_files;
use crate::core::constants::units::KIB;

use super::*;
use std::os::unix::fs::DirBuilderExt;

/// Open the system snapshot under the original log directory.
pub(super) fn open_session(logs: &Path) -> io::Result<File> {
    open_session_at(&private_files::open_directory_nofollow(logs)?)
}

/// Keep the caller's pinned parent across sibling operations.
pub(super) fn open_session_at(parent: &File) -> io::Result<File> {
    private_files::open_directory(parent, b"session")
}

const SIZE: u64 = 128 * KIB;
const READY: &[u8] = b"u:object_r:servicemanager_prop:s0";
const SERIAL: &[u8] = b"properties_serial";

pub(super) fn read_area(dir: &File, name: &[u8]) -> io::Result<Vec<u8>> {
    let mut file = private_files::open(dir, name, true, false, false)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() != SIZE {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut data = vec![0u8; SIZE as usize];
    file.read_exact(&mut data)?;
    if file.metadata()?.len() != SIZE {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(data)
}

const ZONE: &str = "u:object_r:timezone_prop:s0";

/// The zone name that `/etc/localtime` links to on the host.
fn host_zone(target: &Path) -> Option<String> {
    let (_, zone) = target.to_str()?.rsplit_once("/zoneinfo/")?;
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"/_+-".contains(&b);
    (!zone.is_empty() && zone.len() < 92 && zone.bytes().all(plain)).then(|| zone.to_owned())
}

/// Give the app the host's time zone. `RuntimeInit` reads its name from
/// `persist.sys.timezone` and `ZoneInfoDb` its rules from the versioned path of
/// the r1 module, which holds the same file that Bionic opens one level above.
/// Without either, Java falls back to GMT. The manifest follows the new contents.
pub(super) fn set_time_zone(logs: &Path) -> io::Result<()> {
    let Some(zone) = fs::read_link("/etc/localtime")
        .ok()
        .and_then(|target| host_zone(&target))
    else {
        // A closed diagnostics stream must still allow the GMT fallback.
        let _ = writeln!(
            io::stderr(),
            "activity: host time zone unknown, the app stays in GMT"
        );
        return Ok(());
    };
    let root = private_files::open_directory(&private_files::open_directory_nofollow(logs)?, b"app-session")?;
    let dir = areas(&root)?;
    let area = read_area(&dir, ZONE.as_bytes())?;
    let area = crate::android::properties::with_property(&area, "persist.sys.timezone", &zone)?;
    let mut manifest = String::new();
    app_snapshot::source(&root, session_files::MANIFEST_PATH)?.read_to_string(&mut manifest)?;
    let prefix = format!("file /dev/__properties__/{ZONE} ");
    // Remember the insertion boundary in LF-normalized bytes. Hash only
    // after proving there is exactly one row for the property area.
    const ALIAS: &str = "alias /apex/com.android.tzdata/etc/tz/versioned/8/tzdata /apex/com.android.tzdata/etc/tz/tzdata\n";
    let mut rows = String::with_capacity(manifest.len() + ALIAS.len() + 1);
    let mut position = None;
    for row in manifest.lines() {
        if row.starts_with(&prefix) {
            if position.replace(rows.len()).is_some() {
                return Err(io::ErrorKind::InvalidData.into());
            }
        } else {
            rows.push_str(row);
            rows.push('\n');
        }
    }
    let position = position.ok_or(io::ErrorKind::InvalidData)?;
    rows.insert_str(position, &format!("{prefix}{} 0 0\n", sha256_hex(&area)));
    rows.push_str(ALIAS);
    private_files::publish(&dir, ZONE.as_bytes(), &area, true)?;
    private_files::publish(
        &root,
        session_files::MANIFEST_NAME.as_bytes(),
        rows.as_bytes(),
        true,
    )?;
    Ok(())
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
) -> io::Result<crate::android::properties::Readiness> {
    use crate::android::properties::Readiness;
    let root = open_session(logs)?;
    let dir = areas(&root)?;
    let context = private_files::open(&dir, READY, true, true, false)?;
    let serial = private_files::open(&dir, SERIAL, true, true, false)?;
    // Only the dedicated readiness protocol writes. This opening has no
    // SystemServer product switches or general property writer.
    // SAFETY: both files belong to the session pinned above. Readiness
    // checks size and link count. The caller owns their lifetime and writes.
    unsafe { Readiness::new(context, serial) }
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
    let base = super::essentials();
    let artifacts = File::open(base.join("properties/property-areas"))?;
    let parent = private_files::open_directory_nofollow(logs)?;
    let name: &[u8] = match role {
        Role::System => b"session",
        Role::Installer => b"installer-session",
        Role::App => b"app-session",
    };
    let source = File::open(base.join("android"))?;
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
            let mut manifest = private_files::open_for_append(
                &snapshot,
                session_files::MANIFEST_NAME.as_bytes(),
                false,
            )?;
            writeln!(manifest, "file /dev/__properties__/{entry} {digest} 0 0")?;
        }
    }
    if role != Role::System {
        let current = areas(&open_session_at(&parent)?)?;
        for name in [READY, SERIAL] {
            let bytes = read_area(&current, name)?;
            let mut file = private_files::open(&target, name, false, true, false)?;
            let metadata = file.metadata()?;
            if !metadata.is_file() || metadata.len() != SIZE {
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

    mod reconstrucao {
        use super::*;

        #[test]
        fn system_session_pins_the_directory_and_refuses_links() -> io::Result<()> {
            use std::fs;
            use std::os::unix::fs::{DirBuilderExt, MetadataExt, symlink};

            let mut id = [0; 16];
            process::entropy(&mut id)?;
            let root = std::env::temp_dir().join(format!("session-{:x}", u128::from_ne_bytes(id)));
            fs::DirBuilder::new().mode(0o700).create(&root)?;
            let logs = root.join("logs");
            fs::create_dir(&logs)?;
            let system = logs.join("session");
            fs::create_dir(logs.join("app-session"))?;
            assert!(open_session(&logs).is_err());
            fs::create_dir(&system)?;
            let pinned = open_session(&logs)?;
            symlink(&logs, root.join("alias"))?;
            assert!(open_session(&root.join("alias")).is_err());
            let original = logs.join("original");
            fs::rename(&system, &original)?;
            symlink("app-session", &system)?;
            assert!(open_session(&logs).is_err());
            assert_eq!(pinned.metadata()?.ino(), fs::metadata(original)?.ino());
            fs::remove_dir_all(root)
        }
    }

    #[test]
    fn host_zone_comes_from_the_localtime_link() {
        let zone = |target: &str| host_zone(Path::new(target));
        assert_eq!(
            zone("/var/db/timezone/zoneinfo/America/Bahia").as_deref(),
            Some("America/Bahia")
        );
        assert_eq!(zone("/usr/share/zoneinfo/UTC").as_deref(), Some("UTC"));
        for target in [
            "/etc/custom",
            "/a/zoneinfo/",
            "/a/zoneinfo/A\nB",
            "/a/zoneinfo/../x",
        ] {
            assert_eq!(zone(target), None, "{target}");
        }
    }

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
