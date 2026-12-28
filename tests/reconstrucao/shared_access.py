"""AET-251. Count allocations in the actual shared volume helpers in isolation."""
import unittest

from .volume_roots import SOURCE, constants, extract, run_harness


PILOT = r"""
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

// libtest may allocate concurrently. Count only this thread inside the helper.
thread_local! {
    static CALLS: Cell<Option<usize>> = const { Cell::new(None) };
}

struct Meter;
#[global_allocator]
static ALLOCATOR: Meter = Meter;

fn count() {
    let _ = CALLS.try_with(|c| c.set(c.get().map(|n| n.saturating_add(1))));
}

// SAFETY: no allocation or locking in the counter. Each pointer, layout and
// size passes unchanged to System, including the matching deallocation.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(p, l, size) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}

fn measure<T>(operation: impl FnOnce() -> T) -> (T, usize) {
    CALLS.set(Some(0));
    let result = std::hint::black_box(operation());
    (result, CALLS.replace(None).unwrap())
}

mod shared {
    /* SOURCE */
}
"""

CHANNEL = r"""
    use super::*;
    use std::os::unix::net::UnixDatagram;
    use std::{ffi::CStr, io};
    mod confinement {
        pub fn accept(_: &std::ffi::CStr) -> std::io::Result<()> {
            panic!("no extension expected")
        }
    }
"""

RESOLVE = r"""
use shared::resolve;

#[test]
fn resolve_allocations() {
    let root = b"/storage/emulated/0";
    for bad in [b"/sdcard/a/../..".as_slice(), b"/sdcard/../0", b"/sdcardx/a",
                b"/storage/self/primary1", b"/storage/emulated/01", b"/storage/emulated/1",
                b"/storage/emulated/0/a/../../data", b"/storage/emulated0"] {
        assert!(resolve(bad).is_none(), "{bad:?}");
    }
    let (unrelated, miss) = measure(|| resolve(b"/data/user/0"));
    assert!(unrelated.is_none());
    let mut counts = [0; 3];
    for (index, prefix) in [root.as_slice(), b"/sdcard", b"/storage/self/primary"]
        .into_iter().enumerate()
    {
        assert_eq!(resolve(prefix).as_deref(), Some(root.as_slice()));
        assert_eq!(resolve(&[prefix, b"/a/b/../../"].concat()).as_deref(), Some(root.as_slice()));
        let path = [prefix, b"//a/b/c/d/e/f/g/h/./i/../j/\xff/"].concat();
        let (found, calls) = measure(|| resolve(&path));
        assert_eq!(found.unwrap(), b"/storage/emulated/0/a/b/c/d/e/f/g/h/j/\xff");
        counts[index] = calls;
    }
    eprintln!("unrelated={miss} canonical_sdcard_primary={counts:?}");
    assert_eq!(miss, 0);
    assert_eq!(counts, [1; 3]);
}
"""

REACH = r"""
use shared::{Access, Reach::*};

#[test]
fn reach_without_collection() {
    let access = Access { package: b"our.app".to_vec(), everything: Cell::new(false), later: None };
    let mut allocations = [0; 2];
    for (name, restricted, broad) in [
        ("", Passage, Everything),
        ("/Android", Passage, Everything),
        ("/Android/media", Passage, Everything),
        ("/Android/data", Passage, Passage),
        ("/Android/obb", Passage, Passage),
        ("/Android/data/our.app", Everything, Everything),
        ("/Android/obb/our.app/files/a/b/c", Everything, Everything),
        ("/Android/media/our.app/a", Everything, Everything),
        ("/Android/data/our.app.extra/files", Nothing, Nothing),
        ("/Android/obb/other", Nothing, Nothing),
        ("/Android/media/other/a", Nothing, Everything),
        ("/Android/Data/our.app", Nothing, Everything),
        ("/Download/a/b/c/d/e/f", Nothing, Everything),
    ] {
        let path = format!("/storage/emulated/0{name}");
        for (index, expected) in [restricted, broad].into_iter().enumerate() {
            access.everything.set(index == 1);
            let (found, calls) = measure(|| access.reach(path.as_bytes()));
            assert_eq!(found, expected, "{path} broad={index}");
            allocations[index] += calls;
        }
    }
    eprintln!("restricted_broad={allocations:?}");
    assert_eq!(allocations, [0, 0]);
}
"""


def harness(test):
    shared = SOURCE.with_suffix("").joinpath("shared.rs").read_text()
    if test == RESOLVE:
        source = constants(shared, "MOUNT", "USER") + extract(
            shared, "pub(super) fn resolve", "/// The directories above"
        )
    else:
        source = (
            CHANNEL + constants(shared, "MOUNT")
            + extract(shared, "pub(super) struct Access", "pub(super) fn identity")
            + extract(shared, "impl Access {", "impl Descriptors {")
        )
    return PILOT.replace("/* SOURCE */", source) + test


class SharedAccess(unittest.TestCase):
    def test_resolve_allocations(self):
        self.assertEqual(run_harness("resolve_allocations", harness(RESOLVE)), 0)

    def test_reach_without_collection(self):
        self.assertEqual(run_harness("reach_without_collection", harness(REACH)), 0)
