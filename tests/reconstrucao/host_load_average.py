"""Check complete, short and failed host load samples without linking the runtime."""
import unittest

from .selecao import ROOT, function, pilot


class HostLoadAverage(unittest.TestCase):
    def test_complete_sample(self):
        source = (ROOT / "src/platforms/macos/process/mod.rs").read_text()
        pilot(function(source, "load_average") + r"""
mod libc {
    use std::cell::Cell;
    thread_local! { pub static COUNT: Cell<i32> = const { Cell::new(-1) }; }
    pub const VALUES: [f64; 3] = [1.25, 0.0, 9.5];

    pub unsafe fn getloadavg(out: *mut f64, len: i32) -> i32 {
        assert_eq!(len, 3);
        let count = COUNT.get();
        // SAFETY: the caller supplies three writable slots. Only the
        // prefix reported by the simulated call is initialized here.
        unsafe { out.copy_from_nonoverlapping(VALUES.as_ptr(), count.max(0) as usize) };
        count
    }
}
fn main() {
    for count in [-1, 0, 1, 2, 3] {
        libc::COUNT.set(count);
        assert_eq!(load_average(), (count == 3).then_some(libc::VALUES));
    }
}
""")
