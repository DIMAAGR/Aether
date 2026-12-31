"""AET-249. Bionic properties in standalone, process-local fixtures."""
import unittest

from .account_choice import counter, part
from .constant_modules import pilot
from .selecao import ROOT, function
from .wire_text import HARNESS


BASE = ROOT / "src/subsystems/android/properties"
METER = HARNESS.split("const VALUES:")[0].replace("use wire::{Reader, Writer};", "")


def source(stem):
    return (BASE / (stem + ".rs")).read_text()


MODEL = r"""
use std::{io,os::{fd::AsFd,unix::fs::{MetadataExt,FileExt}},sync::atomic::{AtomicU32,Ordering}};
static HEADERS:AtomicUsize=AtomicUsize::new(0);
static READS:AtomicUsize=AtomicUsize::new(0);
static MAPS:AtomicUsize=AtomicUsize::new(0);
static WAKES:AtomicUsize=AtomicUsize::new(0);

struct SharedWake;
impl SharedWake{
    fn load()->io::Result<Self>{Ok(Self)}
    unsafe fn call(&self,_:usize)->io::Result<bool>{
        if WAKES.fetch_add(1,Relaxed)==0 {Err(io::ErrorKind::Other.into())}else{Ok(true)}
    }
}

pub struct File(std::fs::File,AtomicUsize,AtomicUsize);
impl File{
    fn new(name:&str,bytes:&[u8])->Self{
        std::fs::write(name,bytes).unwrap();
        Self(std::fs::File::options().read(true).write(true).open(name).unwrap(),
            AtomicUsize::new(0),AtomicUsize::new(0))
    }
    fn metadata(&self)->io::Result<std::fs::Metadata>{
        self.1.fetch_add(1,Relaxed);self.0.metadata()
    }
    fn as_fd(&self)->std::os::fd::BorrowedFd<'_>{self.0.as_fd()}
    fn read_exact_at(&self,buf:&mut [u8],offset:u64)->io::Result<()>{
        READS.fetch_add(buf.len(),Relaxed);
        if offset!=0 {
            match self.2.swap(0,Relaxed){
                1=>self.0.write_all_at(b"z",offset+4)?,
                2=>self.0.set_len(offset+4)?,
                3=>self.0.write_all_at(&[2],offset)?,
                _=>{}
            }
        }
        self.0.read_exact_at(buf,offset)
    }
}

mod platforms{
    pub mod memory{
        use std::io;
        pub enum Protection{ReadWrite}
        pub mod file{
            use super::*;
            pub fn lock_exclusive(_:std::os::fd::BorrowedFd)->io::Result<()>{Ok(())}
            pub unsafe fn map(_:std::os::fd::BorrowedFd,_:Option<usize>,n:usize,_:usize,_:bool,p:Protection)
                ->io::Result<usize>{
                // SAFETY: all simulated areas are aligned and live to thread exit.
                unsafe{super::anonymous::map(None,n,p)}
            }
        }
        pub mod anonymous{
            use super::*;
            use std::cell::RefCell;
            thread_local!{static PAGES:RefCell<Vec<Box<[u32]>>>=RefCell::new(Vec::new());}
            pub unsafe fn map(_:Option<usize>,n:usize,_:Protection)->io::Result<usize>{
                crate::MAPS.fetch_add(1,crate::Relaxed);
                let mut v=vec![0u32;n/4].into_boxed_slice();
                let ptr=v.as_mut_ptr() as usize;
                PAGES.with(|p|p.borrow_mut().push(v));Ok(ptr)
            }
            pub unsafe fn unmap(_:usize,_:usize)->io::Result<()>{Ok(())}
        }
    }
}
use platforms::memory;
fn patch(b:&mut [u8],at:usize,val:u32){b[at..at+4].copy_from_slice(&val.to_le_bytes());}
fn empty()->Vec<u8>{
    let mut bytes=vec![0;AREA_SIZE];patch(&mut bytes,0,112);
    patch(&mut bytes,8,0x504f5250);patch(&mut bytes,12,0xfc6ed0ab);bytes
}
fn page(bytes:&[u8])->Area{
    assert_eq!(bytes.len(),AREA_SIZE);
    // SAFETY: the fixture holds each allocation on this thread until exit.
    // The source has exactly AREA_SIZE bytes and cannot alias the new allocation.
    unsafe{
        let p=memory::anonymous::map(None,AREA_SIZE,memory::Protection::ReadWrite).unwrap();
        std::ptr::copy_nonoverlapping(bytes.as_ptr(),p as *mut u8,AREA_SIZE);
        Area(p)
    }
}
"""


def area(case):
    owner = part(source("mod"), "const AREA_SIZE:", "\n#[cfg(test)]\nmod tests")
    owner = counter(owner, "fn data(bytes: &[u8]) -> Option<&[u8]> {", "HEADERS")
    add = source("area_add").split("\n#[cfg(test)]\nmod tests")[0]
    add = add.replace('#[cfg(any(test, feature = "keystore"))]', "")
    reader = part(source("reader"), "fn value(", "\n#[cfg(test)]")
    reader = reader.replace("fn read_value(", "pub(super) fn read_value(")
    pilot(METER + MODEL + "use crate::core::constants::units::KIB;\n"
          + owner + "mod area_add{\n" + add + "}\n"
          + "mod reader{use super::*;\n" + reader.replace("fn value(", "pub(super) fn value(") + "}\n" + case)


