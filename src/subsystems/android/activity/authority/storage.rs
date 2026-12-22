//! r1 StorageManagerService for the internal-only visual session.
//! The primary entry describes absence and never authorizes a filesystem path.
use super::*;

pub(super) const DESCRIPTOR: &str = "android.os.storage.IStorageManager";
pub(super) const GET_VOLUME_LIST: u32 = 30;
pub(super) const MKDIRS: u32 = 35;
const FOR_WRITE: i32 = 1 << 8;
// EXTERNAL_STORAGE from the hosted init environment, not a Darwin path.
const LEGACY_ROOT: &str = "/sdcard";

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
