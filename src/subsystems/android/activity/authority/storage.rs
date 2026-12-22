//! r1 StorageManagerService for the visual session: the one primary volume.
//! The entry describes the volume and never authorizes a filesystem path.
use super::*;

pub(super) const DESCRIPTOR: &str = "android.os.storage.IStorageManager";
pub(super) const GET_VOLUME_LIST: u32 = 30;
pub(super) const MKDIRS: u32 = 35;
const FOR_WRITE: i32 = 1 << 8;
// EXTERNAL_STORAGE from the hosted init environment, not a Darwin path.
const LEGACY_ROOT: &str = "/sdcard";
const EMULATED: &str = "/storage/emulated/0";

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn storage_call(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        let denied =
            || Refusal::Exception(EX_SECURITY, "storage outside the bound application".into());
        request.interface(DESCRIPTOR).map_err(|_| denied())?;
        if self.thread.is_none()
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
                if !matches!(flags, 0 | FOR_WRITE) || system != "en-US" {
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
            MKDIRS => {
                let name = request.string().map_err(malformed)?;
                let path = request.string().map_err(malformed)?;
                finish(request)?;
                if let Some(root) = &self.start.shared_storage
                    && name == *package
                    && let Some(below) = own_directory(&path, package)
                {
                    check()?;
                    make_all(root, &below)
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
fn own_directory<'a>(path: &'a str, package: &str) -> Option<Vec<&'a str>> {
    let rest = path.strip_prefix(EMULATED)?.strip_prefix('/')?;
    let parts: Vec<&str> = rest.trim_end_matches('/').split('/').collect();
    let own = matches!(parts.as_slice(), ["Android", "data" | "media" | "obb", owner, ..] if *owner == package);
    let plain = |part: &&str| !matches!(*part, "" | "." | "..");
    (own && parts.iter().all(plain)).then_some(parts)
}

fn make_all(root: &File, below: &[&str]) -> io::Result<()> {
    use crate::platforms::private_files;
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
