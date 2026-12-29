"""Observe permission, context and area boundaries during synchronous loads."""
import unittest

from .account_choice import part
from .lmkd_state import ANDROID, source
from .selecao import pilot


def observe(body):
    reader = (ANDROID / "properties/reader.rs").read_text()
    service = source("mod")
    parser = part(reader, "pub(crate) fn parse_bool(", "// libbase ParseInt")
    get = part(reader, "    /// None if the session", "\n}\n\n// libbase")
    lookup = part(reader, "    pub(crate) fn context(", "    /// SystemProperties")
    probe = (r'''
use std::{cell::{Cell,RefCell},io};
thread_local!{
    static MODE:Cell<u8>=Cell::new(0);
    static PIDS:Cell<usize>=Cell::new(0);
    static RESOLVE:Cell<usize>=Cell::new(0);
    static CHECK:RefCell<Vec<String>>=RefCell::new(vec![]);
    static OPEN:RefCell<Vec<String>>=RefCell::new(vec![]);
    static READ:Cell<usize>=Cell::new(0);
}
mod platforms{pub mod process{
    pub fn pid()->u32{crate::PIDS.set(crate::PIDS.get()+1);123}
}}
struct Domain;
impl Domain {
 fn permits(&self,pid:i64,ctx:&str,class:u16,flags:u32)->io::Result<bool>{
    assert_eq!((pid,class,flags),(123,6,2|16|1024|262144));
    CHECK.with_borrow_mut(|a|a.push(ctx.into()));
    match (MODE.get(),ctx){
        (2,"persist.device_config.lmkd_native.medium")=>Ok(false),
        (2,"persist.device_config.lmkd_native.critical")=>Err(io::ErrorKind::Interrupted.into()),
        _=>Ok(true)
    }
 }
}
mod android {pub mod properties{
''' + parser + r'''
pub mod service {
 pub fn open(_: &(),ctx:&str,w:bool)->Result<String,()>{
    assert!(!w);crate::OPEN.with_borrow_mut(|v|v.push(ctx.into()));Ok(ctx.to_owned())
 }
}
pub mod reader {
 use crate::*;
 const ATTEMPTS:usize=8;
 struct Info;
 impl Info{
    fn resolve(&self,name:&str)->Option<(&str,&'static str)>{
        RESOLVE.set(RESOLVE.get()+1);
        if MODE.get()==2 && name=="persist.device_config.lmkd_native.kill_heaviest_task"{return None}
        let key=["persist.device_config.lmkd_native.medium","persist.device_config.lmkd_native.critical",
            "persist.device_config.lmkd_native.kill_heaviest_task","persist.device_config.lmkd_native.kill_timeout_ms",
            "persist.device_config.lmkd_native.use_minfree_levels","persist.device_config.lmkd_native.delay_monitors_until_boot",
            "ro.lmk.medium","ro.lmk.critical","ro.lmk.kill_heaviest_task","ro.lmk.kill_timeout_ms",
            "ro.lmk.use_minfree_levels","ro.lmk.delay_monitors_until_boot","ro.lmk.log_stats","sys.powerctl"]
            .into_iter().find(|v|*v==name).expect("known property");
        Some((key,"type"))
    }
 }
 fn read_value(area:&String,name:&str,attempts:usize)->Option<Option<String>>{
    (0..attempts).find_map(|_|value(area,name))
 }
 fn value(area:&String,name:&str)->Option<Option<String>>{
    assert_eq!(area,name);
    READ.set(READ.get()+1);
    if MODE.get()==1 && name.starts_with("persist."){return Some(None)}
    if MODE.get()==2 && name=="ro.lmk.medium" && READ.get()==1{return None}
    Some(Some(if name.starts_with("persist."){"1"}else{"0"}.into()))
 }
 pub struct PropertyReader {root:(),info:Info}
 impl PropertyReader{
    pub fn new()->Self{Self{root:(),info:Info}}
''' + lookup + get + r'''
 }
}
}}
use android::properties::reader::PropertyReader;
mod settings {
''' + source("settings") + r'''
}
use settings::Settings;
struct Service{domain:Domain,reader:Option<PropertyReader>}
impl Service{
''' + part(service, "    fn property(", "    fn set_property(") + r'''
}
fn observe()->(usize,usize,usize,usize,usize){
    (PIDS.take(),RESOLVE.take(),CHECK.take().len(),OPEN.take().len(),READ.take())
}
fn main(){
 let reader=PropertyReader::new();
''' + body + "\n}")
    pilot(probe)


