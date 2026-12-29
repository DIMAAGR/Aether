//! r1 StorageManagerService for the visual session: the one primary volume.
//! The entry describes the volume and never authorizes a filesystem path.
use super::*;
use crate::platforms::private_files;

pub(super) const DESCRIPTOR: &str = "android.os.storage.IStorageManager";
pub(super) const GET_VOLUME_LIST: u32 = 30;
pub(super) const MKDIRS: u32 = 35;
const GET_VOLUMES: u32 = 46;
const GET_ALLOCATABLE_BYTES: u32 = 78;
const ALLOCATE_BYTES: u32 = 79;
const FOR_WRITE: i32 = 1 << 8;
// The real state, and the invisible, recent and shared profile volumes that
// StorageManager.getStorageVolumes and its variants ask for. With one mounted
// volume and one user the answer is the same.
const EVERY_VOLUME: i32 = FOR_WRITE | 1 << 9 | 1 << 10 | 1 << 11 | 1 << 12;
// EXTERNAL_STORAGE from the hosted init environment, not a Darwin path.
const LEGACY_ROOT: &str = "/sdcard";
const EMULATED: &str = "/storage/emulated/0";

pub(super) fn answers(code: u32) -> bool {
    matches!(
        code,
        GET_VOLUME_LIST | MKDIRS | GET_VOLUMES | GET_ALLOCATABLE_BYTES | ALLOCATE_BYTES
    )
}

/// What an app may take: r1 keeps `getStorageLowBytes` free, 5% of the volume
/// and at most 500 MiB. Without quota there is no cache to clear.
fn allocatable(space: &private_files::Space) -> u64 {
    let low = (space.blocks.saturating_mul(space.block) / 20).min(500 << 20);
    (space.available.saturating_mul(space.block)).saturating_sub(low)
}

impl<A: App> ActivityAuthority<'_, A> {
    fn allocatable_bytes(&self) -> Result<u64, Refusal> {
        let root = (self.start.shared_storage.as_ref())
            .ok_or_else(|| unanswered("no shared storage in this session"))?;
        private_files::space(root)
            .map(|space| allocatable(&space))
            .map_err(|error| unanswered(format!("storage room: {error}")))
    }

    pub(super) fn storage_call(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        let denied =
            || Refusal::Exception(EX_SECURITY, "storage outside the bound application".into());
        request.interface(DESCRIPTOR).map_err(|_| denied())?;
        if !self.bound()
            || !call.objects.is_empty()
            || !FixturePrincipal::matches_visual_context(call.security_context)
        {
            return Err(denied());
        }
        let package = &self.start.bind.package_name;
        let check = || {
            self.storage
                .ok_or_else(|| unanswered("no CE lease"))?
                .check()
                .map_err(|_| out_of_order(self.state))
        };
        match call.code {
            GET_VOLUME_LIST => {
                let user = request.i32().map_err(malformed)?;
                let name = request.string().map_err(malformed)?;
                let flags = request.i32().map_err(malformed)?;
                finish(request)?;
                if user != 0 || name != *package {
                    return Err(denied());
                }
                // r1 reads unknownName in system_server, in the language of the
                // system and not of the calling app. The pinned framework-res
                // text is verified for en-US.
                let system = self
                    .start
                    .languages
                    .as_ref()
                    .map_or(&self.start.bind.config.locales, |l| &l.inherited);
                let known = if self.start.shared_storage.is_some() {
                    EVERY_VOLUME
                } else {
                    FOR_WRITE
                };
                if flags & !known != 0 || system != "en-US" {
                    return Err(unanswered("storage flags or locale outside profile"));
                }
                check()?;
                if self.start.shared_storage.is_some() {
                    // As the reference answered on 2026-12-22, with or
                    // without FLAG_FOR_WRITE.
                    reply
                        .i32(1)
                        .i32(1)
                        .string8(Some("emulated;0"))
                        .string8(Some(EMULATED))
                        .string8(Some(EMULATED))
                        .string8(Some("Internal shared storage"))
                        .i32(1)
                        .i32(0)
                        .i32(1)
                        .i32(0)
                        .i32(0)
                        .i64(0)
                        .string("android.os.UserHandle")
                        .i32(user)
                        .i32(1)
                        .string8(None)
                        .string8(None)
                        .string8(Some("mounted"));
                    return Ok(());
                }
                // Typed array, one non-null StorageVolume. No physical primary.
                reply
                    .i32(1)
                    .i32(1)
                    .string8(Some("stub_primary"))
                    .string8(Some(LEGACY_ROOT))
                    .string8(Some(LEGACY_ROOT))
                    .string8(Some("Unknown"))
                    .i32(1)
                    .i32(0)
                    .i32(1)
                    .i32(0)
                    .i32(0)
                    .i64(0)
                    .string("android.os.UserHandle")
                    .i32(user)
                    .i32(0)
                    .string8(None)
                    .string8(Some("removed"));
            }
            GET_VOLUMES if self.start.shared_storage.is_some() => {
                request.i32().map_err(malformed)?; // Unused flags.
                finish(request)?;
                check()?;
                // The two mounted volumes of the reference on 2026-12-22.
                let (primary, visible_for_write) = (1, 4);
                let any_user = -10000;
                let mounted = 2;
                reply.i32(2);
                reply
                    .i32(1)
                    .string8(Some("private"))
                    .i32(1)
                    .i32(0)
                    .string8(None)
                    .i32(0)
                    .i32(any_user)
                    .i32(mounted);
                for _ in 0..3 {
                    reply.string8(None);
                }
                reply.string8(Some("/data")).string8(None);
                reply
                    .i32(1)
                    .string8(Some("emulated;0"))
                    .i32(2)
                    .i32(0)
                    .string8(Some(""))
                    .i32(primary | visible_for_write)
                    .i32(0)
                    .i32(mounted);
                for _ in 0..3 {
                    reply.string8(None);
                }
                reply
                    .string8(Some("/storage/emulated"))
                    .string8(Some("/data/media"));
            }
            GET_ALLOCATABLE_BYTES | ALLOCATE_BYTES => {
                let volume = request.nullable_string().map_err(malformed)?;
                let wanted = match call.code {
                    ALLOCATE_BYTES => request.i64().map_err(malformed)?,
                    _ => 0,
                };
                let flags = request.i32().map_err(malformed)?;
                let name = request.string().map_err(malformed)?;
                finish(request)?;
                if name != *package {
                    return Err(denied());
                }
                if volume.is_some() || flags != 0 {
                    return Err(unanswered("allocation outside the internal storage"));
                }
                check()?;
                let room = self.allocatable_bytes()?;
                if call.code == GET_ALLOCATABLE_BYTES {
                    reply.i64(room as i64);
                } else if u64::try_from(wanted).unwrap_or(0) > room {
                    return Err(unanswered(format!(
                        "{wanted} bytes asked, {room} allocatable"
                    )));
                }
            }
            MKDIRS => {
                let name = request.string().map_err(malformed)?;
                let path = request.string().map_err(malformed)?;
                finish(request)?;
                if let Some(root) = &self.start.shared_storage
                    && name == *package
                    && let Some(below) = own_directory(&path, package)
                {
                    check()?;
                    make_all(root, below)
                        .map_err(|error| unanswered(format!("mkdirs {path}: {error}")))?;
                    return Ok(());
                }
                if name != *package || path != format!("{LEGACY_ROOT}/Android/data/{package}/files")
                {
                    return Err(denied());
                }
                check()?;
                // Known negative response. No canonicalization against host paths.
                *reply = Writer::default();
                reply
                    .i32(EX_SECURITY)
                    .string(&format!(
                        "Invalid mkdirs path: {path} is not a known app path."
                    ))
                    .i32(0);
            }
            _ => return Err(unanswered("unknown storage request")),
        }
        Ok(())
    }
}

