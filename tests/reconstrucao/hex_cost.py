"""Check the actual byte encoder with the system allocator in one quiet process."""
from pathlib import Path
import subprocess
import tempfile
import unittest


class HexCost(unittest.TestCase):
    def test_lowercase_without_per_byte_allocations(self):
        root = Path(__file__).resolve().parents[2]
        code = (root / "src/shared/algorithms/digest.rs").read_text()
        # Compile the pure functions in isolation so other threads and SHA-256
        # do not contribute to the allocator observations.
        methods = []
        for name in ["digest_hex", "append_hex"]:
            start = code.find(f"pub(crate) fn {name}(")
            if start != -1:
                methods.append(code[start:code.index("\n}", start) + 2])
        program = r"""
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static CALLS: AtomicUsize = AtomicUsize::new(0);
struct Observer;
#[global_allocator]
static ALLOCATOR: Observer = Observer;

// SAFETY: forward the original address and layout to System without any
// allocation in the observer. Default realloc also routes through alloc.
unsafe impl GlobalAlloc for Observer {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}
fn main() {
    let source: Vec<_> = (0..=255u8).rev().collect();
    let mut counts = Vec::with_capacity(4);
    for len in [0, 12, 32, 256] {
        let bytes = &source[..len];
        let expected: String = bytes.iter().map(|v| format!("{v:02x}")).collect();
        CALLS.store(0, Relaxed);
        let result = std::hint::black_box(digest_hex(std::hint::black_box(bytes)));
        let calls = CALLS.load(Relaxed);
        assert_eq!(result, expected);
        counts.push(calls);
    }
    let mut path = Vec::with_capacity(4 + 24 + 1);
    path.extend_from_slice(b"/\xffx/");
    let prefix = path.len();
    CALLS.store(0, Relaxed);
    for fill in [0, 255, 1] {
        path.truncate(prefix);
        append_hex(&mut path, &[fill; 12]);
        path.push(0);
    }
    assert_eq!(CALLS.load(Relaxed), 0);
    assert_eq!(path, b"/\xffx/010101010101010101010101\0");
    println!("allocations {counts:?}");
    assert_eq!(counts, [0, 1, 1, 1]);
}
"""
        with tempfile.TemporaryDirectory() as work:
            path = Path(work) / "cost.rs"
            path.write_text("\n".join(methods) + program)
            exe = path.with_suffix("")
            subprocess.run(["rustc", "--edition=2024", path, "-o", exe], check=True)
            subprocess.run([exe], check=True)
