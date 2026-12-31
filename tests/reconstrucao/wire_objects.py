"""AET-249. Real PrivateExtras, broker positions and Kept lifetime in isolation."""
import unittest

from .constant_modules import pilot
from .selecao import ROOT
from .wire_text import HARNESS


def objects(main):
    directory = ROOT / "src/subsystems/android/binder"
    wire = (directory / "wire.rs").read_text()
    marker = "self.objects.iter()"
    assert wire.count(marker) == 1
    wire = wire.replace(marker, marker + ".inspect(|_| { super::VISITS.fetch_add(1, super::Relaxed); })")
    parcel = (directory / "parcel/mod.rs").read_text().splitlines()
    limit = next(line for line in parcel if "const MAX_PARCEL:" in line)
    # Use the allocation meter from WIRE1–3, with the real codec instrumented
    # only at the point where each position of the broker's table is visited.
    pilot(HARNESS.split("const VALUES:")[0] + "use crate::core::constants::units::KIB;\n"
          + limit + '\nmod wire {\n' + wire + '\n}\n'
          + f'#[path="{directory}/kept.rs"] mod kept;\n'
          + f'#[allow(unfulfilled_lint_expectations)] #[path="{directory}/bundle/mod.rs"] mod bundle;\n'
          + FIXTURE + main)


FIXTURE = r"""
use bundle::PrivateExtras;
use kept::{Kept, Released};
static VISITS: AtomicUsize = AtomicUsize::new(0);
const LOCAL: u32 = 0x7362_2a85;
const HANDLE: u32 = 0x7368_2a85;
const MAGIC: i32 = 0x4c44_4e42;

// One opaque entry containing the supplied 24-byte objects. Only the
// envelope and listed positions are parsed, never application classes.
fn frame(objects: &[(u32,u64,u64)]) -> Vec<u8> {
    let mut out = Writer::default();
    out.i32(91).i32((4 + 24*objects.len()) as i32).i32(MAGIC).i32(1);
    for &(kind,node,cookie) in objects {
        out.i32(kind as i32).i32(3).i64(node as i64).i64(cookie as i64);
    }
    out.i32(71);
    out.bytes
}
fn read(bytes: &[u8], offsets: &[u64]) -> (PrivateExtras,usize,(usize,usize)) {
    let mut reader = Reader::with_objects(bytes,offsets);
    assert_eq!(reader.i32().unwrap(),91);
    VISITS.store(0, Relaxed);
    let (result,cost) = measured(|| PrivateExtras::read(&mut reader));
    let visits = VISITS.load(Relaxed);
    assert_eq!(reader.i32().unwrap(),71);
    assert!(reader.is_empty());
    (result.unwrap().unwrap(),visits,cost)
}
fn send(extras:&PrivateExtras, allow:impl Fn(u64)->bool, original:&[u8]) -> Vec<u64> {
    let mut out = Writer::default();
    out.i64(1);
    let mut offsets = vec![0];
    extras.write_with_objects(&mut out,&mut offsets,allow);
    assert_eq!(&out.bytes[8..],&original[4..original.len()-4]);
    offsets
}
"""


