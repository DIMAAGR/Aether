"""Bounded copies and policy probes with inert tables, never real IPC."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot

LINUX = ROOT / "src/subsystems/linux"

GUARDS = FRESH_COUNTER + r"""
use std::sync::{Mutex,LockResult,MutexGuard};
#[derive(Debug,PartialEq)] struct Pending(&'static str);
const EFAULT:i64=14;
const EACCES:i64=13;
const EINVAL:i64=22;
const PAGE_SIZE:usize=16384;
struct Guard<T>(Mutex<T>,AtomicUsize);
impl<T> Guard<T> {
    const fn new(item:T)->Self { Self(Mutex::new(item),AtomicUsize::new(0)) }
    fn lock(&self)->LockResult<MutexGuard<'_,T>>{
        self.1.fetch_add(1,Relaxed);
        self.0.lock()
    }
}
struct Memory;
static SPACE:Guard<Memory>=Guard::new(Memory);
static INPUT:Mutex<[u8;4096]>=Mutex::new([0;4096]);
static BASE:AtomicUsize=AtomicUsize::new(0);
static FAULT:AtomicUsize=AtomicUsize::new(0);
static CHECK:AtomicUsize=AtomicUsize::new(0);
static COPY:AtomicUsize=AtomicUsize::new(0);
fn setup(base:usize,input:&[u8],fault:usize) {
    // Initialize Darwin mutex storage outside the per-call measurement.
    drop(SPACE.0.lock().unwrap());
    let mut data=INPUT.lock().unwrap();
    data.fill(0);
    data[..input.len()].copy_from_slice(input);
    BASE.store(base,Relaxed);
    FAULT.store(fault,Relaxed);
    SPACE.1.store(0,Relaxed);
    CHECK.store(0,Relaxed);
    COPY.store(0,Relaxed);
    FRESH.store(0,Relaxed);
}
impl Memory {
    fn accessible(&self,at:usize,len:usize,write:bool)->Result<bool,Pending>{
        assert!(!write && at%PAGE_SIZE+len<=PAGE_SIZE);
        assert!(SPACE.0.try_lock().is_err());
        let n=CHECK.fetch_add(1,Relaxed);
        match FAULT.load(Relaxed) {
            1=>Ok(false), 3=>Err(Pending("denied")), 4=>Ok(n==0), _=>Ok(true)
        }
    }
}
mod copy{
    use super::*;
    pub fn read(at:usize,out:&mut[u8])->bool{
        let n=COPY.fetch_add(1,Relaxed);
        assert_eq!(CHECK.load(Relaxed),n+1);
        assert!(SPACE.0.try_lock().is_err());
        if FAULT.load(Relaxed)==2 {return false;}
        let offset=at-BASE.load(Relaxed);
        out.copy_from_slice(&INPUT.lock().unwrap()[offset..offset+out.len()]);
        true
    }
}
"""


class FileEntry(unittest.TestCase):
    def test_path_pages(self):
        code = function((LINUX / "file_syscalls/mod.rs").read_text(), "with_path")
        pilot(GUARDS + r"""
