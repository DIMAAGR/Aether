"""Synthetic descriptor entries and real private files. No Binder or guest."""
import unittest

from .selecao import ROOT, pilot


def grants(body):
    base = ROOT / "src/subsystems/linux/descriptors"
    table = (base / "mod.rs").read_text()
    policy = (base / "protected.rs").read_text()
    getters = policy[policy.index("impl FileResource {"):policy.index("fn snapshot(")]
    io = (base / "io.rs").read_text().replace(
        "pub(in super::super)", "pub(super)").replace("super::super::", "super::")
    methods = io[io.index("pub(super) fn private_reader("):io.index("/// Static refusal class")]
    pilot(r"""
use std::{
    collections::BTreeMap, fs::File, io::{Read,Seek,SeekFrom},
    os::fd::{AsFd,OwnedFd}, sync::{Arc,atomic::{AtomicBool,AtomicUsize,Ordering::Relaxed}},
};
static CAN_READ: AtomicBool = AtomicBool::new(true);
static CHECKS: AtomicUsize = AtomicUsize::new(0);
mod platforms {
    pub mod unix_rights {
        use super::super::*;
        pub fn read_only_regular(file:&File)->std::io::Result<bool>{
            CHECKS.fetch_add(1,Relaxed);
            Ok(CAN_READ.load(Relaxed) && file.metadata()?.is_file())
        }
    }
    pub mod fd_events {
        pub struct Flags {pub access:u32}
        pub fn status_flags(_:std::os::fd::BorrowedFd<'_>)->std::io::Result<Flags>{
            crate::FLAGS.fetch_add(1,crate::Relaxed);
            Ok(Flags{access:0})
        }
    }
}
""" + table[table.index("const O_PATH:"):table.index("const O_DIRECTORY:")] + r"""
struct FileResource {
    file:Arc<File>, sealed:Option<()>, private_mode:Option<u32>,
    transferable:bool, volume:bool, system_mode:Option<u32>,
}
impl FileResource {fn in_volume(&self)->bool{self.volume}}
""" + getters.replace("pub(in crate::subsystems::linux) ", "") + r"""
enum Content { File(FileResource), Pipe(Arc<OwnedFd>,Option<()>) }
struct Descriptor {status_flags:u32, offset:u64, content:Content}
static GETS: AtomicUsize = AtomicUsize::new(0);
static FLAGS: AtomicUsize = AtomicUsize::new(0);
#[derive(Default)]
struct Table(BTreeMap<i32,Descriptor>);
impl Table {
    fn get(&self,key:&i32)->Option<&Descriptor>{
        GETS.fetch_add(1,Relaxed);
        self.0.get(key)
    }
}
#[derive(Default)]
struct Descriptors {opened:Table}
impl Descriptors {
    fn resource(&self,n:i32)->Option<&FileResource>{
        match &self.opened.get(&n)?.content { Content::File(f)=>Some(f), _=>None }
    }
""" + methods.replace("pub(super) ", "") + r"""
}
fn install(private:bool, transferred:bool, volume:bool, sealed:bool,
           system_mode:Option<u32>, flags:u32)->(Descriptors, File){
    let mut original=File::open("sample").unwrap();
    original.seek(SeekFrom::Start(6)).unwrap();
    let file=FileResource{
        file:Arc::new(original.try_clone().unwrap()), sealed:sealed.then_some(()),
        private_mode:private.then_some(0o100600), transferable:transferred, volume, system_mode,
    };
    let mut ds=Descriptors::default();
    ds.opened.0.insert(7,Descriptor{status_flags:flags,offset:2,content:Content::File(file)});
    (ds,original)
}
fn main(){
    std::fs::write("sample",b"0123456789").unwrap();
""" + body + "\n}")


class DescriptorGrants(unittest.TestCase):
    def test_path_only(self):
        grants(r"""
    let (ds,mut alias)=install(true,false,false,false,None,0);
    assert!(ds.private_reader(99).is_none());
    assert!(ds.private_reader(7).is_some());
    CAN_READ.store(false,Relaxed);
    assert!(ds.private_reader(7).is_none());
    CAN_READ.store(true,Relaxed);
    assert_eq!(alias.stream_position().unwrap(),6);
    for (private,sealed,flags) in [(true,true,0),(true,false,1),(true,false,2),(false,false,0)] {
        let (ds,_)=install(private,false,false,sealed,None,flags);
        assert!(ds.private_reader(7).is_none());
    }
    CHECKS.store(0,Relaxed);
    let mut grants=0;
    for volume in [false,true] {
        let (ds,mut alias)=install(true,false,volume,false,None,O_PATH);
        assert!(ds.shareable(7).is_none());
        grants+=usize::from(ds.private_reader(7).is_some());
        assert_eq!(alias.stream_position().unwrap(),6);
    }
    let checks=CHECKS.load(Relaxed);
    println!("path_only grants={grants} native_checks={checks}");
    assert_eq!((grants,checks),(0,0));
""")

    def test_native_position(self):
        grants(r"""
    for (sealed,flags) in [(true,0),(false,1),(false,2)] {
        let (ds,mut alias)=install(true,false,false,sealed,None,flags);
        assert!(ds.shareable(7).is_none());
        assert_eq!(alias.stream_position().unwrap(),6);
    }
    let (ds,_)=install(false,false,false,false,Some(0o100640),0);
    assert!(ds.shareable(7).is_none());
    let mut observed=Vec::new();
    for (private,transfer,volume,mode) in [
        (false,false,false,Some(0o100644)),
        (false,true,false,None),
        (true,false,false,None),
        (true,false,true,None),
    ] {
        let (ds,mut alias)=install(private,transfer,volume,false,mode,0);
        assert_eq!(alias.stream_position().unwrap(),6);
        let exported=ds.shareable(7).unwrap();
        let position=alias.stream_position().unwrap();
        let mut reader=&*exported;
        assert_eq!(reader.stream_position().unwrap(),position);
        let mut byte=[0];
        reader.read_exact(&mut byte).unwrap();
        let after=alias.stream_position().unwrap();
        observed.push((position,byte[0],after));
    }
    println!("positions={observed:?}");
    assert_eq!(observed,[(2,b'2',3),(6,b'6',7),(6,b'6',7),(6,b'6',7)]);
""")

    def test_checks(self):
        grants(r"""
    let (file,_)=install(true,false,false,false,None,0);
    assert!(file.private_reader(7).is_some());
    let lookups=GETS.swap(0,Relaxed);
    let (path,_)=install(true,false,false,false,None,O_PATH);
    assert!(path.shareable(7).is_none());
    let flags=FLAGS.load(Relaxed);
    println!("lookups={lookups} path_status={flags}");
    assert_eq!((lookups,flags),(1,0));
    assert_eq!(GETS.load(Relaxed),1);
    assert_eq!(CHECKS.load(Relaxed),1);
""")
