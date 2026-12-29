"""Count temporary storage only. This pilot never builds or runs guest code."""
import unittest

from .selecao import ROOT, function, pilot

TLS = ROOT / "src/platforms/macos/thread_pointer"

# Follow hex_cost's single-threaded System observer. Keep the digest witness
# independent of real hashing, and compare every input byte in order.
COMMON = r"""
use std::{alloc::{GlobalAlloc, Layout, System}, io, ops::Range,
          sync::atomic::{AtomicUsize, Ordering::Relaxed}};
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
static CHECKS: AtomicUsize = AtomicUsize::new(0);
struct Observer;
#[global_allocator]
static ALLOCATOR: Observer = Observer;
// SAFETY: forward the unchanged layout and pointer, no allocations in hooks.
unsafe impl GlobalAlloc for Observer {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        BYTES.fetch_add(layout.size(), Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) }
    }
}
fn reset() {
    ALLOCS.store(0, Relaxed);
    BYTES.store(0, Relaxed);
    CHECKS.store(0, Relaxed);
}
fn counts()->(usize,usize,usize) {
    (ALLOCS.load(Relaxed), BYTES.load(Relaxed), CHECKS.load(Relaxed))
}
const MRS:u32 = 0x100;
const MSR:u32 = 0x200;
const NOP:u32 = 0;
fn input(words:[u32;4])->[u8;16] {
    words.map(u32::to_le_bytes).as_flattened().try_into().unwrap()
}
fn sha256_hex(bytes:&[u8])->String {
    CHECKS.fetch_add(1,Relaxed);
    if bytes.is_empty() { return "empty".into() }
    assert_eq!(bytes,input([4,FIRST,12,LAST]));
    "checked".into()
}
fn branch(_:usize,_:usize)->io::Result<u32> { Ok(0) }
"""


def boundary():
    source = (TLS / "adaptation.rs").read_text()
    adapted = source[source.index("pub(crate) struct Adapted"):source.index("// Referência")]
    return COMMON + adapted.replace("pub(super)", "pub(crate)")


class HostContext(unittest.TestCase):
    def test_tls_inventory(self):
        encode = function((TLS / "adaptation.rs").read_text(), "encode_at")
        encode = encode.replace("pub(super)", "pub(crate)")
        pilot(boundary() + r"""
const FIRST:u32=MRS|1;
const LAST:u32=MSR|2;
struct Plan;
struct Code;
impl Code { fn bytes(self)->[u8;0] { [] } }
enum Site { Rewrite(u32), Stub(Vec<u8>), Code(Code) }
impl Plan {
    fn pool(&self)->Vec<u8> { Vec::new() }
    fn site(&self, op:u32, _:usize, _:usize, _:usize)->io::Result<Site> {
        assert!(op==FIRST || op==LAST);
        Ok(Site::Rewrite(0))
    }
}
""" + encode + r"""
fn main(){
    let file=input([FIRST,FIRST,7,LAST]);
    let process=|expected| encode_at(&file,4..16,64,0,expected,&Plan);
    reset();
    let plain=std::hint::black_box(process(None).unwrap());
    let cost=counts();
    assert_eq!(plain.sites,2);
    assert_eq!(plain.file,input([FIRST,0,7,0]));
    assert!(plain.stubs.is_empty());
    assert_eq!(plain.text_base,64);
    reset();
    let checked=process(Some("checked")).unwrap();
    assert_eq!(CHECKS.load(Relaxed),1);
    assert_eq!(checked.file,plain.file);
    assert_eq!(checked.stubs,plain.stubs);
    assert_eq!(checked.sites,plain.sites);
    assert!(process(Some("wrong")).is_err());
    assert_eq!(CHECKS.load(Relaxed),2);
    assert!(encode_at(&file,8..12,0,16,Some("empty"),&Plan).is_ok());
    assert_eq!(CHECKS.load(Relaxed),3);
    assert!(encode_at(&file,1..12,0,16,Some("checked"),&Plan).is_err());
    assert_eq!(CHECKS.load(Relaxed),3);
    assert_eq!(cost,(2,file.len()+(4<<10),0));
}
""")

    def test_service_inventory(self):
        service = function((TLS / "mod.rs").read_text(), "add_svc")
        # Only artificial data markers. Substitute the tag in the mask check
        # and the exact comparison together, keeping their distinction.
        self.assertEqual(service.split("let bridge = match")[0].count("0xd4000001"), 2)
        service = service.replace("0xd4000001", "0x00000001", 2)
        pilot(boundary() + r"""
const FIRST:u32=1;
const LAST:u32=1;
#[allow(non_upper_case_globals)]
const aether_linux_svc_bridge:usize=0;
#[allow(non_upper_case_globals)]
const aether_linux_clone_bridge:usize=0;
#[allow(non_upper_case_globals)]
const aether_linux_teardown_bridge:usize=0;
fn stub(_:u32,_:usize,_:usize)->io::Result<[u8;40]> { Ok([0;40]) }
fn destination()->Adapted {
    Adapted {text_base:0,file:vec![9;16],stubs:Vec::with_capacity(80),sites:0}
}
""" + service + r"""
fn main() {
    let file=input([FIRST,FIRST,7,LAST]);
    let mut plain=destination();
    reset();
    add_svc(&file,4..16,&mut plain,16,None,None).unwrap();
    let cost=counts();
    assert_eq!(plain.stubs,[0;80]);
    assert_eq!(plain.file,input([0x09090909,0,0x09090909,0]));
    let mut checked=destination();
    reset();
    add_svc(&file,4..16,&mut checked,16,Some("checked"),None).unwrap();
    assert_eq!(CHECKS.load(Relaxed),1);
    assert_eq!(checked.file,plain.file);
    assert_eq!(checked.stubs,plain.stubs);
    assert!(add_svc(&file,4..16,&mut destination(),16,Some("wrong"),None).is_err());
    assert_eq!(CHECKS.load(Relaxed),2);
    add_svc(&file,8..12,&mut destination(),16,Some("empty"),None).unwrap();
    assert_eq!(CHECKS.load(Relaxed),3);
    for expected in [Some("checked"),None] {
        let invalid=input([0,0x21,0,0]);
        assert!(add_svc(&invalid,4..16,&mut destination(),16,expected,None).is_err());
        assert_eq!(CHECKS.load(Relaxed),3);
    }
    assert_eq!(cost,(0,0,0));
}
""")