class PropertiesArea(unittest.TestCase):
    def test_mapping(self):
        area(r"""
fn main(){
    let mut bad=empty();patch(&mut bad,0,116);
    assert!(Publisher::open(File::new("bad",&bad)).is_err());
    READS.store(0,Relaxed);
    let p=Publisher::open(File::new("serial",&empty())).unwrap();
    let n=READS.load(Relaxed);
    let context=File::new("context",&empty());
    let local=p.map_context(&context).unwrap();
    let count=context.1.load(Relaxed);
    let maps=MAPS.load(Relaxed);
    assert!(p.map_context(&p.writer_lock).is_err());
    let changed=File::new("changed",&empty());drop(p.map_context(&changed).unwrap());
    changed.0.set_len((AREA_SIZE-1) as u64).unwrap();
    assert!(p.map_context(&changed).is_err());
    assert_eq!(MAPS.load(Relaxed),maps+1);
    drop(local);
    let a=page(&empty());a.add(&a.snapshot(),"test","old").unwrap();
    let offset=find_property(&a.snapshot(),"test").unwrap();
    assert!(p.update(&a,offset,"longer").is_err());
    let b=a.snapshot();
    assert_eq!(&b[DIRTY_BACKUP..DIRTY_BACKUP+4],b"old\0");
    assert_eq!(&b[offset+4..offset+11],b"longer\0");
    assert_eq!(word(&b,offset),Some((6<<24)+2));
    assert_eq!(p.global.serial(GLOBAL_SERIAL).load(Ordering::Acquire),1);
    assert_eq!(WAKES.load(Relaxed),2);
    assert!(p.update(&a,offset,"bad\0value").is_err());assert_eq!(a.snapshot(),b);
    println!("serial bytes={n} context metadata={count}");
    assert_eq!((n,count),(240,1));
}
""")

    def test_reader(self):
        area(r"""
fn main(){
    let a=page(&empty());a.add(&a.snapshot(),"a","old").unwrap();
    let mut bytes=a.snapshot();let record=find_property(&bytes,"a").unwrap();
    let f=File::new("area",&bytes);
    HEADERS.store(0,Relaxed);READS.store(0,Relaxed);
    assert_eq!(reader::value(&f,"a"),Some(Some("old".into())));
    let calls=HEADERS.load(Relaxed);
    assert_eq!(READS.load(Relaxed),AREA_SIZE+96);
    assert_eq!(reader::value(&f,"missing"),Some(None));
    for action in 1..=3{
        let f=File::new("area",&bytes);f.2.store(action,Relaxed);
        assert_eq!(reader::value(&f,"a"),None);
    }
    bytes[record]|=1;assert_eq!(reader::value(&File::new("dirty",&bytes),"a"),None);
    bytes[8]=0;assert_eq!(reader::value(&File::new("bad",&bytes),"a"),None);
    assert_eq!(calls,1);
}
""")

    def test_insert(self):
        area(r"""
fn main(){
    let base=empty();let a=page(&base);
    let name=format!("ro.{}",vec!["xy";48].join("."));let v="q".repeat(112);
    let (done,(alloc,grow))=measured(||a.add(&base,&name,&v));done.unwrap();
    let b=a.snapshot();let at=find_property(&b,&name).unwrap();
    assert_eq!(at,128+112+49*24);
    assert_eq!(word(&b,128+16),Some(112));
    assert_eq!(word(&b,128+112+16),Some(136));
    assert_eq!(word(&b,at).unwrap()&(1<<16),1<<16);
    let start=at+word(&b,at+60).unwrap() as usize;
    assert_eq!(&b[start..start+112],v.as_bytes());assert_eq!(b[start+112],0);
    assert!(a.add(&b,&name,"x").is_err());assert!(a.add(&b,"bad",&v).is_err());
    assert_eq!(a.snapshot(),b);
    a.add(&b,"ro","s").unwrap();
    let c=a.snapshot();assert!(find_property(&c,"ro").is_some());assert_eq!(find_property(&c,&name),Some(at));
    let mut full=empty();patch(&mut full,0,(AREA_SIZE-HEADER_SIZE) as u32);
    let f=page(&full);assert_eq!(f.add(&full,"y","z").unwrap_err().kind(),io::ErrorKind::StorageFull);
    assert_eq!(f.snapshot(),full);
    println!("stage alloc={alloc} grow={grow}");assert!(alloc<=2 && grow<=2);
}
""")

    def test_snapshot(self):
        area(r"""
fn main(){
    let mut base=empty();base[AREA_SIZE-1]=0x55;
    let name="persist.sys.timezone";let a=page(&base);
    a.add(&base,name,"America/Bahia").unwrap();
    let expected=a.snapshot();let r=find_property(&expected,name).unwrap();
    MAPS.store(0,Relaxed);
    let first=area_add::with_property(&base,name,"America/Bahia").unwrap();
    assert_eq!(first,expected);
    let next=area_add::with_property(&first,name,"UTC").unwrap();
    let mut patched=expected.clone();patch(&mut patched,r,3<<24);patched[r+4..r+96].fill(0);
    patched[r+4..r+7].copy_from_slice(b"UTC");
    assert_eq!(next,patched);assert_eq!(first,expected);assert_eq!(base[AREA_SIZE-1],0x55);
    assert!(area_add::with_property(&first,name,&"0".repeat(92)).is_err());
    assert!(area_add::with_property(&first[1..],name,"bo").is_err());
    assert_eq!(MAPS.load(Relaxed),0);
}
""")

    def test_persistent(self):
        blob = source("persistent")
        note = function((BASE.parent / "binder/refusal.rs").read_text(), "note")
        pilot(METER + "use std::fmt; use crate::core::constants::units::MIB;\n"
              + note + "\n" + part(blob, "use std::{", "    pub(super) fn open(")
              .replace("pub(super)", "pub") + part(blob, "    pub(super) fn boot_records", "\n#[cfg(test)]")
              .replace("pub(super)", "pub") + r"""
fn main(){
    let mut rows=vec![];
    for i in 0..128{rows.push((format!("persist.a{i:03}"),"v".repeat(129)));}
    let state=Persistent{root:".".into(),records:rows,_lock:File::open("pilot.rs").unwrap()};
    let (result,(alloc,grow))=measured(||state.save(&state.records));
    result.unwrap();
    let bytes=fs::read(FILE).unwrap();assert_eq!(decode(&bytes).unwrap(),state.records);
    assert!(decode(&bytes[..bytes.len()-1]).is_none());
    // Each inner entry has 14 bytes of key and 132 bytes of value.
    assert_eq!(&bytes[..5],&[10,146,1,10,12]);assert_eq!(bytes.len(),128*149);
    fs::write(TEMP,b"sentinel").unwrap();
    assert!(state.save(&[]).is_err());assert_eq!(fs::read(TEMP).unwrap(),b"sentinel");
    assert_eq!(fs::read(FILE).unwrap(),bytes);
    let mut duplicate=state;
    duplicate.records=[("persist.a","first"),("next_boot.persist.a","replacement"),
        ("persist.a","second"),("next_boot.persist.b","x"),("next_boot.persist.b","y")]
        .map(|(a,b)|(a.to_owned(),b.to_owned())).to_vec();
    assert_eq!(duplicate.boot_records().collect::<Vec<_>>(),[("persist.a","replacement"),
        ("persist.a","replacement"),("persist.b","x"),("persist.b","y")]);
    println!("save alloc={alloc} grow={grow}");assert!(alloc<16 && grow<30);
}
""")

    def test_ready(self):
        ready = source("readiness")
        pilot(METER + part(ready, "use std::{", "pub(crate) enum SessionProduct")
              + part(ready, "fn number(", "// Only reviewed") + r"""
fn request(name:&[u8],val:&[u8])->Vec<u8>{
    let mut request=SETPROP2.to_le_bytes().to_vec();
    for field in [name,val]{request.extend((field.len() as u32).to_le_bytes());request.extend(field);}
    request
}
fn run(msg:&[u8],error:Option<io::ErrorKind>,expected:Option<u32>,called:bool)->usize{
    let(mut client,server)=UnixStream::pair().unwrap();client.write_all(msg).unwrap();
    client.shutdown(std::net::Shutdown::Write).unwrap();
    let mut did=false;
    let (res,(alloc,_))=measured(||serve_readiness(server,||{
        did=true;match error{None=>Ok(()),Some(e)=>Err(e.into())}
    }));
    assert_eq!(did,called);
    if let Some(status)=expected{
        res.unwrap();let mut reply=[0;4];client.read_exact(&mut reply).unwrap();
        assert_eq!(u32::from_le_bytes(reply),status);
    }else{assert!(res.is_err());}
    alloc
}
fn main(){
    let msg=request(NAME.as_bytes(),b"true");
    let alloc=run(&msg,None,Some(0),true);
    run(&msg,Some(PermissionDenied),Some(ERROR_PERMISSION_DENIED),true);
    run(&msg,Some(io::ErrorKind::Other),Some(ERROR_SET_FAILED),true);
    run(&request(NAME.as_bytes(),b"false"),None,Some(ERROR_PERMISSION_DENIED),false);
    run(&request(b"unrelated",b"true"),None,Some(ERROR_PERMISSION_DENIED),false);
    run(&request(&[0;129],b"true"),None,None,false);
    run(&request(NAME.as_bytes(),&[0;92]),None,None,false);
    run(&msg[..msg.len()-1],None,None,false);
    run(&0u32.to_le_bytes(),None,Some(ERROR_INVALID_CMD),false);
    assert_eq!(alloc,0);
}
""")
