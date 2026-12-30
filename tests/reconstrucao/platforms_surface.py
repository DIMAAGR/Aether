"""AET-241. Fail individual native creations without calling CoreFoundation."""
import unittest

from .selecao import ROOT, function, pilot


class SurfaceCreation(unittest.TestCase):
    def test_partial_creation(self):
        path = ROOT / "src/platforms/macos/iosurface_hub/mod.rs"
        pilot(r"""
use std::{cell::RefCell, ffi::c_void};
type Ptr = *const c_void;
#[allow(non_upper_case_globals)]
mod symbols {
    use super::*;
    pub const kIOSurfaceWidth: Ptr = 1 as Ptr;
    pub const kIOSurfaceHeight: Ptr = 2 as Ptr;
    pub const kIOSurfaceBytesPerElement: Ptr = 3 as Ptr;
    pub const kIOSurfaceBytesPerRow: Ptr = 4 as Ptr;
    pub const kIOSurfacePixelFormat: Ptr = 5 as Ptr;
    pub static kCFTypeDictionaryKeyCallBacks: u8 = 0;
    pub static kCFTypeDictionaryValueCallBacks: u8 = 0;
}
use symbols::*;

#[derive(Default)]
struct State { fail: usize, calls: usize, owned: Vec<usize> }
thread_local! { static STATE: RefCell<State> = RefCell::default(); }
fn allocate() -> Ptr {
    STATE.with_borrow_mut(|s| {
        s.calls += 1;
        if s.calls == s.fail { return std::ptr::null(); }
        s.owned.push(s.calls);
        s.calls as Ptr
    })
}
fn CFNumberCreate(_: Ptr, kind: isize, value: &i32) -> Ptr {
    assert_eq!(kind, 9);
    let expected = [4, 8, 4, 64, i32::from_be_bytes(*b"BGRA")];
    assert_eq!(*value, expected[STATE.with_borrow(|s| s.calls)]);
    allocate()
}
unsafe fn CFDictionaryCreate(_: Ptr, _: *const Ptr, values: *const Ptr,
                             count: isize, _: *const u8, _: *const u8) -> Ptr {
    assert_eq!(count, 5);
    // SAFETY: create passes its live five-element array. Handles are opaque.
    for value in unsafe { std::slice::from_raw_parts(values, 5) } {
        assert!(!value.is_null(), "null dictionary value");
    }
    allocate()
}
fn IOSurfaceCreate(dict: Ptr) -> *mut c_void {
    assert!(!dict.is_null(), "null dictionary");
    STATE.with_borrow(|s| assert_eq!(s.owned, [1, 2, 3, 4, 5, 6]));
    allocate().cast_mut()
}
fn CFRelease(p: Ptr) {
    STATE.with_borrow_mut(|s| {
        let i = s.owned.iter().position(|v| *v == p as usize).expect("not owned");
        s.owned.swap_remove(i);
    });
}
""" + function(path.read_text(), "create") + r"""
fn main() {
    for fail in 0..=7 {
        STATE.replace(State { fail, ..State::default() });
        let got = create(4, 8, 64);
        assert_eq!(got.is_null(), fail != 0);
        if !got.is_null() { CFRelease(got); }
        STATE.with_borrow(|s| {
            assert!(s.owned.is_empty());
            assert_eq!(s.calls, if fail == 0 { 7 } else { fail });
        });
    }
}
""")
