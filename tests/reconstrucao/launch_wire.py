"""Independent parcel encoder for the six Shell requests, with isolated replies."""
import struct
import unittest
from textwrap import dedent

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function
from .constant_modules import pilot

BINDER = ROOT / "src/subsystems/android/binder"
HERE = BINDER / "host_service/launch"


def reply_method():
    rights = (BINDER / "parcel/rights.rs").read_text()
    return function(dedent(rights.split("impl Parcel {", 1)[1].split("\n}", 1)[0])
                    .replace("pub(in super::super) ", ""), "has_reply_objects")


def ints(*values):
    return struct.pack("<" + "i" * len(values), *values)


def name(text, wide=True):
    data = (text + "\0").encode("utf-16le" if wide else "ascii")
    return ints(len(text)) + data + bytes(-len(data) % 4)


def oracle(pkg, cls):
    prefix = ints(-2147483648, -1, 0x53595354)
    pm = prefix + name("android.content.pm.IPackageManager")
    am = prefix + name("android.app.IActivityManager")
    pair = name(pkg) + name(cls)
    signature = pm + name(pkg) + ints(32) + bytes(range(32)) + ints(1)
    resolve = pm + ints(1) + pair
    null = ints(0x73622A85) + bytes(24)
    start = (am + null + name("com.android.shell") + ints(-1, 1)
             + name("android.intent.action.MAIN", False) + ints(0, -1, -1, 0x10080000, 0, -1)
             + pair + ints(0, 1) + name("android.intent.category.LAUNCHER", False)
             + ints(0, 0, -2, -1, 0, -1) + null + ints(-1, 0, 0, 0, 0, 0))
    return [signature, resolve + ints(0xc0000, 0, 0), am + ints(0, 4),
            resolve + bytes(12), signature, start]


def source():
    w = (BINDER / "wire.rs").read_text().split("#[cfg(test)]")[0]
    s = (HERE / "mod.rs").read_text()
    return s, FRESH_COUNTER.replace("unsafe { System.realloc", "GROW.fetch_add(1,Relaxed);unsafe { System.realloc") + r"""
static GROW:AtomicUsize=AtomicUsize::new(0);
const TYPE_FD:u32=0x66642a85;
mod wire {
""" + w + r"""
}
use wire::{Reader,Writer};
use crate::core::constants::android::identity::SHELL_PACKAGE;
use crate::core::constants::android::intent as intent_keys;
use std::{io::{self,Read,Write as _,ErrorKind}, time::Instant};
""" + s[s.index("use crate::core::constants::android::binder::INTERFACE as DESCRIPTOR;"):s.index("fn endpoint")]


