//! Whether the user can see a window of this session at all.
use super::core_foundation::Dictionary;
use std::ffi::c_void;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGSessionCopyCurrentDictionary() -> *const c_void;
    fn CGMainDisplayID() -> u32;
    fn CGDisplayIsAsleep(display: u32) -> u32;
}

/// The display is off or the session is locked. macOS presents no drawable
/// then, whatever an app draws.
pub(crate) fn unseen() -> bool {
    // SAFETY: the queries take no pointers. The copied dictionary, null
    // without a window server, belongs to this function.
    unsafe {
        CGDisplayIsAsleep(CGMainDisplayID()) != 0
            || Dictionary::from_owned(CGSessionCopyCurrentDictionary())
                .and_then(|session| session.boolean(c"CGSSessionScreenIsLocked"))
                == Some(true)
    }
}
