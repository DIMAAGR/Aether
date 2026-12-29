"""Check the real Linux decision using the guest receiver and a private file."""
import unittest

from .binder_arena import BINDER, arena
from .selecao import ROOT


def decision():
    text = (ROOT / "src/subsystems/linux/binder/mod.rs").read_text()
    start = text.index("\n", text.index("let receiver = file.receiver()", text.index("let waiting =")))
    end = text.index("                if let Some(slot) = slot", start)
    return r"""
fn choose(receiver:&mut Receiver)->Result<Result<Option<u32>,i64>,()> {
    const EBUSY:i64=16;
""" + text[start:end] + """
    Ok(Ok(slot))
}
"""


class BinderBuffers(unittest.TestCase):
    def test_visits(self):
        arena(decision() + r"""
let mut r=open(32);
for _ in 0..16 {
    let slot=r.reserve().unwrap();
    r.publish(slot,&[1],|_|true).unwrap();
    r.unreserve(slot);
}
for _ in 0..8{r.reserve().unwrap();}
VISITS.store(0,Relaxed);
LOOKUPS.store(0,Relaxed);
assert_eq!(choose(&mut r),Ok(Ok(Some(24))));
assert_eq!((VISITS.load(Relaxed),LOOKUPS.load(Relaxed)),(24,0));
""")

    def test_exhaustion(self):
        arena(decision() + r"""
let mut r=open(4);
let a=choose(&mut r).unwrap().unwrap().unwrap();
let b=choose(&mut r).unwrap().unwrap().unwrap();
let addr=r.publish(b,&[1;3*P],|_|true).unwrap();
r.unreserve(b);
assert_eq!(choose(&mut r),Ok(Ok(None)));
r.publish(a,&[],|_|true).unwrap();
r.unreserve(a);
assert_eq!(choose(&mut r),Ok(Err(-16)));
assert_eq!(r.free_pointer(addr).unwrap(),b);
assert_eq!(choose(&mut r),Ok(Ok(Some(b))));
r.unreserve(b);
std::fs::remove_file("arena").unwrap();
let mut large=open(128);
for i in 0..32 {
    let id=choose(&mut large).unwrap().unwrap().unwrap();
    assert_eq!(id,i);
    if i!=31 {
        large.publish(id,&[],|_|true).unwrap();
        large.unreserve(id);
    }
}
assert_eq!(choose(&mut large),Ok(Ok(None)));
large.publish(31,&[],|_|true).unwrap();
large.unreserve(31);
assert_eq!(choose(&mut large),Ok(Err(-16)));
""")

    def test_owners(self):
        parent = (BINDER / "mod.rs").read_text().split("#[cfg(test)]")[0]
        self.assertIn("mod buffers;", parent)
        self.assertIn("mod device;", parent)
        device = (BINDER / "device.rs").read_text()
        buffers = (BINDER / "buffers.rs").read_text()
        self.assertNotIn("PAGE_SIZE", parent + device)
        self.assertIn("guest_abi::PAGE_SIZE", buffers)
        self.assertIn("impl Receiver", buffers)
        self.assertIn("impl OpenFile", device)
        self.assertNotIn("impl OpenFile", parent + buffers)
        self.assertNotIn("impl Receiver", parent + device)
