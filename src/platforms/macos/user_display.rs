//! Whether the user can see a window of this session at all.
use super::core_foundation::Dictionary;
use std::ffi::c_void;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGSessionCopyCurrentDictionary() -> *const c_void;
    fn CGGetActiveDisplayList(max: u32, ids: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayBounds(display: u32) -> DisplayRect;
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

// CGRect on macOS arm64: CGPoint followed by CGSize, all CGFloat (double).
#[repr(C)]
struct DisplayRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// Logical points, independent of backing pixels. A window can move between
/// screens, so take each largest axis, never the span of the entire desktop.
pub(crate) fn active_extent() -> Option<[u32; 2]> {
    let mut ids = [0u32; 8];
    let mut count = 0;
    // SAFETY: both buffers are exclusively borrowed for this synchronous call.
    // CoreGraphics writes at most ids.len() display IDs and retains no pointers.
    if unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) } != 0 {
        return None;
    }
    let active = ids.get(..count as usize)?;
    extent(active.iter().map(|&id| {
        // SAFETY: CGDirectDisplayID is a value. A disconnected screen can
        // return an empty rect. No pointers or ownership cross this call.
        let rect = unsafe { CGDisplayBounds(id) };
        [rect.width, rect.height]
    }))
}

/// The main screen in points. A new window opens there.
pub(crate) fn main_extent() -> Option<[u32; 2]> {
    // SAFETY: both calls take and return values.
    let rect = unsafe { CGDisplayBounds(CGMainDisplayID()) };
    extent([[rect.width, rect.height]].into_iter())
}

fn extent(screens: impl Iterator<Item = [f64; 2]>) -> Option<[u32; 2]> {
    screens
        .filter(|s| s.iter().all(|v| v.is_finite() && *v >= 120.0))
        .map(|s| s.map(|v| v.ceil() as u32))
        .reduce(|a, b| [a[0].max(b[0]), a[1].max(b[1])])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_extent_tracks_each_axis_without_adding_monitors() {
        assert_eq!(extent([].into_iter()), None);
        let screens = [
            [0., 0.],
            [f64::NAN, 9999.],
            [1470., 956.],
            [3840., 2160.],
            [1080., 1920.],
        ];
        assert_eq!(extent(screens.into_iter()), Some([3840, 2160]));
        assert_eq!(
            extent([[1470., 956.], [1080., 1920.]].into_iter()),
            Some([1470, 1920])
        );
    }
}
