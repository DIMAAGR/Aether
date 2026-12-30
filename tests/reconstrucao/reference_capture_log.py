"""AET-245. Only synthetic capture records and private subprocesses."""
import unittest

from .selecao import ROOT, pilot
from .binder_capture import capture_dependencies


def exercise(case, partial=False):
    binder = ROOT / "src/subsystems/android/binder"
    source = (binder / "reference_capture.rs").read_text().split("#[cfg(test)]")[0]
    wire = (binder / "wire.rs").read_text()
    if partial:
        # Change only the destination in this copy. The real pipe cases run
        # unmodified production code, including the standard error writer.
        source = source.replace("std::io::stderr()", "crate::Partial")
    pilot(capture_dependencies() + r"""
const TYPE_FD:u32=0x6664_2a85;
#[derive(Clone,Copy)]enum FixturePrincipal {ActivityProbe,Other}
impl FixturePrincipal {
    fn name(self)->&'static str { match self {Self::ActivityProbe=>"app",Self::Other=>"host"} }
}
mod wire {
""" + wire + "\n}\n" + (PARTIAL if partial else "") + "\nmod capture {\n" + source + r"""
pub fn run(){
    use super::FixturePrincipal::*;
    let c=ReferenceCapture::parse("android.ITest:1").unwrap();
    let mut w=super::wire::Writer::default();
    w.interface("android.ITest");
    let request=|| c.request(ActivityProbe,Other,&w.bytes,&[8,32],1);
""" + case + r"""
}
}
fn main(){
    if std::env::args().len()>1 {return capture::run()}
    let mut child=std::process::Command::new(std::env::current_exe().unwrap());
    child.arg("fixture");
""" + (WIRE if partial else BROKEN) + "\n}")


BROKEN = r"""
let (reader,writer)=std::io::pipe().unwrap();
drop(reader);
assert!(child.stderr(writer).status().unwrap().success());
"""

PARTIAL = r"""
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static CALLS:AtomicUsize=AtomicUsize::new(0);
// The original panic-on-error macro uses the same injected sink.
#[allow(unused_macros)]
macro_rules! eprintln {
    ($($args:tt)*)=>{{
        use std::io::Write as _;
        std::writeln!(crate::Partial,$($args)*).unwrap();
    }}
}
struct Partial;
impl std::io::Write for Partial {
    fn write(&mut self,b:&[u8])->std::io::Result<usize>{
        match CALLS.fetch_add(1,Relaxed) {
            0=>{assert_eq!(b[0],b'b');Ok(1)},
            1=>Err(std::io::ErrorKind::BrokenPipe.into()),
            _=>std::io::stderr().write(b),
        }
    }
    fn flush(&mut self)->std::io::Result<()>{Ok(())}
}
"""

WIRE = r"""
let output=child.output().unwrap();
assert!(output.status.success(),"{}",String::from_utf8_lossy(&output.stderr));
let hex=String::from_utf8(output.stdout).unwrap();
assert_eq!(String::from_utf8(output.stderr).unwrap(),format!(
    "binder-capture id=2 dir=request sender=app target=host interface=android.ITest code=1 objects=8,32 hex={hex}\nbinder-capture id=2 dir=reply status=1 objects=- hex=00ff\n"));
"""


class ReferenceCaptureLog(unittest.TestCase):
    def test_request_failure(self):
        exercise(r"""
assert_eq!(request(),None);
assert_eq!(c.next.load(Ordering::Relaxed),2);
""")

    def test_reply_failure(self):
        exercise(r"""
let _=request;
c.reply(17,true,&[0,255],&[]);
assert_eq!(c.next.load(Ordering::Relaxed),1);
""")

    def test_wire(self):
        exercise(r"""
use super::{CALLS,Relaxed};
assert_eq!(c.request(ActivityProbe,Other,&w.bytes,&[],2),None);
assert_eq!(CALLS.load(Relaxed),0);
assert_eq!(request(),None);
assert_eq!(CALLS.load(Relaxed),2);
let id=request().unwrap();
assert_eq!(id,2);
c.reply(id,true,&[0,255],&[]);
CALLS.store(0,Relaxed);
c.reply(1,false,&[3],&[]);
assert_eq!(CALLS.load(Relaxed),2);
assert_eq!(c.next.load(Relaxed),3);
for byte in w.bytes{print!("{byte:02x}")}
""", partial=True)
