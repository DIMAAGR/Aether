"""Inert contract probes. No live channels, memory maps or host file operations."""
import unittest

from .allocations import FRESH_COUNTER
from .linux_memory import method
from .selecao import ROOT, function
from .constant_modules import pilot

ANDROID = ROOT / "src/subsystems/android"


def transport():
    wire = (ANDROID / "binder/wire.rs").read_text().split("#[cfg(test)]")[0]
    refusal = ANDROID / "binder/refusal.rs"
    return FRESH_COUNTER + f'#[path="{refusal}"] mod refusal;\n' + "mod wire {\n" + wire + r"""
}
use wire::{Reader,Writer};
use crate::core::constants::{
    android::memory::{ALLOCATOR_BYTES, MAX_BUFFER_BYTES as MAX_SIZE, MAX_OUTSTANDING_BUFFERS},
    android::{
        binder::{INTERFACE, INTERFACE_VERSION, INTERFACE_HASH, PING},
        identity::{SYSTEM_APP_CONTEXT, SYSTEM_SERVER_CONTEXT, SYSTEM_UID},
        parcel::{EX_BAD_PARCELABLE as BAD_PARCEL, EX_SECURITY as SECURITY,
                 EX_UNSUPPORTED_OPERATION as UNSUPPORTED},
        service_log,
        window::MAX_BUFFER_EDGE,
    },
};
use std::io;
const NODE:u64=1;
const TYPE_FD:u32=0;
struct Call<'a>{node:u64,uid:u32,pid:u32,security_context:&'a [u8],code:u32,parcel:&'a [u8],objects:&'a [u64]}
#[derive(Debug)]
struct Parcel(Vec<u8>);
impl Parcel{fn new(bytes:Vec<u8>,offsets:Vec<u64>)->Self{assert!(offsets.is_empty());Self(bytes)}}
"""


