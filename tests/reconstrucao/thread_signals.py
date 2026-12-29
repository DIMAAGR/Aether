"""Only inert signal-policy expressions, never a native handler or guest."""
import re
import unittest

from .selecao import ROOT, pilot

SIGNALS = ROOT / "src/subsystems/linux/signals"


class ThreadSignals(unittest.TestCase):
    def test_local_pid(self):
        source = (SIGNALS / "actions.rs").read_text()
        slot = source[source.index("#[derive(Clone, Copy, Default)]"):source.index("pub(super) static ACTIONS")]
        impl = source[source.index("impl ActionSlot"):source.index("pub(in crate::subsystems::linux) fn sigaction")]
        policy = source[source.index("#[derive(Debug, PartialEq)]"):source.index("pub(in crate::subsystems::linux) fn sigtimedwait")]
        pilot(r"""
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
#[derive(Debug, PartialEq)] struct Pending(&'static str);
static CALLS: AtomicUsize = AtomicUsize::new(0);
static EXITS: AtomicUsize = AtomicUsize::new(0);
mod platforms {
    pub mod process {
        use super::super::*;
        pub fn pid() -> i32 { CALLS.fetch_add(1, Relaxed); 17 }
        pub fn exit_worker(status: i32) -> ! {
            assert_eq!(status, 0);
            EXITS.fetch_add(1, Relaxed);
            std::panic::panic_any("stub exit")
        }
    }
}
""" + slot.replace("pub(super) ", "") + impl.replace("pub(super) ", "") + r"""
static ACTIONS: [ActionSlot; 64] = [const {
    ActionSlot { handler: AtomicU64::new(0), flags: AtomicU64::new(0), mask: AtomicU64::new(0) }
}; 64];
""" + policy.replace("pub(in crate::subsystems::linux) ", "") + r"""
fn main() {
    let denied = Err(Pending("kill fora do perfil"));
    let mut reads = Vec::new();
    let mut check = |pid: i64, signal: u64, app: bool, expected| {
        CALLS.store(0, Relaxed);
        let result = kill([pid as u64, signal, 0, 0, 0, 0], app);
        assert_eq!(result, expected);
        let count = CALLS.load(Relaxed);
        if signal > 64 { assert_eq!(count, 0); }
        else { reads.push(count); }
    };
    for app in [true, false] {
        check(17, 65, app, Ok(-22));
        check(19, u64::MAX, app, Ok(-22));
        check(17, 0, app, Ok(0));
        check((1 << 32) + 17, 0, app, Ok(0));
        check(19, 0, app, Ok(-1));
        check(19, 9, app, Ok(-1));
        for group in [0, -1, -17] { check(group, 9, app, Err(Pending("kill fora do perfil"))); }
    }
    check(-21, 9, false, Ok(-1));
    check(-21, 9, true, denied);
    check(17, 9, false, Err(Pending("kill fora do perfil")));
    check(17, 64, true, Err(Pending("kill fora do perfil")));
    check(17, 17, true, Ok(0));
    for handler in [1, 4] {
        ACTIONS[14].store(Action {handler, ..Action::default()});
        check(17, 15, true, if handler == 1 { Ok(0) } else { Err(Pending("kill fora do perfil")) });
    }
    assert_eq!(EXITS.load(Relaxed), 0);
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    CALLS.store(0, Relaxed);
    let exit = std::panic::catch_unwind(|| kill([17,9,0,0,0,0], true)).unwrap_err();
    std::panic::set_hook(hook);
    assert_eq!(exit.downcast_ref::<&str>(), Some(&"stub exit"));
    assert_eq!(EXITS.load(Relaxed), 1);
    reads.push(CALLS.load(Relaxed));
    println!("pid reads={reads:?}");
    assert!(reads.iter().all(|&count| count == 1));
}
""")

    def test_mask_constants(self):
        source = (SIGNALS / "mod.rs").read_text()
        actions = (SIGNALS / "actions.rs").read_text()
        mapping = actions[actions.index("pub(super)", actions.index("}; 64];")):actions.index("impl ActionSlot")]
        # Give every represented signal a distinct host number in reverse order.
        symbols = re.findall(r"=> libc::(SIG\w+)", mapping)
        self.assertEqual(len(set(symbols)), 29)
        host = "\n".join(f"pub const {name}: i32 = {31-i};" for i, name in enumerate(symbols))
        masks = source[source.index("fn host_mask("):source.index("pub(super) fn sigprocmask")]
        delivery = source[source.index('extern "C" fn deliver'):]
        effective = re.search(r"let effective = .*?;", delivery, re.S).group()
        resumed = re.search(r"native.set_mask\((.*?)\);", delivery, re.S).group(1)
        def count(expression):
            return expression.replace("native.mask()", "native").replace(
                "host_mask(", "count_host(").replace("guest_mask(", "count_guest(")
        pilot(r"""
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
mod libc {
    #[allow(non_camel_case_types)] pub type sigset_t = u32;
""" + host + "\n}\n" + mapping.replace("pub(super) ", "") + masks + r"""
static WORK: AtomicUsize = AtomicUsize::new(0);
fn count_host(input: u64) -> u32 { WORK.fetch_add(1, Relaxed); host_mask(input) }
fn count_guest(input: u32) -> u64 { WORK.fetch_add(1, Relaxed); guest_mask(input) }
fn pair(previous: u64, native: u32, restored: u64) -> (u64, u32) {
""" + count(effective) + "\n(effective, " + count(resumed) + r""")
}
fn main() {
    let mut cases = 0;
    for previous in (0..64).map(|i| 1u64 << i).chain([0, u64::MAX, 0xfeed_beef]) {
        for native in (0..32).map(|i| 1u32 << i).chain([0, u32::MAX, 0x55aa55aa]) {
            let restored = !previous;
            let (mut g, mut h) = (previous, native);
            for n in 1..=31 {
                if let Some(mapped) = host_signal(n) {
                    let a = 1u64 << (n-1);
                    let b = 1u32 << (mapped-1);
                    g = (g & !a) | if native & b != 0 { a } else { 0 };
                    h = (h & !b) | if restored & a != 0 { b } else { 0 };
                }
            }
            assert_eq!(pair(previous, native, restored), (g, h));
            cases += 1;
        }
    }
    let calls = WORK.load(Relaxed);
    println!("pairs={cases}, conversions={calls}");
    assert_eq!(calls, cases * 2);
}
""")
