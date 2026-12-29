"""Exercise descriptor table operations with local, inert resources."""
import unittest

from .selecao import ROOT, pilot


def probe(case):
    base = ROOT / "src/subsystems/linux/descriptors"
    parent = (base / "mod.rs").read_text()

    def leaf(name):
        # The synthetic table owns the methods directly, one level higher.
        return (base / f"{name}.rs").read_text().replace(
            "pub(in super::super)", "pub(super)").replace("super::super::", "super::")

    opening, io = leaf("opening"), leaf("io")
    src = ""
    for table, first, last in (
        (opening, "pub(super) fn unix_connect_token(", "pub(super) fn publish_packet_pair("),
        (opening, "pub(super) fn connect_stream_endpoint(", "pub(super) fn publish_observer("),
        (parent, "fn next_fd(", "\n}\n"),
        (opening, "pub(super) fn transferable_file(", "pub(super) fn grant_binder_file("),
        (opening, "pub(super) fn publish_transferred(", "/// A file of the host"),
        (io, "pub(super) fn writable_document(", "pub(super) fn pipe_end("),
        (io, "pub(super) fn resolve_io(", "pub(super) fn available("),
    ):
        i = table.index(first)
        src += table[i:table.index(last, i)] + "\n"
    pilot(FRAME + src + '\n}\n}\nuse table::*;\nfn main(){\n' + case + '\n}')


FRAME = r'''
use std::{collections::BTreeMap,fs::File,sync::{Arc,atomic::{AtomicUsize, Ordering::Relaxed}}};
#[derive(Debug)] struct Pending(&'static str);
const EBADF:i64=9;
const OPEN_FILES:i32=128;
const O_LARGEFILE:u32=0o400000;
const O_PATH:u32=0o10000000;
static QUERIES:AtomicUsize=AtomicUsize::new(0);
static VISITS:AtomicUsize=AtomicUsize::new(0);
fn queries()->usize{QUERIES.swap(0,Relaxed)}
struct UnconnectedUnix{shutdown:AtomicUsize}
fn token()->Arc<UnconnectedUnix>{Arc::new(UnconnectedUnix{shutdown:AtomicUsize::new(0)})}
struct Endpoint(u8);
struct PacketStream;
mod inet {pub struct Socket;}
mod memory {
    use super::*;
    pub struct FileMapping {
        pub file:Arc<File>,pub name:Arc<[u8]>,pub relro:Option<usize>,pub late:Option<u32>
    }
    pub enum MappingSource {Binder(Arc<()>), SharedMemory(Arc<()>), ApkSnapshot(bool),
                            File(FileMapping), Recovery, Data}
}
struct FileResource{
    file:Arc<File>,owner:Option<()>,observed_inode:Option<()>,system_mode:Option<()>,
    private_mode:Option<u32>,sealed:Option<()>,transferable:bool,volume:Option<()>,
}
impl FileResource{fn in_volume(&self)->bool {self.volume.is_some()}}
enum Content{
    File(FileResource), UnconnectedUnix(Arc<UnconnectedUnix>), UnixStream(Arc<Endpoint>),
    UnixPackets(Arc<PacketStream>), Inet(Arc<inet::Socket>), Binder(Arc<()>,()), SharedMemory(Arc<()>)
}
struct Descriptor{content:Content,offset:u64,name:Vec<u8>,status_flags:u32,cloexec:bool}
fn entry(content:Content)->Descriptor{
    Descriptor{content,offset:0,name:vec![],status_flags:0,cloexec:false}
}
#[derive(Default)]
struct Table(BTreeMap<i32, Descriptor>);
impl Table {
    fn insert(&mut self, fd:i32,d:Descriptor){assert!(self.0.insert(fd,d).is_none())}
    fn range(&self,b:std::ops::RangeFrom<i32>)->impl Iterator<Item=(&i32,&Descriptor)>{
        self.0.range(b).inspect(|_|{VISITS.fetch_add(1,Relaxed);})
    }
    fn get(&self,n:&i32)->Option<&Descriptor>{QUERIES.fetch_add(1,Relaxed); self.0.get(n)}
    fn get_mut(&mut self,n:&i32)->Option<&mut Descriptor>{QUERIES.fetch_add(1,Relaxed); self.0.get_mut(n)}
}
fn files(n:usize)->Vec<File>{(0..n).map(|_|File::open("pilot.rs").unwrap()).collect()}
mod table{
use super::*;
#[derive(Default)]
pub struct Descriptors{
    pub(super) opened: Table, pub(super) property_endpoint: Option<Endpoint>,
    pub(super) relro:BTreeMap<Vec<u8>,usize>,pub(super) late_code:BTreeMap<Vec<u8>,u32>,
}
impl Descriptors{
    fn close(&mut self,n:i32){assert!(self.opened.0.remove(&n).is_some())}
    fn resource(&self,n:i32)->Option<&FileResource>{
        match &self.opened.get(&n)?.content {Content::File(f)=>Some(f),_=>None}
    }
    fn apk_snapshot(&self,_:i32)->bool{true}
    fn recovery_mapping(&self,n:i32)->Option<memory::MappingSource>{
        (n==3).then_some(memory::MappingSource::Recovery)
    }
    fn data_mapping(&self,_:i32)->Option<memory::MappingSource>{Some(memory::MappingSource::Data)}
'''


