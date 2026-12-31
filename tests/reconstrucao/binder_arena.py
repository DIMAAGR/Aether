"""Local Binder protocol and allocator probes with private, real Unix descriptors."""
import unittest

from .allocations import FRESH_COUNTER
from .constant_modules import pilot as constants_pilot
from .linux_words import WORDS
from .unix_retire import host
from .selecao import ROOT, pilot, function

BINDER = ROOT / "src/subsystems/android/binder"


def arena(run):
    buffers = (BINDER / "buffers.rs").read_text().replace("use super::parcel;", "use super::{parcel,Meter};")
    device = (BINDER / "device.rs").read_text().replace("use super::{", "use super::{Meter, ", 1)
    source = ("mod domain { pub(crate) struct Lease; }\nmod buffers {\n" + buffers +
              "}\nuse buffers::Receiver;\nmod device {\n" + device +
              "impl OpenFile {pub(super) fn take_receiver(&mut self)->Receiver{self.receiver.take().unwrap()}}\n" +
              "}\nuse device::{OpenFile,LooperCommand};\nuse std::{fs::File, io, sync::Arc,os::unix::fs::FileExt};\n")
    wipe = function((BINDER / "parcel/lifetime.rs").read_text().replace("pub(in super::super)", "pub(super)"), "wipe")
    pilot(FRESH_COUNTER + r"""
mod subsystems { pub mod guest_abi {pub const PAGE_SIZE:usize=16384;} }
mod parcel {
""" + wipe + r"""
}
use subsystems::guest_abi::PAGE_SIZE as P;
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
static VISITS:AtomicUsize=AtomicUsize::new(0);
#[derive(Default)]
struct Meter<K:Ord,V>(std::collections::BTreeMap<K,V>);
impl<K:Ord,V> std::ops::Deref for Meter<K,V> {
    type Target=std::collections::BTreeMap<K,V>;
    fn deref(&self)->&Self::Target {&self.0}
}
impl<K:Ord,V> std::ops::DerefMut for Meter<K,V> {
    fn deref_mut(&mut self)->&mut Self::Target {&mut self.0}
}
impl<K:Ord,V> Meter<K,V> {
    fn contains_key(&self,key:&K)->bool{
        LOOKUPS.fetch_add(1,Relaxed);
        self.0.contains_key(key)
    }
    fn values(&self)->impl Iterator<Item=&V>{
        self.0.values().inspect(|_|{VISITS.fetch_add(1,Relaxed);})
    }
    fn iter(&self)->impl Iterator<Item=(&K,&V)>{
        self.0.iter().inspect(|_|{VISITS.fetch_add(1,Relaxed);})
    }
}
impl<'a,K:Ord,V> IntoIterator for &'a Meter<K,V> {
    type Item=(&'a K,&'a V);
    type IntoIter=std::iter::Inspect<std::collections::btree_map::Iter<'a,K,V>,fn(&Self::Item)>;
    fn into_iter(self)->Self::IntoIter {
        self.0.iter().inspect(|_|{VISITS.fetch_add(1,Relaxed);})
    }
}
""" + source.replace(": BTreeMap<", ": Meter<") + r"""
fn open(n:usize)->Receiver {
    let file=File::options().create_new(true).read(true).write(true).open("arena").unwrap();
    let mut opened=OpenFile::default();
    opened.register_receiver_mapping(4*P,n*P,Arc::new(file));
    opened.take_receiver()
}
fn main() {
""" + run + "\n}")