struct Table;
static FILES:Guard<Table>=Guard::new(Table);
impl Table {
    fn directory_child(&self,dir:i32,name:&[u8])->Result<Result<Vec<u8>,i64>,Pending>{
        assert!(SPACE.0.try_lock().is_ok());
        assert_eq!(name,b"a/b");
        if dir==7 {Ok(Ok(b"/child".to_vec()))} else {Ok(Err(-9))}
    }
}
mod entry {
    use super::*;
""" + code + r"""
}
use entry::with_path;
fn main(){
    drop(FILES.0.lock().unwrap());
    let mut heap=0;
    for (at,source,reads) in [
        (100,&b""[..],1),(PAGE_SIZE-1,b"",1),(PAGE_SIZE-3,b"/x",1),
        (PAGE_SIZE-3,b"/x/",2),(PAGE_SIZE-3,b"/x///\xff//",2),
        (PAGE_SIZE-1,b"////////a",2),(0,&[b'a';4095],1),(1,&[b'/';4095],1)
    ]{
        let mut want=source.to_vec();
        want.dedup_by(|a,b|*a==b'/' && *b==b'/');
        setup(at,source,0);
        assert_eq!(with_path(at,-100,|got|{
            assert!(SPACE.0.try_lock().is_ok() && FILES.0.try_lock().is_ok());
            assert_eq!(got,want);
            Ok(17)
        }),Ok(17));
        heap+=FRESH.swap(0,Relaxed);
        assert_eq!((CHECK.load(Relaxed),COPY.load(Relaxed)),(reads,reads));
    }
    setup(12,&[b'x';4096],0);
    assert_eq!(with_path(12,-100,|_|panic!()),Ok(-36));
    for (at,fault,expected) in [(10,1,Ok(-14)),(10,2,Ok(-14)),(10,3,Err(Pending("denied"))),
            (PAGE_SIZE-1,4,Ok(-14)),(usize::MAX,0,Ok(-14))]{
        setup(at,b"a",fault);
        assert_eq!(with_path(at,-100,|_|panic!()),expected);
    }
    setup(0,b"a//b",0);
    assert_eq!(with_path(0,7,|got|{
        assert!(FILES.0.try_lock().is_ok());assert_eq!(got,b"/child");Ok(19)
    }),Ok(19));
    setup(0,b"a//b",0);
    assert_eq!(with_path(0,9,|_|panic!()),Ok(-9));
    setup(0,b"/x",0);
    assert_eq!(with_path(0,9,|_|Err(Pending("delegate"))),Err(Pending("delegate")));
    println!("path_allocations={heap}");
    assert_eq!(heap,0);
}
""")

    def test_label_buffer(self):
        source = (LINUX / "creation_label.rs").read_text()
        code = source[source.index("const PROCESS_CLASS"):source.index("pub(super) fn try_write")]
        pilot(GUARDS + r"""
mod threads {pub fn tid()->Result<i64,super::Pending>{Ok(7)}}
mod entry{
use super::*;
use std::{cell::RefCell,io::ErrorKind};
pub struct Domain(pub usize);
pub static ASKS:AtomicUsize=AtomicUsize::new(0);
impl Domain{
    fn security_context(&self)->&str{"own"}
    fn permits(&self,tid:i64,target:&str,class:u16,bits:u32)->std::io::Result<bool>{
        assert!(SPACE.0.try_lock().is_ok());
        assert_eq!(tid,7);
        let n=ASKS.fetch_add(1,Relaxed);
        if n==0 {assert_eq!((class,bits,target),(2,1<<18,"own"));}
        else {assert_eq!((class,bits),(6,8));}
        match (self.0,n){
            (1,0)|(2,1)=>Ok(false),
            (3,1)=>Err(ErrorKind::InvalidInput.into()),
            (4,0)=>Err(ErrorKind::PermissionDenied.into()),
            (5,0)=>Err(ErrorKind::BrokenPipe.into()),
            _=>Ok(true)
        }
    }
}
""" + code + function(source,"write").replace("fn write(", "pub fn write(") + function(source,"requested") + r"""
}
fn main(){
    use entry::*;
    let mut work=0;
    for (data,policy,owner,fault,result,asked) in [
        (&b"x"[..],0,8,0,-13,0),(&[b'x';257],0,7,0,-22,0),(b"a",0,7,1,-14,0),
        (b"a",0,7,2,-14,0),(b"x",1,7,0,-13,1),(b"a b",0,7,0,-22,1),
        (b"x",3,7,0,-22,2),(b"x",4,7,0,-13,1),(b"x",5,7,0,-5,1),
        (b"",0,7,0,0,1),(b"\n",0,7,0,1,1),(b"\0x",0,7,0,2,1),
        (b"x\0y",2,7,0,3,2),(b"x\n",0,7,0,2,2),(&[b'x';256],0,7,0,256,2)
    ] {
        set(Some("old".into()));
        setup(0,data,fault);
        assert_eq!(write(&Domain(policy),owner,0,data.len() as u64),Ok(result));
        let allocated=FRESH.swap(0,Relaxed);
        assert_eq!(ASKS.swap(0,Relaxed),asked);
        let label=current();
        if result<0 {assert_eq!(label.as_deref(),Some("old"));}
        else if asked==1 {assert_eq!(label,None);}
        else {assert_eq!(label.unwrap(),"x".repeat(if result==256{256}else{1}));}
        work+=allocated;
    }
    println!("label_allocations={work}");
    // Three valid labels and one known only after checking the target class.
    assert_eq!(work,4);
}
""")

    def test_binder_empty(self):
        code = function((LINUX / "binder/mod.rs").read_text(), "read_bytes")
        pilot(GUARDS + code + r"""
