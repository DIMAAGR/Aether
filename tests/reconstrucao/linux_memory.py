"""Private in-memory ioctl and receiver probes. No mappings or live guest."""
import re
import unittest

from .selecao import ROOT, function, pilot

LINUX = ROOT / "src/subsystems/linux"


def method(source, name):
    return re.search(r"^    (?:pub\(super\) )?fn " + name + r"\(.*?^    }",
                     source, re.M | re.S)[0].replace("pub(super)", "pub(crate)")


def ashmem():
    source = (LINUX / "ashmem.rs").read_text()
    constants = source[source.index("const DEVICE:"):source.index("/// Where libcutils")]
    state = source[source.index("pub(super) struct Region"):source.index("pub(super) struct View")]
    methods = "\n".join(method(source, name) for name in
                        ("new", "state", "set_name", "set_size", "set_allowed", "pin"))
    body = (constants + state + "impl Region {\n" + methods + "\n}\n" +
            function(source, "pages") + function(source, "ioctl") + function(source, "read_name"))
    return body.replace("pub(super)", "pub(crate)") + r"""
use std::{sync::{Mutex,Arc,LazyLock,atomic::{AtomicUsize,Ordering::Relaxed}},
          alloc::{GlobalAlloc,System,Layout}};
type File = ();
const PAGE_SIZE:usize=16384;
const EINVAL:i64=22;
const EFAULT:i64=14;
#[derive(Debug,PartialEq)]
struct Pending(&'static str);
struct Files;
impl Files {
    fn shared_memory(&self,fd:i32)->Option<Option<Arc<Region>>> {
        match fd { 1=>Some(Some(Arc::clone(&REGION))),2=>Some(None),_=>None }
    }
}
static FILES: Mutex<Files> = Mutex::new(Files);
static REGION: LazyLock<Arc<Region>>=LazyLock::new(||Arc::new(Region::new()));
static ALLOCS:AtomicUsize=AtomicUsize::new(0);
struct Count;
#[global_allocator]
static ALLOCATOR:Count=Count;
// SAFETY: forward layout and pointer to System without allocating in callbacks.
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self,l:Layout)->*mut u8{
        ALLOCS.fetch_add(1,Relaxed); unsafe {System.alloc(l)}
    }
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe {System.dealloc(p,l)}}
}
struct Guest {
    bytes:[u8;256], limit:usize, waits:bool, start:usize,
    calls:[(usize,usize);2], used:usize,
}
static GUEST:Mutex<Guest>=Mutex::new(Guest{
    bytes:[0;256],limit:256,waits:false,start:0,calls:[(0,0);2],used:0
});
fn access(at:usize,len:usize,f:impl FnOnce(&mut [u8]))->Result<bool,Pending>{
    assert!(FILES.try_lock().is_ok());
    assert!(REGION.0.try_lock().is_ok());
    let mut g=GUEST.lock().unwrap();
    let i=g.used; g.used+=1; g.calls[i]=(at,len);
    let from=at-g.start;
    if from+len>g.limit {
        return if g.waits {Err(Pending("control"))} else {Ok(false)};
    }
    f(&mut g.bytes[from..from+len]);
    Ok(true)
}
fn read(at:usize,out:&mut [u8])->Result<bool,Pending>{
    access(at,out.len(),|b|out.copy_from_slice(b))
}
fn write(at:usize,src:&[u8])->Result<bool,Pending>{
    access(at,src.len(),|b|b.copy_from_slice(src))
}
fn prepare(bytes:&[u8],at:usize,limit:usize,waits:bool) {
    let mut g=GUEST.lock().unwrap();
    g.bytes.fill(0xaa); g.bytes[..bytes.len()].copy_from_slice(bytes);
    g.used=0; g.start=at; g.limit=limit; g.waits=waits;
}
fn invoke(request:u32,fd:u64,answer:Result<i64,Pending>,expected:&[(usize,usize)])->usize{
    let at=GUEST.lock().unwrap().start;
    // Initialize Darwin's mutex backing before counting per-call temporaries.
    drop(FILES.lock().unwrap());
    drop(REGION.state());
    ALLOCS.store(0,Relaxed);
    let got=ioctl([fd,request as u64,at as u64,0,0,0]);
    let cost=ALLOCS.load(Relaxed);
    assert_eq!(got,answer);
    let g=GUEST.lock().unwrap();
    assert_eq!(&g.calls[..g.used],expected);
    cost
}
"""


