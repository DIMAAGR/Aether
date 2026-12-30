"""Isolate volume policy, guest namespace and descriptor ownership. No mounted image."""
import re
import unittest
from textwrap import dedent

from .selecao import ROOT, function, pilot

BASE = ROOT / "src/subsystems/linux/descriptors"


def method(source, name):
    match = re.search(r"^    (?:pub\([^)]*\) )?fn " + name + r"\b.*?^    }", source, re.M | re.S)
    if not match:
        raise AssertionError(name)
    return re.sub(r"pub\([^)]*\) ", "", dedent(match.group()))


METER = r"""
use std::{alloc::{System,GlobalAlloc,Layout},sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static ALLOCS: AtomicUsize=AtomicUsize::new(0);
struct Meter;
// SAFETY: the layout and address are forwarded unchanged to System.
// The increment cannot allocate or reenter this allocator.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self,l:Layout)->*mut u8 {
        ALLOCS.fetch_add(1,Relaxed);
        unsafe {System.alloc(l)}
    }
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe {System.dealloc(p,l)}}
}
#[global_allocator] static M:Meter=Meter;
"""


class LinuxVolume(unittest.TestCase):
    def test_policy_hits(self):
        v = (BASE / "volume/mod.rs").read_text()
        vectors = next(l for l in v.splitlines() if l.startswith("    vectors: RefCell<"))
        pilot(METER + r"""
use std::{cell::RefCell,collections::BTreeMap,io};
mod linux {pub fn trace_enabled()->bool{false}}
const APK_DATA:&str="apk";
const EACCES:i64=-13; const EIO:i64=-5;
type Outcome<T>=Result<T,i64>;
static CALLS:AtomicUsize=AtomicUsize::new(0);
""" + v[v.index("const FILE:"):v.index("const SETGID:")] + r"""
struct Volume {
    policy:Box<dyn Fn(&str,u16)->io::Result<u32>>,
    apk_reader:bool,
""" + vectors + "\n}\nimpl Volume {\n" + method(v, "require") + r"""
}
fn volume(allow:u32)->Volume {
    Volume{vectors:RefCell::default(),apk_reader:false,policy:Box::new(move |label,class|{
        CALLS.fetch_add(1,Relaxed);
        if label=="fault" {return Err(io::ErrorKind::InvalidData.into())}
        Ok(if class==DIRECTORY {SEARCH} else {allow})
    })}
}
fn main(){
    let mut v=volume(READ);
    assert_eq!(v.require("one",FILE,READ),Ok(()));
    ALLOCS.store(0,Relaxed);
    for _ in 0..10 {
        assert_eq!(v.require("one",FILE,READ),Ok(()));
        assert_eq!(v.require("one",FILE,WRITE),Err(EACCES));
    }
    let cost=ALLOCS.swap(0,Relaxed);
    assert_eq!(CALLS.load(Relaxed),1);
    assert_eq!(v.require("one",DIRECTORY,READ),Err(EACCES));
    assert_eq!(v.require("one",DIRECTORY,SEARCH),Ok(()));
    assert_eq!(v.require("two",FILE,READ),Ok(()));
    let other=volume(0);
    assert_eq!(other.require("one",FILE,READ),Err(EACCES));
    assert_eq!(other.require("one",FILE,READ),Err(EACCES));
    for _ in 0..2 {assert_eq!(v.require("fault",FILE,READ),Err(EIO));}
    assert_eq!(CALLS.load(Relaxed),6);
    v.apk_reader=true;
    assert_eq!(v.require("one",FILE,READ),Err(EACCES));
    assert_eq!(v.require(APK_DATA,FILE,WRITE),Err(EACCES));
    assert_eq!(CALLS.load(Relaxed),6);
    assert_eq!(v.require(APK_DATA,FILE,READ),Ok(()));
    assert_eq!(cost,0);
    v.apk_reader=false;
    for _ in 0..2 {assert_eq!(v.require("one",99,READ),Ok(()));}
    assert_eq!(CALLS.load(Relaxed),9);
}
""")

    def test_plain_path(self):
        src = (BASE / "unowned.rs").read_text()
        absolute = function((BASE / "exports.rs").read_text(), "absolute")
        plain = function(src, "plain").replace("super::super::runtime", "runtime")
        pilot(METER + r"""
mod exports {
""" + absolute + r"""
}
mod runtime {
    pub fn child_of_cwd(s:&[u8])->Option<Vec<u8>> {
        (!matches!(s,b"."|b".."|b"missing")).then(||[b"/app/".as_slice(),s].concat())
    }
}
mod scope {
use super::{exports,runtime};
use std::borrow::Cow;
""" + plain + r"""
pub fn check(){
    for p in [b"".as_slice(),b"missing/name",b"./x",b"../x"] {assert!(plain(p).is_none());}
    for (p,want) in [
        (b"//a///b/./c/../".as_slice(),b"/a/b".as_slice()),
        (b"/../..",b"/"),(b"a/b/../c",b"/app/a/c"),(b"/x/../\xff",b"/\xff")
    ]{assert_eq!(plain(p).as_deref(),Some(want));}
    super::ALLOCS.store(0,super::Relaxed);
    for p in [b"/a/\xff".as_slice(),b"/",b"/data/no"] {
        assert_eq!(plain(p).as_deref(),Some(p));
    }
    assert_eq!(super::ALLOCS.load(super::Relaxed),0);
}
}
fn main(){scope::check()}
""")

    def test_descendant_range(self):
        src = (BASE / "unowned.rs").read_text()
        exports = (BASE / "exports.rs").read_text()
        private = (BASE / "private_directory/mappings.rs").read_text().replace("super::super::", "super::")
        remove = method(private, "private_remove")
        guard = remove[remove.index("if path.starts_with"):remove.index("let (parent, name)")]
        methods = (method(src, "unowned_entry") + method(exports, "has_path")
                   + method(exports, "by_path") + (method(exports, "has_descendant")
                   if "fn has_descendant(" in exports else ""))
        # Count candidates, not B-tree internal comparisons. The same iterator
        # hooks observe both the pre-change scan and bounded range lookup.
        methods += "fn missing(&self,path:&[u8])->Result<i64,()>{"+guard+"Ok(0)}"
        methods = methods.replace(".keys()", ".keys().inspect(visit)")
        methods = methods.replace(".next()", ".inspect(visit).next()")
        pilot(r"""
use std::{collections::BTreeMap,sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static VISITS:AtomicUsize=AtomicUsize::new(0);
fn visit<T>(_:&T){VISITS.fetch_add(1,Relaxed);}
struct CharacterDevice;
impl CharacterDevice {fn at(_:&[u8])->Option<()>{None}}
struct FileResource {file:std::fs::File}
struct Descriptors {
    exports:BTreeMap<Vec<u8>,FileResource>, aliases:BTreeMap<Vec<u8>,Vec<u8>>, volume:bool
}
#[derive(PartialEq,Eq,Debug)] enum Entry {Directory,File}
mod exports {
""" + function(exports, "absolute") + r"""
}
""" + src[src.index("const DIRECTORIES"):src.index("/// The first component")] + r"""
mod scope {
use super::*;
impl Descriptors {
    fn has_data_volume(&self)->bool{self.volume}
""" + methods + r"""
}
pub fn check(){
    let mut d=Descriptors{exports:BTreeMap::new(),aliases:BTreeMap::new(),volume:true};
    let file=|| FileResource{file:std::fs::File::open("pilot.rs").unwrap()};
    for i in 0..2048 {d.aliases.insert(format!("/a/{i}").into_bytes(),vec![]);}
    for path in [b"/metadata-".as_slice(),b"/metadata!",b"/metadata0",b"/metadatabase/a"] {
        d.exports.insert(path.to_vec(),file());
    }
    VISITS.store(0,Relaxed);
    assert_eq!(d.unowned_entry(b"/metadata"),Some(Entry::Directory));
    assert_eq!(d.unowned_entry(b"/meta"),None);
    assert_eq!(d.missing(b"/metadata/test"),Ok(-2));
    let visited=VISITS.swap(0,Relaxed);
    d.volume=false;assert_eq!(d.missing(b"/metadata/test"),Ok(0));
    d.volume=true;assert_eq!(d.missing(b"/metadata/../test"),Ok(0));
    d.aliases.insert(b"/metadata/\xff".to_vec(),vec![]);
    assert_eq!(d.missing(b"/metadata/test"),Ok(0));
    d.aliases.clear();
    d.exports.insert(b"/metadata".to_vec(),file());
    assert_eq!(d.missing(b"/metadata/test"),Ok(0));
    d.aliases.insert(b"/t/\xff".to_vec(),vec![]);
    assert_eq!(d.unowned_entry(b"/t"),Some(Entry::Directory));
    d.exports.insert(b"/t".to_vec(),file());
    assert_eq!(d.unowned_entry(b"/t"),Some(Entry::File));
    d.exports.insert(b"/t-/x".to_vec(),file());
    assert_eq!(d.unowned_entry(b"/t-"),Some(Entry::Directory));
    assert!(visited<=4,"{visited} candidates");
}
}
fn main(){scope::check()}
""")

    def test_export_metadata(self):
        src = (BASE / "exports.rs").read_text()
        methods = "".join(method(src, n) for n in
                          ("has_path", "publish", "publish_metadata", "publish_system")
                          if f"fn {n}(" in src)
        pilot(r"""
use std::{sync::{Arc,atomic::{AtomicUsize,Ordering::Relaxed}},collections::BTreeMap,io};
static STATS:AtomicUsize=AtomicUsize::new(0);
static CHECKS:AtomicUsize=AtomicUsize::new(0);
struct File(u8,bool);
struct Metadata(u8);
impl File {
    fn metadata(&self)->io::Result<Metadata>{
        STATS.fetch_add(1,Relaxed);
        Ok(Metadata(self.0))
    }
}
impl Metadata {fn is_dir(&self)->bool{self.0==2} fn is_file(&self)->bool{self.0==1}}
mod platforms {pub mod unix_rights {
    use super::super::*;
    pub fn read_only_regular(f:&File)->io::Result<bool>{
        CHECKS.fetch_add(1,Relaxed);
        Ok(f.1 && f.metadata()?.is_file())
    }
}}
struct Domain;
impl Domain {
    fn is_system_server(&self)->bool{false}
    fn require_initial_access(&self,_:&str,_:u16,_:u32)->io::Result<()>{unreachable!()}
}
struct FileResource {
    file:Arc<File>,owner:Option<(u32,u32)>,observed_inode:Option<()>,
    system_mode:Option<u32>,private_mode:Option<u32>,sealed:Option<()>,
    transferable:bool,volume:Option<()>
}
#[derive(Default)]struct Descriptors{
    exports:BTreeMap<Vec<u8>,FileResource>,aliases:BTreeMap<Vec<u8>,Vec<u8>>
}
mod scope {
use super::*;
""" + function(src,"absolute") + r"""
impl Descriptors {
    fn binder_domain(&self)->Option<Domain>{None}
""" + methods + r"""
}
pub fn check(){
    let mut d=Descriptors::default();
    let publish=|d:&mut Descriptors,path:&[u8],kind,ro,mode|d.publish_system(path,File(kind,ro),(8,9),mode);
    publish(&mut d,b"/file",1,true,0o644).unwrap();
    let regular=STATS.swap(0,Relaxed);
    assert_eq!(CHECKS.load(Relaxed),1);
    publish(&mut d,b"/dir",2,false,0o755).unwrap();
    let directory=STATS.swap(0,Relaxed);
    let key=&b"/file"[..];
    let first=d.exports[key].file.clone();
    d.aliases.insert(b"/alias".to_vec(),key.to_vec());
    for (name,k,ro,m) in [
        (key,1,true,0),(b"/alias",1,true,0),(b"/write",1,false,0),
        (b"/other",3,true,0),(b"/../name",1,true,0),(b"/priv",1,true,0o4755),
        (b"/apex/com.android.appsearch/lib64/x",1,true,0)
    ] {assert!(publish(&mut d,name,k,ro,m).is_err());}
    assert_eq!(d.exports.len(),2);
    assert!(Arc::ptr_eq(&first,&d.exports[key].file));
    assert_eq!(d.exports[key].owner,Some((8,9)));
    assert_eq!(d.exports[key].system_mode,Some(0o100644));
    assert_eq!(d.exports[&b"/dir"[..]].system_mode,Some(0o40755));
    assert!(d.publish(b"/other",File(3,true),None).is_err());
    assert_eq!((regular,directory),(2,1));
}
}
fn main(){scope::check()}
""")

    def test_duplicate_names(self):
        src = (BASE / "protected.rs").read_text()
        methods = "".join(method(src, n) for n in
                          ("dup_record", "dup_over", "duplicate", "publish_duplicate")
                          if f"fn {n}(" in src)
        if "self.next_fd_from(" in methods:
            methods += method((BASE / "mod.rs").read_text(), "next_fd_from")
        pilot(r"""
use std::{collections::BTreeMap,sync::{Arc,atomic::{AtomicUsize,Ordering::Relaxed}}};
const OPEN_FILES:i32=6; const EMFILE:i64=24; const O_PATH:u32=8; const O_DIRECTORY:u32=16;
mod linux {#[derive(Debug)]pub struct Pending(pub &'static str);}
#[derive(Default)]struct Socket {names:AtomicUsize,last:AtomicUsize}
impl Socket {
    fn retain(&self){self.names.fetch_add(1,Relaxed);}
    fn release(&self){
        let n=self.names.fetch_sub(1,Relaxed);
        assert!(n>0);
        if n==1 {self.last.fetch_add(1,Relaxed);}
    }
}
#[derive(Clone)]struct Resource {
    transferable:bool,private_mode:Option<u32>,sealed:Option<()>,file:Arc<std::fs::File>
}
impl Resource {fn in_volume(&self)->bool{false} fn private_regular(&self)->bool{false}}
enum Content {
    Inet(Arc<Socket>),UnixPackets(Arc<()>),UnixStream(Arc<()>),SharedMemory(Arc<()>),
    Pipe(Arc<()>,Option<Arc<()>>),NetworkConfig(Arc<()>),CharacterDevice(u8),File(Resource),Other
}
struct Descriptor {content:Content,name:Vec<u8>,offset:u64,cloexec:bool,status_flags:u32}
impl Descriptor {
    fn finish_close(self){if let Content::Inet(s)=self.content{s.release()}}
}
fn descriptor(content:Content)->Descriptor{
    Descriptor{content,name:vec![9],offset:8,cloexec:false,status_flags:17}
}
#[derive(Default)]struct Descriptors {opened:BTreeMap<i32,Descriptor>}
mod scope {
use super::*;
impl Descriptors {
    fn is_stream(&self,_:i32)->bool{false}
    fn record_path(&self,_:&[u8])->bool{false}
    fn unlink(&mut self,n:i32)->Option<Descriptor>{self.opened.remove(&n)}
""" + methods + r"""
}
pub fn check(){
    let mut d=Descriptors::default();
    let s=Arc::new(Socket::default());
    s.retain();
    d.opened.insert(3,descriptor(Content::Inet(s.clone())));
    assert_eq!(d.dup_over(3,3,false).unwrap().0,-22);
    assert_eq!(d.dup_over(3,6,false).unwrap().0,-9);
    assert_eq!(d.dup_record(99,-1,false).unwrap(),-9);
    assert_eq!(d.dup_record(3,-1,true).unwrap(),-22);
    assert_eq!(d.dup_record(3,OPEN_FILES,true).unwrap(),-22);
    assert_eq!(s.names.load(Relaxed),1);
    assert_eq!(d.dup_record(3,0,true).unwrap(),4);
    let alias=&d.opened[&4];
    assert!(alias.cloexec);assert_eq!((alias.status_flags,alias.offset),(17,8));
    let other=Arc::new(());
    d.opened.insert(5,descriptor(Content::UnixStream(other.clone())));
    assert_eq!(d.dup_record(3,0,false).unwrap(),-EMFILE);
    assert_eq!(d.dup_record(5,0,false).unwrap(),-EMFILE);
    assert_eq!(Arc::strong_count(&other),2);
    assert_eq!(s.names.load(Relaxed),2);
    let (n,old)=d.dup_over(3,4,false).unwrap();
    assert_eq!(n,4);assert_eq!(s.names.load(Relaxed),3);
    old.unwrap().finish_close();
    assert_eq!(s.names.load(Relaxed),2);
    let (n,old)=d.dup_over(5,4,false).unwrap();
    assert_eq!(n,4);
    old.unwrap().finish_close();
    assert_eq!(s.names.load(Relaxed),1);
    assert_eq!(s.last.load(Relaxed),0);
    d.unlink(3).unwrap().finish_close();
    assert_eq!(s.names.load(Relaxed),0);
    assert_eq!(s.last.load(Relaxed),1);
}
}
fn main(){scope::check()}
""")

    def test_private_file(self):
        source = (BASE / "private_directory/mod.rs").read_text()
        source += (BASE / "private_directory/opening.rs").read_text().replace("super::super::", "super::")
        methods = "".join(method(source, n) for n in ("private_child", "private_open", "open_private_file"))
        methods = methods.replace(".private_child(path)", ".private_child(child(path))")
        methods = re.sub(r"(\.exports\s*\.(?:get|contains_key)\()path\)", r"\1lookup(path))", methods)
        methods = methods.replace("self.exports[path]", "self.exports[lookup(path)]")
        pilot(r"""
use std::{collections::{BTreeMap,BTreeSet},sync::{Arc,atomic::{AtomicUsize,Ordering::Relaxed}}};
static CHILD:AtomicUsize=AtomicUsize::new(0);
static LOOKUP:AtomicUsize=AtomicUsize::new(0);
static TRUNC:AtomicUsize=AtomicUsize::new(0);
static BAD:AtomicUsize=AtomicUsize::new(0);
fn child(p:&[u8])->&[u8]{CHILD.fetch_add(1,Relaxed);p}
fn lookup(p:&[u8])->&[u8]{LOOKUP.fetch_add(1,Relaxed);p}
const SYSTEM_UID:u32=1000;
const O_CLOEXEC:u32=0o2000000;const O_LARGEFILE:u32=0o100000;
const O_DIRECTORY:u32=0o200000;const O_NOFOLLOW:u32=0o400000;const O_PATH:u32=0o10000000;
mod linux {
    #[derive(Debug,PartialEq)]pub struct Pending(pub &'static str);
    pub mod inotify {pub const CREATE:u32=1;pub const OPEN:u32=2;pub const MODIFY:u32=3;}
    pub mod creation_label {pub fn current()->Option<Vec<u8>>{Some(vec![1])}}
}
mod subsystems {pub(crate) use crate::linux;}
mod package_state {
    pub fn creation_label(_: &[u8])->Option<&'static [u8]>{
        Some(if super::bad(6){&[0]}else{&[1]})
    }
}
mod protected {
    pub fn verified_view(_: &super::FileResource,_:Option<&()>)->Result<(),()>{
        if super::bad(5){Err(())}else{Ok(())}
    }
}
mod exports {
""" + function((BASE / "exports.rs").read_text(),"absolute") + r"""
}
fn bad(n:usize)->bool {BAD.load(Relaxed)==n}
struct File;
impl File {
    fn metadata(&self)->Result<File,()>{Ok(File)}
    fn dev(&self)->u64{9} fn ino(&self)->u64{if bad(1){6}else{5}}
    fn is_file(&self)->bool{!bad(2)}
    fn mode(&self)->u32{if bad(3){0o666}else{0o600}}
    fn nlink(&self)->u32{if bad(4){2}else{1}}
    fn set_len(&self,n:u64)->Result<(),()>{assert_eq!(n,0);TRUNC.fetch_add(1,Relaxed);Ok(())}
}
mod platforms {pub mod private_files {
    pub fn open(_:&super::super::File,name:&[u8],_:bool,_:bool,_:bool)->Result<super::super::File,()>{
        assert_eq!(name,b"file");Ok(super::super::File)
    }
}}
#[derive(Clone,Default)]struct FileResource {
    file:Arc<File>,owner:Option<(u32,u32)>,observed_inode:Option<(u64,u64)>,
    private_mode:Option<u32>,system_mode:Option<u32>,sealed:Option<u8>,transferable:bool,volume:Option<()>
}
impl Default for File {fn default()->Self{File}}
enum Content {File(FileResource)}
struct Descriptor {content:Content,name:Vec<u8>,offset:u64,cloexec:bool,status_flags:u32}
#[derive(Default)]struct PrivateDirectory{
    allowed:Option<BTreeSet<Vec<u8>>>,umask:u32,entries:BTreeSet<Vec<u8>>
}
impl PrivateDirectory {
""" + method(source, "accepts") + r"""
}
#[derive(Default)]struct Descriptors{
    private_directories:BTreeMap<Vec<u8>,PrivateDirectory>,exports:BTreeMap<Vec<u8>,FileResource>,
    opened:BTreeMap<i32,Descriptor>,integrity:Option<()>,events:std::cell::RefCell<Vec<u32>>
}
mod scope {
use super::*;
fn errno(_:())->i64{-5}
impl Descriptors {
    fn open(&mut self,_:&[u8],_:u32)->Result<i64,linux::Pending>{Ok(99)}
    fn next_fd(&self)->Option<i32>{Some(3)}
    fn notify_file(&self,_:&Descriptor,m:u32){self.events.borrow_mut().push(m)}
    fn notify_parent(&self,_:&[u8],m:u32,_:u32){self.events.borrow_mut().push(m)}
""" + methods + r"""
}
pub fn check(){
    let mut d=Descriptors::default();
    let root=&b"/private"[..];let p=&b"/private/file"[..];
    d.exports.insert(root.to_vec(),FileResource::default());
    d.private_directories.insert(root.to_vec(),PrivateDirectory{
        allowed:Some(BTreeSet::from([b"file".to_vec()])),umask:0o077,..Default::default()
    });
    assert_eq!(d.private_open(b"/private/not",0x42,0o666),None);
    assert_eq!(d.private_open(p,0,0),Some(Ok(-2)));
    assert!(d.private_open(p,0x42,0o444).unwrap().is_err());
    BAD.store(6,Relaxed);
    assert!(d.private_open(p,0x42,0o666).unwrap().is_err());
    BAD.store(0,Relaxed);
    d.private_directories.get_mut(root).unwrap().entries=(0u32..1024).map(|i|i.to_le_bytes().to_vec()).collect();
    assert_eq!(d.private_open(p,0x42,0o666),Some(Ok(-28)));
    d.private_directories.get_mut(root).unwrap().entries.clear();
    assert_eq!(d.private_open(p,0x42,0o666),Some(Ok(3)));
    assert_eq!(d.events.take(),[1,2]);
    assert_eq!(d.private_open(p,0xc2,0o666),Some(Ok(-17)));
    assert_eq!(d.private_open(p,O_PATH,0),Some(Ok(99)));
    for fault in 1..=4 {
        BAD.store(fault,Relaxed);
        assert_eq!(d.private_open(p,0x202,0),Some(Ok(-13)));
    }
    assert_eq!(TRUNC.load(Relaxed),0);
    BAD.store(0,Relaxed);
    assert_eq!(d.private_open(p,0x202,0),Some(Ok(3)));
    assert_eq!(d.events.take(),[2,3]);
    assert_eq!(TRUNC.load(Relaxed),1);
    let f=d.exports.get_mut(p).unwrap();f.sealed=Some(7);f.owner=Some((11,12));
    f.private_mode=Some(0o100660);
    BAD.store(5,Relaxed);
    assert_eq!(d.private_open(p,2,0),Some(Ok(-1)));
    assert_eq!(d.private_open(p,0,0),Some(Ok(-5)));
    BAD.store(0,Relaxed);
    assert!(d.events.take().is_empty());
    CHILD.store(0,Relaxed);LOOKUP.store(0,Relaxed);
    assert_eq!(d.private_open(p,O_CLOEXEC,0),Some(Ok(3)));
    let Content::File(f)=&d.opened[&3].content;
    assert_eq!((f.owner,f.sealed,f.private_mode),(Some((11,12)),Some(7),Some(0o100660)));
    assert!(d.opened[&3].cloexec);
    assert_eq!(d.events.take(),[2]);
    assert_eq!((CHILD.load(Relaxed),LOOKUP.load(Relaxed)),(1,1));
}
}
fn main(){scope::check()}
""")