fn main(){
    setup(usize::MAX,&[],3);
    assert_eq!(read_bytes(usize::MAX,&mut[]),Ok(true));
    let locks=SPACE.1.load(Relaxed);
    assert_eq!((CHECK.load(Relaxed),COPY.load(Relaxed)),(0,0));
    for (fault,expected,copies) in [(0,Ok(true),1),(1,Ok(false),0),(2,Ok(false),1),
                                    (3,Err(Pending("denied")),0)]{
        setup(12,b"abc",fault);
        let mut buf=[0;3];
        assert_eq!(read_bytes(12,&mut buf),expected);
        assert_eq!(SPACE.1.load(Relaxed),1);
        assert_eq!(CHECK.load(Relaxed),1);
        assert_eq!(COPY.load(Relaxed),copies);
        if fault==0 {assert_eq!(&buf,b"abc");}
    }
    println!("empty_locks={locks}");assert_eq!(locks,0);
}
""")

    def test_access_route(self):
        code = function((LINUX / "file_syscalls/mod.rs").read_text(), "faccessat")
        pilot(GUARDS + r"""
struct Table{system_mode:Option<u32>,private_mode:Option<u32>}
static FILES:Guard<Table>=Guard::new(Table{system_mode:Some(4),private_mode:Some(0o200)});
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
static DEVICES:AtomicUsize=AtomicUsize::new(0);
struct Resolved<'a>(&'a[u8]);
impl<'a> Resolved<'a> {fn as_ref(&self)->&'a[u8]{self.0}}
impl Table {
    fn admits_binder_path(&self,n:&[u8])->bool{n==b"B"}
    fn data_lookup<'a>(&self,n:&'a[u8])->Resolved<'a>{
        assert_ne!(n,b"B");Resolved(if n==b"A"{b"S"}else{n})
    }
    fn volume_access(&self,n:&[u8],_:u32)->Result<Option<i64>,Pending>{
        match n { b"V"=>Ok(Some(-5)),b"E"=>Err(Pending("volume")),_=>Ok(None) }
    }
    fn by_path(&self,n:&[u8])->Option<&Self>{
        LOOKUPS.fetch_add(1,Relaxed);
        match n { b"S"=>Some(self),b"P"=>Some(&Table{system_mode:None,private_mode:Some(0o200)}),
                  b"E"|b"V"=>panic!(),_=>None }
    }
    fn has_path(&self,n:&[u8])->bool{n==b"F"}
}
#[derive(PartialEq)] enum CharacterDevice{Null,Entropy}
impl CharacterDevice{
    fn at(n:&[u8])->Option<Self>{
        DEVICES.fetch_add(1,Relaxed);
        match n {b"N"=>Some(Self::Null),b"U"=>Some(Self::Entropy),_=>None}
    }
}
mod procfs {
    pub struct Node;
    impl Node {pub fn at(n:&[u8],_:&super::Table)->Option<Self>{(n==b"R").then_some(Node)}}
}
fn with_path(at:usize,dir:i32,use_path:impl FnOnce(&[u8])->Result<i64,Pending>)->Result<i64,Pending>{
    assert_eq!(dir,7);
    assert!(FILES.0.try_lock().is_ok());
    use_path(&[at as u8])
}
mod entry{use super::*;
""" + code + r"""
}
fn main(){
    let run=|name:u8,mode|entry::faccessat([7,name as u64,mode,0,0,0]);
    assert_eq!(run(b'S',8),Ok(-22));assert_eq!(FILES.1.load(Relaxed),0);
    let mut work=(0,0,0);
    for (n,m,expected) in [(b'B',2,0),(b'B',1,-13),(b'V',4,-5),(b'S',4,0),(b'A',2,-13),
        (b'P',2,0),(b'P',4,-13),(b'N',2,0),(b'N',1,-13),(b'U',4,0),(b'R',2,-13),
        (b'F',4,0),(b'X',0,-2)] {
        assert_eq!(run(n,m),Ok(expected));
        work.0+=FILES.1.swap(0,Relaxed);
        work.1+=LOOKUPS.swap(0,Relaxed);
        work.2+=DEVICES.swap(0,Relaxed);
    }
    assert_eq!(run(b'E',0),Err(Pending("volume")));
    println!("locks,paths,devices={work:?}");assert_eq!(work,(13,10,6));
}
""")
