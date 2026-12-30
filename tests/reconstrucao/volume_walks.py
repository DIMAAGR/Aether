"""Count the walks and lookups of one volume call. Fake host, real method bodies."""
import re
import unittest

from .linux_volume import method
from .selecao import ROOT, pilot

LINUX = ROOT / "src/subsystems/linux"
BASE = LINUX / "descriptors/volume"

FRAME = r"""
use std::{cell::{Cell,RefCell},borrow::Cow};
type Outcome<T>=Result<T,i64>;
#[derive(Debug,PartialEq)]struct Pending(&'static str);
const ENOENT:i64=-2;const EACCES:i64=-13;const EEXIST:i64=-17;const ENOTDIR:i64=-20;const EISDIR:i64=-21;
const FILE:u16=6;const DIRECTORY:u16=8;
const O_CREAT:u32=0x40;const O_EXCL:u32=0x80;const O_TRUNC:u32=0x200;const O_PATH:u32=0x200000;const O_DIRECTORY:u32=0x4000;
const READ:u32=2;const WRITE:u32=4;const GETATTR:u32=16;const SETATTR:u32=32;const OPEN:u32=1<<18;const SEARCH:u32=1<<28;
fn host(e:i64)->i64{e}
struct Directory{file:()}
#[derive(Clone,Copy)]struct Metadata{dir:bool}
impl Metadata{fn is_dir(&self)->bool{self.dir} fn dev(&self)->u64{1} fn ino(&self)->u64{7}}
struct Identity{label:&'static str}
struct Entry{metadata:Metadata}
struct Found{entry:Entry,identity:Identity}
impl Found{
    fn is_directory(&self)->bool{self.entry.metadata.dir}
    fn class(&self)->u16{if self.is_directory(){DIRECTORY}else{FILE}}
}
struct Status{metadata:Metadata}
fn status(metadata:Metadata,_:&Identity)->Status{Status{metadata}}
struct Index;impl Index{fn allow_resize(&self,_:&File,_:u64)->Outcome<()>{Ok(())}}
struct File(&'static str);
impl File{fn set_len(&self,_:u64)->Outcome<()>{Ok(())}}
mod private_files{
    use super::*;
    pub fn open_directory(_:&(),_:&[u8])->Outcome<File>{Ok(File("directory"))}
    pub fn open(_:&(),_:&[u8],_:bool,_:bool,_:bool)->Outcome<File>{Ok(File("path"))}
}
fn open_host(_:&Directory,_:&[u8],_:u32)->Outcome<File>{Ok(File("file"))}
fn file_access(flags:u32)->u32{[READ,WRITE,READ|WRITE][(flags&3) as usize]}
struct Volume{walks:Cell<u32>,finds:Cell<u32>,log:RefCell<Vec<String>>,
    passage:bool,deny:u32,permit:bool,recovery:RefCell<Index>}
fn volume()->Volume{Volume{walks:Cell::new(0),finds:Cell::new(0),log:RefCell::default(),
    passage:false,deny:0,permit:true,recovery:RefCell::new(Index)}}
impl Volume{
    fn parent<'a>(&self,path:&'a [u8])->Outcome<(Directory,Cow<'a,[u8]>)>{
        self.walks.set(self.walks.get()+1);
        let path=path.strip_suffix(b"/").unwrap_or(path);
        Ok((Directory{file:()},Cow::Borrowed(path.rsplit(|b|*b==b'/').next().unwrap())))
    }
    fn find(&self,_:&Directory,name:&[u8])->Outcome<Found>{
        self.finds.set(self.finds.get()+1);
        let dir=match name{b"dir"=>true,b"file"=>false,_=>return Err(ENOENT)};
        Ok(Found{entry:Entry{metadata:Metadata{dir}},identity:Identity{label:"l"}})
    }
    fn beyond_passage(&self,_:&[u8])->Outcome<()>{if self.passage{Err(EACCES)}else{Ok(())}}
    fn permit(&self,_:&Identity,wanted:u32)->Outcome<()>{
        self.log.borrow_mut().push(format!("permit {wanted}"));if self.permit{Ok(())}else{Err(EACCES)}
    }
    fn require(&self,_:&str,class:u16,access:u32)->Outcome<()>{
        self.log.borrow_mut().push(format!("require {class} {access:#x}"));
        if access&self.deny==0{Ok(())}else{Err(EACCES)}
    }
    fn create_file(&self,_:&Directory,_:&[u8],_:u32,_:u32)->Outcome<File>{Ok(File("created"))}
    fn resize_guard(&self,_:&File)->Outcome<Option<()>>{Ok(None)}
METHODS
}
struct Descriptors(Option<Volume>);
impl Descriptors{
    fn volume_at(&self,path:&[u8])->Result<Option<&Volume>,Pending>{
        if path.contains(&b'!') {return Err(Pending("dots"))}
        Ok(self.0.as_ref().filter(|_|path.starts_with(b"/data/")))
    }
TABLE
}
"""