class LaunchWire(unittest.TestCase):
    def test_sequence(self):
        s, head = source()
        parts = s[s.index("fn scalar("):s.index("pub(crate) fn run(")]
        cases = ""
        for pkg, cls in [("pkg", "pkg.View"), ("dev.example", "dev.example." + "X" * 205)]:
            expected = ",".join("&" + str(list(b)) for b in oracle(pkg, cls))
            cases += f'run("{pkg}", "{cls}", [{expected}]);\n'
        pilot(head + """
mod android {pub mod admission {
pub fn short_component(_:&str,_:&str)->&'static str{"component"}
}}
mod info {use super::*;
    pub fn check(b:&[u8],_:&str,_:i64,_:&str)->io::Result<()>{
        if b==[1]{Ok(())}else{Err(DENIED.into())}
    }
}
macro_rules! println {($($t:tt)*)=>{{let _=format_args!($($t)*);}}}
""" + parts + r"""
fn run(pkg:&str,cls:&str,expected:[&[u8];6]){
    let cert=std::array::from_fn(|i|i as u8);
    for deny in 0..=6{
        let mut n=0;
        GROW.store(0,Relaxed);
        let result=launch(pkg,1,cls,&cert,&mut &[1,3][..],|code,w|{
            let turn=n;n+=1;
            assert_eq!(code,[169,11,114,11,169,140][turn]);
            assert_eq!(w.bytes,expected[turn]);
            if code==11{return Ok(vec![u8::from(deny!=turn)])}
            let mut b=vec![0;8];b[4]=u8::from((code!=140)^(deny==turn));Ok(b)
        });
        assert_eq!(result.is_ok(),deny==6);assert_eq!(n,(deny+1).min(6));
        if deny==6{assert_eq!(GROW.load(Relaxed),0,"writer growth")}
    }
    for (mut input,limit) in [(&[][..],2),(&[3][..],2),(&[1,2][..],5)]{
        let mut n=0;
        assert!(launch(pkg,1,cls,&cert,&mut input,|code,_|{
            n+=1;Ok(if code==11{vec![1]}else{vec![0,0,0,0,1,0,0,0]})
        }).is_err());
        assert_eq!(n,limit);
    }
}
fn main(){
""" + cases + "}")

    # The fault injector has its own feature in production.
    def test_fault(self):
        _, head = source()
        fault = (HERE / "fault.rs").read_text().split("#[cfg(test)]")[0]
        pilot(head + r"""
mod fault {
""" + fault + r"""
pub fn exercise(){
    assert!(Fault::named("unexpected").is_err());
    eprintln!("warm diagnostic");
    let mut count=0;
    for (name,turn) in [("certificate",4),("user",2),("removed",3),("start",5)]{
        let mut f=Fault{kind:Some(Fault::named(name).unwrap()),seen:0};
        for (i,code) in [169,11,114,11,169,140].into_iter().enumerate(){
            let mut w=Writer::default();w.string("p.Activity").i64(8);let old=w.bytes.clone();
            FRESH.store(0,Relaxed);
            let w=f.apply(code,w).unwrap();
            count+=FRESH.load(Relaxed);
            assert_eq!(old.len(),w.bytes.len());
            assert_eq!(w.bytes.iter().zip(&old).filter(|(a,b)|a!=b).count(),usize::from(i==turn));
        }
    }
    assert_eq!(count,0,"fault encoding");
    for (kind,code,seen) in [(Kind::User,114,0),(Kind::Certificate,169,1),(Kind::Start,140,0)]{
        let mut f=Fault{kind:Some(kind),seen};
        assert_eq!(f.apply(code,Writer::default()).err().unwrap().kind(),BAD);
    }
}
}
fn main(){fault::exercise()}
""", features=("counter-audit",))

    # Protect successful release and error propagation from a broken sink.
    def test_diagnostic(self):
        s, head = source()
        pilot(head + r"""
macro_rules! writeln {($($t:tt)*)=>{Err::<(),_>(io::Error::from(ErrorKind::BrokenPipe))}}
macro_rules! eprintln {($($t:tt)*)=>{panic!("closed stderr")}}
mod android {pub mod admission {pub fn class_name(_:&str)->bool{false}}}
mod info {
""" + (HERE / "info.rs").read_text() + r"""
}
const SLOT:u32=1;
struct Parcel{bytes:Vec<u8>,offsets:Vec<u64>,file:Option<()>,region:Option<()>,tube:Option<()>}
impl Parcel{fn new(bytes:Vec<u8>,offsets:Vec<u64>)->Self{Self{bytes,offsets,file:None,region:None,tube:None}}}
impl Parcel {
""" + reply_method() + r"""
}
struct HeldHandle<'a>(&'a u32);
impl HeldHandle<'_>{fn handle(&self)->u32{*self.0}}
struct Domain(u8);
struct HostService(Domain);
impl HostService{fn domain(&self)->&Domain{&self.0}}
static RELEASED:AtomicUsize=AtomicUsize::new(0);
impl Domain{
    fn transact_parcel(&self,_:u32,_:u32,_:u32,_:&Parcel)->io::Result<Parcel>{
        Ok(Parcel::new(vec![5],if self.0==1{vec![0]}else{vec![]}))
    }
    fn free_buffer(&self,slot:u32)->io::Result<()>{
        assert_eq!(slot,SLOT);RELEASED.fetch_add(1,Relaxed);
        if self.0==2 {Err(DENIED.into())}else{Ok(())}
    }
}
""" + function(s, "call") + r"""
fn main(){
    let invoke=|i|call(&HostService(Domain(i)),&HeldHandle(&17),11,Writer::default());
    assert_eq!(invoke(0).unwrap(),[5]);
    assert_eq!(invoke(1).unwrap_err().kind(),BAD);
    assert_eq!(invoke(2).unwrap_err().kind(),DENIED);
    assert_eq!(RELEASED.load(Relaxed),3);
    assert_eq!(info::check(&[0,0,0,0,1,0,0,0],"pkg",1,"cls").unwrap_err().kind(),BAD);
}
""")