class WireObjects(unittest.TestCase):
    def test_frame(self):
        objects(r"""
fn main() {
    let bytes = frame(&[(LOCAL,13,13), (LOCAL,0,0), (LOCAL,7,7)]);
    let (extras,_,_) = read(&bytes,&[64,40,16,16]);
    for prefix in [0,4,12] {
        for allow in [false,true] {
            let mut plain = Writer {bytes: vec![42;prefix]};
            let mut listed = Writer {bytes: plain.bytes.clone()};
            let mut positions = vec![1];
            let visits = std::cell::RefCell::new(Vec::new());
            extras.write(&mut plain);
            extras.write_with_objects(&mut listed,&mut positions,|node| {
                visits.borrow_mut().push(node);
                allow
            });
            assert_eq!(&plain.bytes[..prefix],vec![42;prefix]);
            assert_eq!(&plain.bytes[prefix..],&bytes[4..bytes.len()-4]);
            assert_eq!(plain.bytes,listed.bytes);
            assert_eq!(visits.into_inner(),[7,13,13]);
            let base=prefix as u64;
            let want=if allow {vec![1,base+12,base+36,base+60]} else {vec![1,base+36]};
            assert_eq!(positions,want);
            let empty=PrivateExtras::default();
            empty.write(&mut plain);
            empty.write_with_objects(&mut listed,&mut positions,|_|panic!());
            assert_eq!(plain.bytes,listed.bytes);
            assert_eq!(&listed.bytes[prefix+bytes.len()-8..],&[0;4]);
            assert_eq!(positions,want);
        }
    }
}
""")

    def test_frame_owner(self):
        code = (ROOT / "src/subsystems/android/binder/bundle/objects.rs").read_text()
        self.assertEqual(code.count("self.write_body(writer)"), 2)
        self.assertEqual(code.count("writer.i32(MAGIC)"), 1)

    def test_scan(self):
        objects(r"""
fn main() {
    let bytes = frame(&[
        (LOCAL,17,17), (HANDLE,19,7), (LOCAL,0,0), (LOCAL,5,6),
        (TYPE_FD,4,0), (HANDLE,1u64<<32,0), (0,12,12), (LOCAL,23,23),
        (HANDLE,u32::MAX as u64,0),
    ]);
    // One local unlisted, two occurrences of the same listed handle,
    // positions before, partially outside and after the body, plus overflow.
    let offsets = [0,40,16,64,88,112,136,160,208,40,212,232,u64::MAX];
    let (extras,visits,_) = read(&bytes,&offsets);
    assert_eq!(extras.nodes(),[17,0]);
    assert_eq!(extras.handles(),[19,u32::MAX,19]);
    assert!(extras.strange(offsets.len(), |_| true));
    assert!(!extras.strange(5, |node| { assert_ne!(node,0); node==17 }));
    assert!(extras.strange(5, |_| false));
    let (unlisted,n,_) = read(&bytes,&[]);
    assert!(unlisted.handles().is_empty() && unlisted.nodes().is_empty());
    assert_eq!(n,0);
    for length in [-2i32,-1,0] {
        let value = length.to_le_bytes();
        let mut r = Reader::with_objects(&value,&[0]);
        let result = PrivateExtras::read(&mut r).unwrap();
        assert_eq!(result.is_some(), length==0);
        assert!(r.is_empty());
    }
    for (size,magic,count,actual,valid) in [
        (4,MAGIC,0,4,true),(4,MAGIC,1,4,false),(4,MAGIC,-1,4,false),
        (5,MAGIC,0,8,false),(4,0,0,4,false),(8,MAGIC,0,8,false),
        (12,MAGIC,1,8,false),(MAX_PARCEL,MAGIC,1,MAX_PARCEL,true),
        (MAX_PARCEL+4,MAGIC,1,MAX_PARCEL+4,false),
    ] {
        let mut w = Writer::default();
        w.i32(size as i32).i32(magic).i32(count);
        w.bytes.resize(8+actual,0);
        let result = PrivateExtras::read(&mut Reader::new(&w.bytes));
        if valid { assert!(result.unwrap().is_some()); }
        else { assert_eq!(result.unwrap_err().kind(),InvalidData); }
    }
    println!("offsets {} visits {visits}",offsets.len());
    assert_eq!(visits,offsets.len());
}
""")

    def test_keep(self):
        objects(r"""
fn main() {
    let bytes = frame(&[
        (HANDLE,7,0),(LOCAL,11,11),(LOCAL,0,0),(HANDLE,7,0),(LOCAL,13,13),
    ]);
    let (mut extras,_,_) = read(&bytes,&[16,40,64,88,112]);
    assert_eq!(extras.handles(),[7,7]);
    assert_eq!(extras.nodes(),[11,0,13]);
    assert_eq!(send(&extras, |_| false,&bytes),[0,68]);
    assert_eq!(send(&extras, |n| { assert_ne!(n,0); n==11 },&bytes),[0,44,68]);
    let released = Released::default();
    extras.keep(Kept::new(extras.handles(),&released),|n| { assert_ne!(n,0); n==11 });
    let copy = extras.clone();
    drop(extras);
    assert!(released.take().is_empty());
    assert_eq!(send(&copy, |_| false,&bytes),[0,20,44,68,92]);
    assert_eq!(send(&copy, |_| true,&bytes),[0,20,44,68,92,116]);
    drop(copy);
    assert_eq!(released.take(),[7,7]);
    assert!(released.take().is_empty());

    // Only the opaque body needs storage if every listed object is refused.
    let rejected = frame(&[(TYPE_FD,7,0); 64]);
    let positions = (0..64).map(|i|16+24*i).collect::<Vec<u64>>();
    let (refused,_,cost) = read(&rejected,&positions);
    assert!(refused.strange(64, |_| true));
    assert!(refused.handles().is_empty() && refused.nodes().is_empty());
    assert_eq!(send(&refused, |_| true,&rejected),[0]);
    println!("rejected allocations and reallocations {cost:?}");
    assert_eq!(cost,(1,0));
}
""")
