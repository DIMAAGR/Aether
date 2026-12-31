"""AET-249. Synthetic parcels only. Captured data stays in the probe."""
import unittest

from .selecao import ROOT, function, pilot
from .wire_text import HARNESS
from .constant_modules import CORE


def capture_dependencies():
    digest = (ROOT / "src/shared/algorithms/digest.rs").read_text()
    observation = ROOT / "src/subsystems/android/binder/observation.rs"
    return (CORE + f'#[path="{observation}"] mod observation;\n'
            + "mod shared { pub mod algorithms { pub mod digest {\n"
            + function(digest, "digest_hex") + "\n" + function(digest, "append_hex")
            + "\n} } }\n")


def exercise(case):
    root = ROOT / "src/subsystems/android/binder"
    source = (root / "reference_capture.rs").read_text().split("#[cfg(test)]")[0]
    wire = (root / "wire.rs").read_text()
    entry = "fn descriptor(&mut self) -> io::Result<String> {"
    assert wire.count(entry) == 1
    wire = wire.replace(entry, entry + " super::DECODE.fetch_add(1,super::Relaxed);")
    pilot(capture_dependencies() + HARNESS.split("const VALUES:")[0] + "\nmod wire {\n" + wire + r"""
}
static DECODE:AtomicUsize=AtomicUsize::new(0);
#[derive(Copy,Clone)]
enum FixturePrincipal { ActivityProbe, Other }
impl FixturePrincipal {
    fn name(self)->&'static str { match self { Self::ActivityProbe=>"app",Self::Other=>"host" } }
}
static LOG:std::sync::Mutex<Vec<String>>=std::sync::Mutex::new(Vec::new());
macro_rules! writeln {
    ($sink:expr,$($args:tt)*)=>{{
        crate::LOG.lock().unwrap().push(format!($($args)*));
        std::io::Result::Ok(())
    }};
}
mod capture {
""" + source + r"""
use super::{FixturePrincipal::*,DECODE,LOG,measured,Writer};
use std::sync::atomic::Ordering::Relaxed;
fn frame()->Vec<u8> {
    let mut w=Writer::default();
    w.interface("android.ITest");
    w.bytes
}
pub fn run(){
""" + case + "\n}\n}\nfn main(){capture::run()}")


class BinderCapture(unittest.TestCase):
    def test_observation_labels(self):
        binder = ROOT / "src/subsystems/android/binder"
        for name in ("transaction_count.rs", "reference_capture.rs"):
            body = (binder / name).read_text()
            self.assertIn("observation::platform_interface", body)
            self.assertNotIn('starts_with("com.android.")', body)
        path = binder / "observation.rs"
        pilot(f'#[path="{path}"] mod observation;\n' + r"""
fn main() {
    use observation::platform_interface;
    for prefix in ["android.", "com.android."] {
        for size in [96, 97, 127, 128, 129] {
            let name = format!("{prefix}{}", "A".repeat(size - prefix.len()));
            assert_eq!(platform_interface(&name), size <= 128);
        }
        assert!(platform_interface(&format!("{prefix}I_2$Inner")));
        for bad in ["é", "/", "-", " ", "\n", "\0"] {
            assert!(!platform_interface(&format!("{prefix}I{bad}")));
        }
    }
    for other in ["", "app.I", "androidx.I", "android", "com.androidx.I"] {
        assert!(!platform_interface(other));
    }
}
""")

    def test_budget(self):
        exercise(r"""
let cap=ReferenceCapture::parse("android.ITest:2").unwrap();
let bytes=frame();
std::thread::scope(|scope|{
    for _ in 0..4 {
        scope.spawn(||{
            for _ in 0..160 {cap.request(ActivityProbe,Other,&bytes,&[],2);}
        });
    }
});
let mut ids:Vec<_>=LOG.lock().unwrap().iter().map(|line|
    line.split_whitespace().nth(1).unwrap().strip_prefix("id=").unwrap().parse::<u64>().unwrap()
).collect();
ids.sort_unstable();
assert_eq!(ids,(1..=MAX_CAPTURES).collect::<Vec<_>>());
let before=DECODE.swap(0,Relaxed);
assert!((512..=640).contains(&before));
for _ in 0..64 {assert!(cap.request(ActivityProbe,Other,&bytes,&[],2).is_none());}
assert_eq!(DECODE.load(Relaxed),0);
assert_eq!(cap.next.load(Relaxed),MAX_CAPTURES+1);
""")
# The offset table may contain repeated and extreme values.
    def test_output(self):
        exercise(r"""
let bytes=(0..=255).collect::<Vec<u8>>();
let expected=bytes.iter().map(|b|format!("{b:02x}")).collect::<String>();
assert_eq!(digest_hex(&bytes),expected);
assert_eq!(digest_hex(&[]),"");
assert_eq!(list(&[]),"-");
assert_eq!(list(&[0,u64::MAX,0]),"0,18446744073709551615,0");
let offsets=(0..512).map(|i|i*24).collect::<Vec<u64>>();
let expected=offsets.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
let (actual,cost)=measured(||list(&offsets));
assert_eq!(actual,expected);
assert_eq!(cost.0,1);
assert!(cost.1<=1);
""")

    def test_filters(self):
        exercise(r"""
for bad in ["", "android.ITest:0", "unknown.IFoo:1", "android.ITest:16777216"] {
    assert!(ReferenceCapture::parse(bad).is_none());
}
let mut cap=ReferenceCapture::parse("android.ITest:1;android.ITest:2").unwrap();
cap.activity_only=true;
let bytes=frame();
assert_eq!(cap.request(Other,Other,&bytes,&[],2),None);
assert_eq!(DECODE.load(Relaxed),0);
assert_eq!(cap.request(ActivityProbe,Other,&bytes,&[],1),None);
assert_eq!(cap.request(ActivityProbe,Other,&[0;3],&[],2),None);
assert!(LOG.lock().unwrap().is_empty());
cap.next.store(MAX_CAPTURES, Relaxed);
let id=cap.request(ActivityProbe,Other,&bytes,&[8,32],2).unwrap();
assert_eq!(id,512);
assert_eq!(cap.request(ActivityProbe,Other,&bytes,&[],2),None);
cap.reply(id,true,&[0,255],&[]);
assert_eq!(*LOG.lock().unwrap(),[
    format!("binder-capture id=512 dir=request sender=app target=host interface=android.ITest code=2 objects=8,32 hex={}",digest_hex(&bytes)),
    "binder-capture id=512 dir=reply status=1 objects=- hex=00ff".to_owned()
]);
""")
