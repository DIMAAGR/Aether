"""Two new structural groups from the post-migration comparison."""
import unittest

from .allocations import FRESH_COUNTER
from .darwin_alloc import check
from .selecao import PACKAGE, ROOT, function, pilot


class ResidualGroups(unittest.TestCase):
    def test_array(self):
        for path in [PACKAGE / "gapps/render.rs", ROOT / "src/subsystems/environment/manifest.rs"]:
            self.assertEqual(path.read_text().count("fn list<T>"), 0, path)
        codec = (ROOT / "src/shared/codecs/json.rs").read_text()
        pilot(FRESH_COUNTER + function(codec, "write_array") + r"""
struct Once(u8);
fn main() {
    let mut out = String::with_capacity(80);
    out.push_str("prefix:");
    let mut items = [Once(2), Once(0), Once(1)].into_iter();
    let calls = std::cell::Cell::new(0);
    let before = FRESH.load(Relaxed);
    write_array(&mut out, std::iter::from_fn(|| {
        calls.set(calls.get()+1);
        items.next()
    }), |s, Once(n)| {
        write_array(s, 0..n, |s,i| s.push(char::from(b'0'+i)));
    });
    write_array(&mut out, std::iter::empty::<()>(), |_,_| panic!());
    assert_eq!(FRESH.load(Relaxed),before);
    assert_eq!(calls.get(),4);
    assert_eq!(out,"prefix:[[0,1],[],[0]][]");
}
""")

    def test_tracking(self):
        module = (ROOT / "src/platforms/macos/alloc_profile/mod.rs").read_text()
        wrappers = module.split("unsafe impl GlobalAlloc")[1].split("unsafe fn dealloc")[0]
        self.assertEqual(wrappers.count("Guard::active()"), 0)
        check(r"""
        let off=a.alloc_zeroed(l);
        assert!(!off.is_null());
        a.dealloc(off,l);
        assert_eq!(count(),0);
        start();
        assert!(allocated(std::ptr::null_mut(),l).is_null());
        assert_eq!(count(),0);
        let p=a.alloc(l);
        let z=a.alloc_zeroed(l);
        assert!(!p.is_null() && !z.is_null());
        assert_eq!(count(),2);
        assert_eq!(id(p),Some(1));
        assert_eq!(id(z),Some(2));
        assert_eq!(std::slice::from_raw_parts(z,l.size()), &[0u8;32]);
        assert_eq!(LIVE_BYTES.load(Relaxed),64);
        a.dealloc(p,l);
        a.dealloc(z,l);
        assert_eq!(count(),2);
        assert_eq!(LIVE_BYTES.load(Relaxed),0);
        assert_eq!(LIVE_COUNT.load(Relaxed),0);
""")