class VolumeCalls(unittest.TestCase):
    def test_allocator(self):
        src = (ANDROID / "graphics_allocator.rs").read_text()
        body = src[src.index("pub(super) fn authorized_producer"):src.index("#[doc(hidden)]")]
        body += src[src.index("#[derive(Clone, Copy, Debug)]"):src.index("impl Allocator {")]
        body = body.replace("pub(super)", "pub(crate)").replace("match format {", "PIXEL.fetch_add(1,Relaxed); match format {")
        body += "impl Allocator {" + method(src, "dispatch") + "}"
        counter = transport().replace("GlobalAlloc, Layout,", "GlobalAlloc, Layout as HeapLayout,")
        pilot(counter.replace("layout: Layout", "layout: HeapLayout") + body + r"""
static PIXEL:AtomicUsize=AtomicUsize::new(0);
struct Allocator{calls:usize,fail:bool}
impl Allocator{
    fn allocate(&mut self,l:Layout,visual:bool)->io::Result<Parcel>{
        assert!(visual);assert_eq!((l.width,l.height,l.stride,l.format,l.size),(5,7,8,4,112));
        self.calls+=1;
        if self.fail{return Err(io::ErrorKind::OutOfMemory.into())}
        Ok(Parcel(vec![]))
    }
}
fn payload(format:i32,count:i32)->Vec<u8>{
    let mut w=Writer::default();
    w.interface(DESCRIPTOR).parcelable(|f|{
        f.i32(128);f.bytes.extend_from_slice(&[0;128]);
        f.i32(5).i32(7).i32(1).i32(format).i64(1).i64(0).i32(0);
    }).i32(count);
    w.bytes
}
fn main(){
    let data=payload(4,1);
    let c=Call{node:NODE,uid:10009,pid:1,security_context:b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
               code:2,objects:&[],parcel:&data};
    let mut a=Allocator{calls:0,fail:false};
    assert_eq!(a.dispatch(&Call{uid:10010,..c}).err(),Some((SECURITY,0)));
    assert_eq!(a.dispatch(&Call{objects:&[0],..c}).err(),Some((BAD_PARCEL,0)));
    let mut extra=payload(99,1);extra.push(0);
    assert_eq!(a.dispatch(&Call{parcel:&extra,..c}).err(),Some((BAD_PARCEL,0)));
    for data in [payload(99,1),payload(4,2)] {
        assert_eq!(a.dispatch(&Call{parcel:&data,..c}).err(),Some((SERVICE_SPECIFIC,UNSUPPORTED_DESCRIPTOR)));
    }
    let query=&data[..data.len()-4];
    assert_eq!(a.dispatch(&Call{code:3,parcel:query,..c}).unwrap().0,[0,0,0,0,1,0,0,0]);
    assert_eq!(a.calls,0);
    FRESH.store(0,Relaxed);PIXEL.store(0,Relaxed);
    assert!(a.dispatch(&c).unwrap().0.is_empty());
    let work=(FRESH.load(Relaxed),PIXEL.load(Relaxed));
    a.fail=true;
    assert_eq!(a.dispatch(&c).err(),Some((SERVICE_SPECIFIC,NO_RESOURCES)));
    assert_eq!(a.calls,2);assert_eq!(work,(0,1));
}
""")

    def test_inode(self):
        src = (ANDROID / "inode.rs").read_text()
        body = src[src.index("#[derive(Clone, Debug, PartialEq)]"):src.index("    pub(crate) fn of(")] + "}"
        counter = FRESH_COUNTER.replace("unsafe { System.realloc", "GROW.fetch_add(1,Relaxed); unsafe { System.realloc")
        pilot(counter + body + r"""
use std::io;
static GROW:AtomicUsize=AtomicUsize::new(0);
fn main(){
    let mut worst=0;
    for (uid,gid,mode,label) in [(0,1,0,""),(u32::MAX,u32::MAX,u32::MAX,"α"),
        (10123,0,0o3771,"u:object_r:synthetic:s0")]{
        let id=Identity{uid,gid,mode,label:label.into()};
        let expected=format!("{uid} {gid} {mode:o} {label}");
        GROW.store(0,Relaxed);FRESH.store(0,Relaxed);
        let b=id.encode();
        worst=worst.max(GROW.load(Relaxed));assert_eq!(FRESH.load(Relaxed),1);
        assert_eq!(b,expected.as_bytes());
        assert_eq!(Identity::recorded(Some(b)).unwrap(),id);
    }
    for raw in [&b"0 0 7 name extra"[..],b"0 1 8 bad",b"0 0 7",b"1 2 3 \xff",b"4294967296 0 7 bad"]{
        assert!(Identity::decode(raw).is_none());
    }
    assert_eq!(Identity::recorded(None).unwrap_err().kind(),io::ErrorKind::InvalidData);
    FRESH.store(0,Relaxed);assert!(Identity::decode(b"0 0 7 name ").is_none());
    assert_eq!((worst,FRESH.load(Relaxed)),(0,0));
}
""")

    def test_vold(self):
        src = (ANDROID / "vold/mod.rs").read_text() + (ANDROID / "vold/endpoint.rs").read_text().replace(
            "pub(super) fn request(", "fn request(")
        end = src.index("\n", src.index("EX_ILLEGAL_STATE as ILLEGAL_STATE;"))
        body = src[src.index("const DESCRIPTOR:"):end]
        body += function(src, "request") + "impl Vold<'_>{" + method(src, "volume") + method(src, "dispatch") + method(src, "answer") + "}"
        pilot(transport() + body + r"""
use std::cell::RefCell;
struct Host(RefCell<Vec<u32>>);
impl Host{
    fn watch(&self,_:u32,_:u64)->Result<(),()>{unreachable!()}
    fn forget(&self,_:u32,_:u64,_:bool)->Result<(),()>{unreachable!()}
    fn notify(&self,h:u32,code:u32,_:Vec<u8>)->Result<(),()>{
        assert_eq!(h,7);self.0.borrow_mut().push(code);Ok(())
    }
}
enum LaunchStorage{Prepared(()),Restoring}
impl LaunchStorage{
    fn revoke(&mut self){unreachable!()}
    fn reset(&mut self)->Result<(),i32>{unreachable!()}
    fn prepare(&mut self,_:Option<i32>)->Result<(),i32>{unreachable!()}
}
struct Media;
impl Media{fn metadata(&self)->Result<Self,()>{Ok(Media)}fn nlink(&self)->usize{1}}
struct Boot{launch:Option<LaunchStorage>,block_mounts:usize,media:Option<Media>,prepared_ce:bool,ce_policies:Vec<i32>,checkpoint:bool}
struct Vold<'a>{listener:Option<u32>,service:&'a Host,boot:Boot,started:bool,failed:bool,
               user_zero_serial:Option<i32>,secure_keyguard:bool}
fn exception(n:i32)->Vec<u8>{let mut w=Writer::default();w.i32(n).string("IVold").i32(0);w.bytes}
fn main(){
    let service=Host(RefCell::new(vec![]));
    let mut v=Vold{listener:None,service:&service,started:false,failed:false,user_zero_serial:Some(0),secure_keyguard:true,
        boot:Boot{launch:Some(LaunchStorage::Prepared(())),media:Some(Media),block_mounts:0,prepared_ce:true,
                  ce_policies:vec![],checkpoint:false}};
    let mut w=Writer::default();w.interface(DESCRIPTOR);
    let c=Call{node:NODE,uid:1000,pid:1,security_context:b"u:r:system_server:s0\0",
        code:NEEDS_CHECKPOINT,objects:&[],parcel:&w.bytes};
    // Initialize stderr separately, as the real service logs registration first.
    eprintln!("inert probe");
    FRESH.store(0,Relaxed);
    assert_eq!(v.answer(&c).0,[0;8]);
    let cost=FRESH.load(Relaxed);
    v.boot.checkpoint=true;
    FRESH.store(0,Relaxed);
    let active=v.answer(&c);
    let active_cost=FRESH.load(Relaxed);
    assert_eq!(active.0,[0,0,0,0,1,0,0,0]);
    assert_eq!(active_cost,1);
    v.boot.checkpoint=false;
    assert_eq!(v.answer(&Call{pid:0,..c}).0,exception(SECURITY));
    assert_eq!(v.answer(&Call{parcel:&[],..c}).0,exception(SECURITY));
    assert_eq!(v.answer(&Call{code:999,..c}).0,exception(UNSUPPORTED));
    assert_eq!(v.answer(&Call{code:0x5f50_4e47,..c}).0.len(),0);
    assert_eq!(v.answer(&Call{code:MONITOR,..c}).0,[0;4]);
    assert_eq!(v.answer(&Call{code:GET_UNLOCKED_USERS,..c}).0,[0;8]);
    let mut user=Writer::default();user.interface(DESCRIPTOR).i32(0);
    let start=Call{code:USER_STARTED,parcel:&user.bytes,..c};
    assert_eq!(v.answer(&start).0,exception(ILLEGAL_STATE));assert!(!v.started);
    v.listener=Some(7);
    assert_eq!(v.answer(&start).0,[0;4]);assert!(v.started);
    assert_eq!(v.answer(&start).0,[0;4]);assert_eq!(*service.0.borrow(),[5,6]);
    assert_eq!(v.answer(&Call{code:RESET,..c}).0,[0;4]);
    assert_eq!(*service.0.borrow(),[5,6,6,10]);assert!(!v.started);
    assert_eq!(v.user_zero_serial,None);
    assert_eq!(cost,1);
}
""")
