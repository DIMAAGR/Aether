"""R244-CAP. Count the actual v1 formatter and serialize the last slot."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


def run(case):
    source = (ROOT / "src/platforms/macos/stages.rs").read_text()
    source = source.split("#[cfg(test)]", 1)[0]
    entry = "fn line(&self) -> String {"
    assert source.count(entry) == 1
    source = source.replace(entry, entry + " crate::LINES.fetch_add(1, Ordering::Relaxed);")
    quota = "fn full(&self) -> bool {"
    if "crate::CHECKS" in case:
        assert source.count(quota) == 1
        source = source.replace(quota, quota + " crate::CHECKS.fetch_add(1, Ordering::Relaxed);")
    pilot(FRESH_COUNTER + r'''
static CHECKS:AtomicUsize=AtomicUsize::new(0);
static LINES:AtomicUsize=AtomicUsize::new(0);
static CLOCKS:AtomicUsize=AtomicUsize::new(0);
mod process {
    pub enum Clock { Monotonic, Realtime, ThreadCpuTime }
    pub fn clock_ns(_:Clock)->std::io::Result<i64> {
        Ok(crate::CLOCKS.fetch_add(1,crate::Relaxed) as i64)
    }
}
mod stages {
''' + source + r'''
    pub fn probe() {
        use crate::{FRESH,CLOCKS,LINES,Relaxed};
        enable();
        for _ in 1..MOST-1 { mark("kept"); }
        assert_eq!(LINES.load(Relaxed), MOST-1);
        let path="stages.jsonl";
''' + case + r'''
    }
}
fn main() { stages::probe(); }
''')


class StagesLimit(unittest.TestCase):
    def test_buffered_limit(self):
        run(r"""
        timed_bytes("last",42,||assert!(enabled()));
        let before=OUTPUT.lock().unwrap().waiting.clone();
        assert_eq!(before.iter().filter(|v|**v==b'\n').count(),MOST);
        let clocks=CLOCKS.load(Relaxed);
        FRESH.store(0,Relaxed);
        for _ in 0..128 {
            mark("ignored");
            assert_eq!(timed("ignored",||7),7);
        }
        let fresh=FRESH.load(Relaxed);
        let extra=LINES.load(Relaxed)-MOST;
        let reads=CLOCKS.load(Relaxed)-clocks;
        attach(File::create(path).unwrap()).unwrap();
        assert_eq!(std::fs::read(path).unwrap(),before);
        let text=std::str::from_utf8(&before).unwrap();
        assert!(text.lines().next().unwrap().contains("clock.realtime"));
        let last=text.lines().last().unwrap();
        assert!(last.contains("last") && last.ends_with("\"bytes\":42}"));
        assert_eq!(reads,128*5);
        println!("extra={extra} fresh={fresh} clocks={reads}");
        assert_eq!((extra,fresh),(0,0));
""")

    def test_concurrent_last_slot(self):
        run(r"""
        attach(File::create(path).unwrap()).unwrap();
        let clocks=CLOCKS.load(Relaxed);
        let barrier=std::sync::Barrier::new(8);
        std::thread::scope(|pool| {
            for _ in 0..8 {
                pool.spawn(|| {
                    barrier.wait();
                    mark("last");
                });
            }
        });
        let text=std::fs::read_to_string(path).unwrap();
        assert_eq!(text.lines().count(),MOST);
        assert!(text.lines().last().unwrap().contains("last"));
        assert_eq!(OUTPUT.lock().unwrap().records,MOST);
        assert_eq!(CLOCKS.load(Relaxed)-clocks,8);
        let extra=LINES.load(Relaxed)-MOST;
        println!("extra={extra} records={MOST}");
        assert_eq!(extra,0);
""")

    def test_one_decision(self):
        run(r"""
        assert!(!std::path::Path::new(path).exists());
        mark("last");
        mark("ignored");
        let mut out=OUTPUT.lock().unwrap();
        out.add("ignored");
        assert_eq!(out.records,MOST);
        assert_eq!(LINES.load(Relaxed),MOST);
        let checks=crate::CHECKS.load(Relaxed);
        println!("attempts={} checks={checks}",MOST+2);
        assert_eq!(checks,MOST+2);
""")