class DescriptorTable(unittest.TestCase):
    def test_lookup(self):
        probe(r'''
use memory::MappingSource::*;
let mut t=Descriptors::default();
t.publish_transferred(files(2),false).unwrap();
t.opened.0.get_mut(&3).unwrap().status_flags=1;
queries();
let file=t.writable_document(3).unwrap();
let writes=queries();
assert!(Arc::ptr_eq(&file,&t.resolve_io(3).unwrap()));
let reads=queries();
assert!(matches!(t.mapping_source(3),Some(File(m)) if Arc::ptr_eq(&file,&m.file)));
let maps=queries();
assert!(t.writable_document(4).is_none());
assert!(t.mapping_source(1).is_none());
t.opened.0.get_mut(&3).unwrap().status_flags=O_PATH;
assert!(t.resolve_io(3).is_none() && t.mapping_source(3).is_none());
for n in [3,4] {
    let d=t.opened.0.get_mut(&n).unwrap();
    d.status_flags=0;
    if let Content::File(f)=&mut d.content {
        f.transferable=false;f.volume=Some(());f.private_mode=Some(0);
    }
}
assert!(matches!(t.mapping_source(3),Some(Recovery)));
assert!(matches!(t.mapping_source(4),Some(Data)));
t.opened.0.get_mut(&3).unwrap().name=b"/data/app/a.apk".to_vec();
assert!(matches!(t.mapping_source(3),Some(ApkSnapshot(true))));
t.opened.insert(5,entry(Content::Binder(Arc::new(()),())));
t.opened.insert(6,entry(Content::SharedMemory(Arc::new(()))));
assert!(matches!(t.mapping_source(5),Some(Binder(_))));
assert!(matches!(t.mapping_source(6),Some(SharedMemory(_))));
println!("lookups={writes},{reads},{maps}");
assert_eq!((writes,reads,maps),(1,1,1));
''')

    def test_connect(self):
        probe(r'''
let mut t=Descriptors::default();
let a=token();
t.property_endpoint=Some(Endpoint(7));
assert_eq!(t.connect_stream_endpoint(5,&a,None).unwrap(),-9);
for fd in 5..=8 {t.opened.insert(fd,entry(Content::UnconnectedUnix(a.clone())))}
let wrong=token();
assert_eq!(t.connect_stream_endpoint(5,&wrong,None).unwrap(),-9);
assert_eq!(t.connect_packets(6,&wrong,PacketStream).unwrap(),-9);
assert_eq!(t.become_server(7,&wrong,inet::Socket),-9);
a.shutdown.store(1,Relaxed);
assert!(t.connect_packets(6,&a,PacketStream).is_err());
assert!(t.connect_stream_endpoint(5,&a,None).is_err());
assert_eq!(t.property_endpoint.as_ref().unwrap().0,7);
queries();
assert_eq!(t.become_server(7,&a,inet::Socket),0);
let server=queries();
a.shutdown.store(0,Relaxed);
assert_eq!(t.connect_stream_endpoint(5,&a,None).unwrap(),0);
let stream=queries();
assert_eq!(t.connect_packets(6,&a,PacketStream).unwrap(),0);
let packet=queries();
assert!(matches!(&t.opened.0[&5].content,Content::UnixStream(p) if p.0==7));
assert_eq!(t.connect_stream_endpoint(8,&a,None).unwrap(),-2);
assert_eq!(t.connect_packets(5,&a,PacketStream).unwrap(),-106);
assert_eq!(t.become_server(6,&a,inet::Socket),-106);
assert_eq!(t.connect_stream_endpoint(7,&a,None).unwrap(),-106);
println!("lookups={server},{stream},{packet}");
assert_eq!((server,stream,packet),(1,1,1));
''')

    def test_batch(self):
        probe(r'''
let mut t=Descriptors::default();
assert_eq!(t.publish_transferred(files(0),true),Some(vec![]));
for n in 0..100 {t.opened.insert(n,entry(Content::SharedMemory(Arc::new(()))))}
VISITS.store(0,Relaxed);
assert_eq!(t.publish_transferred(files(25),true),Some((100..125).collect()));
let work=VISITS.load(Relaxed);
for n in 100..125{
    let e=&t.opened.0[&n];assert!(e.cloexec);assert_eq!(e.offset,0);
    assert_eq!(e.status_flags,O_LARGEFILE);
    assert_eq!(e.name,format!("fd:[{n}]").as_bytes());
}
for n in [3,56,101] {t.opened.0.remove(&n);}
assert_eq!(t.publish_transferred(files(7),false),None);
assert_eq!(t.opened.0.len(),122);
assert_eq!(t.publish_transferred(files(6),false),Some(vec![3,56,101,125,126,127]));
assert!(!t.opened.0[&101].cloexec);
assert!(t.publish_transferred(files(1),true).is_none());
println!("visited={work}");
assert_eq!(work,97);
''')