class LinuxMemory(unittest.TestCase):
    def test_set_name(self):
        pilot(ashmem() + r"""
fn main(){
    let _ = LazyLock::force(&REGION);
    let p=PAGE_SIZE;
    prepare(b"\0",p-1,1,false);
    let empty=invoke(SET_NAME,1,Ok(0),&[(p-1,1)]);
    assert!(REGION.state().name.is_empty());
    prepare(&[0xff,0],p-2,2,false);
    invoke(SET_NAME,1,Ok(0),&[(p-2,2)]);
    assert_eq!(REGION.state().name,[0xff]);
    prepare(&[7;255],p-2,255,false);
    let full=invoke(SET_NAME,1,Ok(0),&[(p-2,2),(p,253)]);
    assert_eq!(REGION.state().name,[7;255]);
    prepare(b"ab\0c",p-1,255,false);
    invoke(SET_NAME,1,Ok(0),&[(p-1,1),(p,254)]);
    assert_eq!(REGION.state().name,b"ab");
    for waits in [false,true] {
        prepare(b"xx",p-2,2,waits);
        invoke(SET_NAME,1,if waits {Err(Pending("control"))} else {Ok(-EFAULT)},
               &[(p-2,2),(p,253)]);
    }
    prepare(b"z",usize::MAX,1,false);
    invoke(SET_NAME,1,Ok(-EFAULT),&[(usize::MAX,1)]);
    REGION.state().memory=Some(Arc::new(()));
    prepare(b"x\0",p,0,false);
    invoke(SET_NAME,1,Ok(-EFAULT),&[(p,255)]);
    prepare(b"x\0",p,255,false);
    invoke(SET_NAME,1,Ok(-EINVAL),&[(p,255)]);
    assert_eq!(REGION.state().name,b"ab");
    assert_eq!((empty,full),(0,1));
}
""")

    def test_get_name(self):
        pilot(ashmem() + r"""
fn main(){
    let p=PAGE_SIZE;
    let mut costs=[0;3];
    for (i,name) in [b"".as_slice(),&[0xff,3],&[42;255]].into_iter().enumerate(){
        assert_eq!(REGION.set_name(name),0);
        let wanted=if name.is_empty(){b"dev/ashmem"}else{name};
        let size=wanted.len()+1;
        prepare(&[],p-size,size,false);
        costs[i]=invoke(GET_NAME,1,Ok(0),&[(p-size,size)]);
        {
            let g=GUEST.lock().unwrap();
            assert_eq!(&g.bytes[..size-1],wanted);
            assert_eq!(g.bytes[size-1],0);
            assert!(g.bytes[size..].iter().all(|&b| b==0xaa));
        }
        prepare(&[],p,size-1,false);
        invoke(GET_NAME,1,Ok(-EFAULT),&[(p,size)]);
        assert_eq!(GUEST.lock().unwrap().bytes,[0xaa;256]);
        prepare(&[],p,0,true);
        invoke(GET_NAME,1,Err(Pending("control")),&[(p,size)]);
    }
    prepare(&[],p,0,false);
    invoke(GET_NAME,2,Ok(-ENOTTY),&[]);
    invoke(GET_NAME,3,Ok(-EBADF),&[]);
    assert_eq!(costs,[0;3]);
}
""")

    def test_receiver_lookup(self):
        source = (LINUX / "memory/mod.rs").read_text()
        pilot(r"""
use std::{cell::Cell,fs::File,sync::Arc,ops::Range};
const PAGE_SIZE:usize=16384;
#[derive(PartialEq)]
enum Backing {BinderReceiver,Other}
mod mapping { pub enum ViewSource {File(std::sync::Arc<std::fs::File>),Other} }
struct View{source:mapping::ViewSource,offset:u64}
struct Mapping{range:Range<usize>,backing:Backing,file:Option<View>}
struct Observed(Vec<Mapping>,Cell<usize>);
impl Observed {
    fn iter(&self)->impl Iterator<Item=&Mapping>{
        self.0.iter().inspect(|_|self.1.set(self.1.get()+1))
    }
    fn partition_point(&self,mut f:impl FnMut(&Mapping)->bool)->usize{
        self.0.partition_point(|m|{self.1.set(self.1.get()+1);f(m)})
    }
    fn get(&self,i:usize)->Option<&Mapping>{self.1.set(self.1.get()+1);self.0.get(i)}
}
struct AddressSpace{owned:Observed}
impl AddressSpace {
""" + method(source, "mapping_at") + method(source, "binder_receiver_at") + r"""
}
fn main(){
    use mapping::ViewSource;
    let f=Arc::new(File::open("pilot.rs").unwrap());
    let other=Arc::new(f.try_clone().unwrap());
    let p=PAGE_SIZE;
    let mut s=AddressSpace{owned:Observed((0..4096).map(|i|{
        let start=i*4*p;
        Mapping{range:start..start+2*p,backing:Backing::BinderReceiver,
                file:Some(View{source:ViewSource::File(f.clone()),offset:(i*p) as u64})}
    }).collect(),Cell::new(0))};
    let a=4095*4*p;
    let o=4095*p;
    assert!(s.binder_receiver_at(a+p,&f,o+p));
    let cost=s.owned.1.get();
    for n in 0..2048 {
        let at=(n*119093)% (4096*4*p);
        let offset=(at/(4*p))*p+at%(4*p);
        let linear=s.owned.0.iter().any(|m| m.range.contains(&at)
            && m.range.end-at>=p
            && m.file.as_ref().unwrap().offset as usize+at-m.range.start==offset);
        assert_eq!(s.binder_receiver_at(at,&f,offset),linear);
    }
    for i in [0,1,2050,4095] {
        for delta in [0,1,p-1,p,p+1,2*p-1,2*p,4*p-1] {
            let at=i*4*p+delta;
            let offset=i*p+delta;
            assert_eq!(s.binder_receiver_at(at,&f,offset),delta<=p);
            assert!(!s.binder_receiver_at(at,&f,offset+1));
            assert!(!s.binder_receiver_at(at,&other,offset));
        }
    }
    assert!(!s.binder_receiver_at(usize::MAX,&f,0));
    s.owned.0[4095].file.as_mut().unwrap().offset=u64::MAX;
    assert!(!s.binder_receiver_at(a+1,&f,0));
    s.owned.0[4095].file=Some(View{source:ViewSource::Other,offset:0});
    assert!(!s.binder_receiver_at(a,&f,0));
    s.owned.0[4095].file=None;
    assert!(!s.binder_receiver_at(a,&f,0));
    s.owned.0[4095].file=Some(View{source:ViewSource::File(f.clone()),offset:0});
    s.owned.0[4095].backing=Backing::Other;
    assert!(!s.binder_receiver_at(a,&f,0));
    s.owned.0[4095].backing=Backing::BinderReceiver;
    s.owned.0[4095].range=usize::MAX-p..usize::MAX;
    assert!(s.binder_receiver_at(usize::MAX-p,&f,0));
    assert!(!s.binder_receiver_at(usize::MAX-p+1,&f,1));
    s.owned.0[4095].range=a..a+p;
    s.owned.0.push(Mapping{range:a+p..a+2*p,backing:Backing::BinderReceiver,
        file:Some(View{source:ViewSource::File(f.clone()),offset:p as u64})});
    assert!(!s.binder_receiver_at(a+1,&f,1));
    assert!(s.binder_receiver_at(a+p,&f,p));
    s.owned.0.clear();
    assert!(!s.binder_receiver_at(a,&f,0));
    assert!(cost<=16,"{cost} probes");
}
""")