def volume(case):
    source = (BASE / "opening.rs").read_text()
    methods = "".join(method(source, name) for name in ("open", "open_found", "status", "access"))
    if "fn observed(" in source:
        methods += method(source, "observed")
    table = method(source, "volume_watch")
    # `beyond_passage` is asked for again only when the first answer was yes.
    return FRAME.replace("METHODS", methods).replace("TABLE", table) + "fn main(){\n" + case + "\n}\n"


class VolumeWalks(unittest.TestCase):
    def test_open_contract(self):
        pilot(volume(r"""
    for (path,flags,result) in [
        ("/data/file",0,Ok("file")),("/data/file",2|O_TRUNC,Ok("file")),
        ("/data/file",O_PATH,Ok("path")),("/data/file",O_DIRECTORY,Err(ENOTDIR)),
        ("/data/file",O_CREAT|1,Ok("file")),("/data/file",O_CREAT|O_EXCL|1,Err(EEXIST)),
        ("/data/dir",0,Ok("directory")),("/data/dir",O_PATH,Ok("directory")),
        ("/data/dir",1,Err(EISDIR)),("/data/dir",O_CREAT,Err(EISDIR)),
        ("/data/none",0,Err(ENOENT)),("/data/none",O_CREAT|1,Ok("created")),("/data/none/",O_CREAT|1,Err(EISDIR)),
    ] {
        let v=volume();
        assert_eq!(v.open(path.as_bytes(),flags,0).map(|f|f.0),result,"{path} {flags:#x}");
    }
    // Permission bits come first, then the policy with the rights of the open.
    let v=volume();
    v.open(b"/data/file",2|O_TRUNC,0).unwrap();
    assert_eq!(*v.log.borrow(),["permit 6".to_string(),format!("require 6 {:#x}",OPEN|WRITE|SETATTR|READ)]);
    for (permit,deny) in [(false,0),(true,OPEN)] {
        let v=Volume{permit,deny,..volume()};
        assert_eq!(v.open(b"/data/file",0,0).map(|f|f.0),Err(EACCES));
        assert_eq!(v.open(b"/data/file",O_PATH,0).map(|f|f.0),Ok("path"));
    }
    let v=Volume{passage:true,..volume()};
    assert_eq!(v.open(b"/data/file",0,0).map(|f|f.0),Err(EACCES));
    assert_eq!(v.open(b"/data/file",O_PATH,0).map(|f|f.0),Ok("path"));
"""))

    def test_open_finds_once(self):
        pilot(volume(r"""
    let costs=[("/data/file",0),("/data/dir",0),("/data/file",O_PATH),("/data/none",O_CREAT|1)].map(|(path,flags)|{
        let v=volume();v.open(path.as_bytes(),flags,0).unwrap();(v.walks.get(),v.finds.get())
    });
    println!("walks, finds {costs:?}");
    assert_eq!(costs,[(1,1);4]);
"""))

    def test_watch_contract(self):
        pilot(volume(r"""
    let watch=|v:Volume,path:&str,only|Descriptors(Some(v)).volume_watch(path.as_bytes(),only);
    assert_eq!(watch(volume(),"/system/x",false),Ok(None));
    assert_eq!(watch(volume(),"/data/!",false),Err(Pending("dots")));
    assert_eq!(watch(volume(),"/data/file",false),Ok(Some(Ok((1,7)))));
    assert_eq!(watch(volume(),"/data/dir",true),Ok(Some(Ok((1,7)))));
    assert_eq!(watch(volume(),"/data/file",true),Ok(Some(Err(ENOTDIR))));
    assert_eq!(watch(volume(),"/data/none",true),Ok(Some(Err(ENOENT))));
    // Refused before the name is looked for.
    assert_eq!(watch(Volume{passage:true,..volume()},"/data/none",false),Ok(Some(Err(EACCES))));
    for v in [Volume{permit:false,..volume()},Volume{deny:READ,..volume()},Volume{deny:GETATTR,..volume()}] {
        assert_eq!(watch(v,"/data/file",true),Ok(Some(Err(EACCES))));
    }
    let table=Descriptors(Some(volume()));
    table.volume_watch(b"/data/dir",true).unwrap();
    assert_eq!(*table.0.unwrap().log.borrow(),["permit 4","require 8 0x2","require 8 0x10"]);
"""))

    def test_watch_walks_once(self):
        pilot(volume(r"""
    let table=Descriptors(Some(volume()));
    table.volume_watch(b"/data/dir",true).unwrap().unwrap().unwrap();
    let v=table.0.unwrap();
    println!("walks={} finds={}",v.walks.get(),v.finds.get());
    assert_eq!((v.walks.get(),v.finds.get()),(1,1));
"""))