class LmkdContext(unittest.TestCase):
    def test_reload(self):
        observe(r'''
 let a=Service::load_settings(&Domain,None);assert_eq!(a.medium,800);
 assert_eq!(observe(),(0,0,0,0,0));
 for (mode,expected) in [(0,7),(1,13),(0,7)]{
    MODE.set(mode);
    let s=Service::load_settings(&Domain,Some(&reader));
    assert_eq!(s.medium,if mode==0{1}else{0});
    CHECK.with_borrow(|checked|OPEN.with_borrow(|opened|{
        assert_eq!(checked,opened);
        assert_eq!(checked.iter().collect::<std::collections::BTreeSet<_>>().len(),expected);
    }));
    let counts=observe();eprintln!("mode={mode} {counts:?}");
    assert_eq!(counts,(1,expected,expected,expected,expected));
 }
''')

    def test_veto(self):
        observe(r'''
 MODE.set(2);
 let s=Service::load_settings(&Domain,Some(&reader));
 assert_eq!((s.medium,s.critical,s.kill_heaviest),(0,0,false));
 OPEN.with_borrow(|v|assert_eq!(&v[..3],["ro.lmk.medium","ro.lmk.critical","ro.lmk.kill_heaviest_task"]));
 let counts=observe();eprintln!("mixed {counts:?}");assert_eq!(counts,(1,10,9,7,8));
 assert_eq!(reader.get("sys.powerctl").as_deref(),Some("0"));
 assert_eq!(observe(),(0,1,0,1,1));
''')

    def test_integer(self):
        reader = (ANDROID / "properties/reader.rs").read_text()
        parser = part(reader, "pub(crate) fn parse_bool(", "// libbase ParseInt")
        pilot("mod android{pub mod properties{" + parser + "}}\nmod settings{\n" + source("settings") + r'''
pub fn run(){
 for (raw,expected) in [("-0x80000000",i32::MIN),("+0X7fffffff",i32::MAX),
                         ("-012",-10),("+0007",7),("-2147483648",i32::MIN)]{
    assert_eq!(integer(raw),Some(expected));
 }
 for raw in ["-0x-8000000000000000","0x-1","0X+1","--1","-+1","0x","2147483648","-2147483649","08","1 2"]{
    assert_eq!(integer(raw),None,"{raw}");
    let s=Settings::load(|name|match name{
       "persist.device_config.lmkd_native.medium"=>Some(raw.into()),
       "ro.lmk.medium"=>Some("314".into()),
       "ro.lmk.critical"=>Some(raw.into()),
       _=>None,
    });
    assert_eq!((s.medium,s.critical),(314,0));
 }
}
}
fn main(){settings::run()}
''')

    def test_retries(self):
        from .properties_area import area
        area(r"""
fn lookup(f:&File,name:&str)->Option<Option<String>>{reader::read_value(f,name,8)}
fn main(){
    let a=page(&empty());a.add(&a.snapshot(),"a","old").unwrap();
    let mut bytes=a.snapshot();let record=find_property(&bytes,"a").unwrap();
    let f=File::new("area",&bytes);f.2.store(1,Relaxed);
    READS.store(0,Relaxed);
    let (answer,transient)=measured(||lookup(&f,"a"));
    assert_eq!(answer,Some(Some("zld".into())));
    assert_eq!(READS.load(Relaxed),2*(AREA_SIZE+96));
    READS.store(0,Relaxed);
    let (absent,miss)=measured(||lookup(&f,"b"));
    assert_eq!(absent,Some(None));assert_eq!(READS.load(Relaxed),AREA_SIZE);
    bytes[record]|=1;
    let g=File::new("other",&bytes);READS.store(0,Relaxed);
    let (answer,dirty)=measured(||lookup(&g,"a"));
    assert_eq!(answer,None);
    assert_eq!(READS.load(Relaxed),8*(AREA_SIZE+96));
    eprintln!("changed={transient:?} absent={miss:?} dirty={dirty:?}");
    assert_eq!((transient,miss,dirty),((2,0),(1,0),(1,0)));
    // Truncation between the snapshot and the record must not turn the
    // partially refreshed buffer into a later successful read.
    bytes[record]&=!1;
    let truncated=File::new("short",&bytes);
    truncated.2.store(2,Relaxed);READS.store(0,Relaxed);
    assert_eq!(lookup(&truncated,"a"),None);
    assert_eq!(READS.load(Relaxed),8*AREA_SIZE+96);
}
""")