/// The components below the mount of a directory of the calling app itself.
fn own_directory<'a>(path: &'a str, package: &str) -> Option<std::str::Split<'a, char>> {
    let rest = path.strip_prefix(EMULATED)?.strip_prefix('/')?;
    let parts = rest.trim_end_matches('/').split('/');
    // Validate the entire suffix before the first mkdir. Both cursors borrow
    // the same immutable parcel string, so validation survives the lease check.
    let mut check = parts.clone();
    if check.next()? != "Android"
        || !matches!(check.next()?, "data" | "media" | "obb")
        || check.next()? != package
        || matches!(package, "" | "." | "..")
        || check.any(|part| matches!(part, "" | "." | ".."))
    {
        return None;
    }
    Some(parts)
}

fn make_all<'a>(root: &File, below: impl Iterator<Item = &'a str>) -> io::Result<()> {
    let mut directory = private_files::open_directory(root, b"0")?;
    for part in below {
        match private_files::make_directory(&directory, part.as_bytes()) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
            _ => directory = private_files::open_directory(&directory, part.as_bytes())?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::own_directory;

    #[test]
    fn only_the_directories_of_the_caller_are_made() {
        let own = |path| own_directory(path, "org.app").is_some();
        for path in [
            "/storage/emulated/0/Android/data/org.app",
            "/storage/emulated/0/Android/media/org.app/a/b/",
            "/storage/emulated/0/Android/obb/org.app",
        ] {
            assert!(own(path), "{path}");
        }
        for path in [
            "/storage/emulated/0/Android/data",
            "/storage/emulated/0/Android/data/org.application",
            "/storage/emulated/0/Android/data/org.app/../other",
            "/storage/emulated/0/Android/data/org.app//a",
            "/storage/emulated/0/Download",
            "/storage/emulated/00/Android/data/org.app",
            "/data/data/org.app",
        ] {
            assert!(!own(path), "{path}");
        }
    }
}
