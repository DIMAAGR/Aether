//! IContentService r1, observers of modeled immutable settings.
//! DeviceConfig multiplexes listeners in-process. The sole provider cannot
//! change beneath this session, so only Binder lifetime needs to be retained.
use super::*;

/// The system or secure table of the settings provider, or one key of it. That provider is
/// exported and readable, so r1 lets any app observe it. TextKeyListener
/// does, on the first physical key. The global table keeps its narrower rule. Reading a value keeps its own check.
fn settings_table(uri: &str) -> bool {
    let Some(path) = uri.strip_prefix("content://settings/") else {
        return false;
    };
    let (table, key) = path.split_once('/').unwrap_or((path, "all"));
    matches!(table, "system" | "secure")
        && !key.is_empty()
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_.:-".contains(&byte))
}

pub(super) const DESCRIPTOR: &str = "android.content.IContentService";
pub(super) const UNREGISTER: u32 = 1;
pub(super) const REGISTER: u32 = 2;

impl<A: App> Facades<'_, A> {
    pub(super) fn observer(
        &mut self,
        settings: Option<&SettingsAuthority>,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let denied = || Refusal::Exception(EX_SECURITY, "observer outside session".into());
        let missing = || Refusal::Exception(EX_ILLEGAL_ARGUMENT, "missing observer or uri".into());
        if !crate::android::binder::FixturePrincipal::matches_visual_context(call.security_context)
        {
            return Err(denied());
        }
        let settings = settings.ok_or_else(denied)?;
        let caller = (settings.callers)(call.uid).ok_or_else(denied)?;
        let register = call.code == REGISTER;
        if register {
            // AIDL typed object, then android.net.Uri.HierarchicalUri (3)
            // or StringUri (1). Compare canonical segments, never a prefix alone.
            match request.i32().map_err(malformed)? {
                0 => return Err(missing()),
                1 => (),
                _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
            }
            if !matches!(request.i32().map_err(malformed)?, 1 | 3) {
                return Err(denied());
            }
            let uri = request.string8().map_err(malformed)?.ok_or_else(missing)?;
            let descendants = request.i32().map_err(malformed)?;
            if !matches!(descendants, 0 | 1) {
                return Err(malformed(io::ErrorKind::InvalidData.into()));
            }
            let config = uri
                .strip_prefix("content://settings/config/")
                .is_some_and(crate::android::settings::public_namespace);
            // One global key that the caller may read and the session knows,
            // such as the animation scales watched by Compose and Flutter.
            let global = uri
                .strip_prefix("content://settings/global/")
                .is_some_and(|key| {
                    descendants == 0
                        && !key.contains(['/', '?', '#'])
                        && settings.can_observe_global(call.uid, key)
                });
            // Any app may observe the media. The files of the Mac change
            // without a notice, so nothing is announced here yet.
            let media = uri == "content://media" || uri.starts_with("content://media/");
            if !(config || global || media || settings_table(&uri)) {
                return Err(denied());
            }
        }
        let offset = request.position();
        let handle = request
            .nullable_handle()
            .map_err(malformed)?
            .ok_or_else(missing)?;
        if handle == 0 || call.objects != [offset] {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        if register
            && (request.i32().map_err(malformed)? != 0
                || request.i32().map_err(malformed)? != caller.target_sdk)
        {
            return Err(denied());
        }
        finish(request)?;
        if register {
            if !self.observers.contains(&handle) {
                self.app
                    .watch(handle)
                    .map_err(|_| unanswered("content observer not watched"))?;
                self.observers.insert(handle);
            }
        } else if self.observers.remove(&handle) {
            self.app
                .forget(handle, false)
                .map_err(|_| unanswered("content observer release failed"))?;
        }
        Ok(())
    }
}