class BinderArena(unittest.TestCase):
    def test_frames(self):
        source = BINDER / "policy/mod.rs"
        constants_pilot(WORDS + host() + FRESH_COUNTER + r"""
mod android {pub mod admission {
    #[derive(Clone,Copy)] pub struct AdmittedApp;
    impl AdmittedApp {pub fn package(self)->&'static str{"example.app"}}
}}
""" + f'#[path="{source}"] mod policy;' + r"""
use policy::{Policy,FixturePrincipal::*};
use std::io::{Read,Write,ErrorKind};
use std::os::unix::net::UnixStream;
fn check(peer:&mut UnixStream, expected:&str) {
    let mut size=[0;2];
    peer.read_exact(&mut size).unwrap();
    assert_eq!(u16::from_le_bytes(size) as usize,expected.len());
    let mut bytes=vec![0;expected.len()];
    peer.read_exact(&mut bytes).unwrap();
    assert_eq!(bytes,expected.as_bytes());
}
fn main() {
    let (client,mut peer)=UnixStream::pair().unwrap();
    let mut p=Policy::new(client).unwrap();
    peer.write_all(&[1,0,1,1,1,0,3]).unwrap();
    for i in 1u32..=6 {peer.write_all(&i.to_le_bytes()).unwrap();}
    peer.write_all(&[2,9]).unwrap();
    let max="x".repeat(1023);
    let over="y".repeat(1024);
    FRESH.store(0,Relaxed);
    assert!(!p.suspend_blocker(Shell).unwrap());
    assert!(p.binder_call(Shell,Health).unwrap());
    assert!(!p.binder_call(Shell,Health).unwrap());
    assert!(p.binder_transfer(Shell,Health).unwrap());
    assert!(p.fd_use(Health,Shell).unwrap());
    assert!(!p.suspend_blocker(SystemServer).unwrap());
    assert_eq!(p.access_vector(&max).unwrap(),Some([1,2,3,4,5,6]));
    let cost=FRESH.load(Relaxed);
    assert_eq!(p.access_vector(&over).unwrap_err().kind(),ErrorKind::InvalidInput);
    assert_eq!(p.access_vector("empty").unwrap(),None);
    assert_eq!(p.context_manager(ServiceManager).unwrap_err().kind(),ErrorKind::InvalidData);
    assert_eq!(p.binder_call(Shell,Health).unwrap_err().kind(),ErrorKind::NotConnected);
    for expected in [
        "u:r:shell:s0 u:r:hal_health_default:s0 binder call",
        "u:r:shell:s0 u:r:hal_health_default:s0 binder call",
        "u:r:shell:s0 u:r:hal_health_default:s0 binder transfer",
        "u:r:hal_health_default:s0 u:r:shell:s0 fd use",
        "u:r:system_server:s0 u:object_r:hal_system_suspend_service:s0 service_manager find",
        "u:r:system_server:s0 u:r:system_suspend:s0 binder call",
        &max,"empty","u:r:servicemanager:s0 u:r:servicemanager:s0 binder set_context_mgr"
    ] {check(&mut peer,expected);}
    assert_eq!(peer.read(&mut [0]).unwrap(),0);
    eprintln!("fresh={cost}");
    assert_eq!(cost,0);
}
""")

    def test_ranges(self):
        arena(r"""
let mut r=open(32);
for i in 0..16 {
    let slot=r.reserve().unwrap();
    assert_eq!(slot,i as u32);
    assert_eq!(r.publish(slot,&[3],|_|true).unwrap(),(4+i)*P);
    r.unreserve(slot);
}
for i in 16..24 {assert_eq!(r.reserve(),Some(i));}
VISITS.store(0,Relaxed);
let slot=r.reserve().unwrap();
assert_eq!(r.reserved_address(slot),Some(28*P));
let reserve=VISITS.swap(0,Relaxed);
let checked=std::cell::RefCell::new(vec![]);
let payload=vec![2;2*P];
let addr=r.publish(slot,&payload,|at|{checked.borrow_mut().push(at);at!=29*P}).unwrap();
let publish=VISITS.swap(0,Relaxed);
assert_eq!(addr,30*P);
assert_eq!(checked.take(),[28*P,29*P,30*P,31*P]);
r.unreserve(slot);
let next=r.reserve().unwrap();
assert_eq!(r.publish(next,&vec![1;5*P],|_|true).unwrap_err().kind(),io::ErrorKind::WouldBlock);
assert_eq!(r.publish(next,&[1],|_|false).unwrap_err().kind(),io::ErrorKind::InvalidData);
assert_eq!(r.reserved_address(16),Some(20*P));
eprintln!("reserve={reserve} publish={publish}");
assert!((1..=24).contains(&reserve) && (1..=25).contains(&publish));
""")

    def test_pages(self):
        arena(r"""
let mut r=open(3);
let a=r.reserve().unwrap();
let ptr=r.publish(a,&[5],|_|true).unwrap();
r.unreserve(a);
let b=r.reserve().unwrap();
let full=vec![7;P];
FRESH.store(0,Relaxed);
let addr=r.publish(b,&full,|_|true).unwrap();
let copies=FRESH.load(Relaxed);
r.unreserve(b);
assert!(r.free_pointer(ptr+4).is_err());
let mut read=vec![0;2*P];
r.file.read_exact_at(&mut read,0).unwrap();
assert_eq!(read[0],5);
assert!(read[1..P].iter().all(|b|*b==0));
assert_eq!(&read[P..],full);
let original=r.file.clone();
r.file=Arc::new(File::open("arena").unwrap());
assert!(r.free_pointer(ptr).is_err());
r.file=original;
FRESH.store(0,Relaxed);
assert_eq!(r.free_pointer(ptr).unwrap(),a);
let clears=FRESH.load(Relaxed);
r.file.read_exact_at(&mut read,0).unwrap();
assert!(read[..P].iter().all(|b|*b==0));
assert_eq!(&read[P..],full);
assert_eq!(r.free_pointer(addr).unwrap(),b);
assert_eq!(r.file.metadata().unwrap().len(),0);
eprintln!("copies={copies} clears={clears}");
assert_eq!((copies,clears),(0,0));
""")

    def test_loopers(self):
        arena(r"""
use LooperCommand::*;
let mut f=OpenFile::default();
f.set_max_threads(2);
for i in 1..=20 {f.looper_command(i,Enter);}
f.waiting(20,true);
assert!(!f.request_looper(1));
f.waiting(20,false);
VISITS.store(0,Relaxed);
assert!(f.request_looper(1));
let visits=VISITS.load(Relaxed);
assert!(!f.request_looper(2));
f.cancel_spawn();
assert!(f.request_looper(1));
f.looper_command(21,Register);
assert!(f.request_looper(21));
f.looper_command(22,Register);
f.looper_command(22,Exit);
assert!(!f.request_looper(21));
f.thread_exit(22);
assert!(f.request_looper(21));
eprintln!("visits={visits}");
assert_eq!(visits,20);
""")
