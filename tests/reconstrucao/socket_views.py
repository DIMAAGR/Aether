"""Inert ABI and formatting probes. Never open a socket or inspect host interfaces."""
import struct
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot


LINUX = ROOT / "src/subsystems/linux"
METER = FRESH_COUNTER.replace(
    "unsafe { System.realloc(ptr, layout, size) }",
    "GROW.fetch_add(1, Relaxed); unsafe { System.realloc(ptr, layout, size) }",
) + r"""
static GROW: AtomicUsize = AtomicUsize::new(0);
fn costs() -> (usize,usize) { (FRESH.swap(0,Relaxed), GROW.swap(0,Relaxed)) }
"""


def reference(family):
    """Fixed IPv4/IPv6 records, including each expected padding byte."""
    records = []
    for index, label, scope, v4, v6 in [
        (1, b"lo\0", 254, [127, 0, 0, 1], bytes(15)+b"\1"),
        (2, b"eth0\0", 0, [192, 0, 2, 1], b"\x20\x01\x0d\xb8"+bytes(12)),
    ]:
        if family in (0, 2):
            addr = bytes(v4)
            payload = struct.pack("<BBBBI", 2, 8 if index == 1 else 24, 128, scope, index)
            payload += struct.pack("<HH4sHH4sHH", 8, 1, addr, 8, 2, addr, len(label)+4, 3)
            payload += label.ljust(4 if index == 1 else 8, b"\0")
            records.append(struct.pack("<IHHII", 16+len(payload), 20, 2, 0xffffffff, 0)+payload)
        if family in (0, 10):
            records.append(struct.pack("<IHHIIBBBBIHH16s", 44, 20, 2, 0xffffffff, 0, 10,
                                       128 if index == 1 else 64, 128, scope, index, 20, 1, v6))
    return list(b"".join(records))


class SocketViews(unittest.TestCase):
    def test_route_dump(self):
        source = (LINUX / "sockets/netlink.rs").read_text()
        functions = source[source.index("const LOOPBACK"):source.index("pub(in crate::subsystems::linux) fn interface")]
        checks = "".join(f"check({fam}, &{reference(fam)});\n" for fam in (0, 2, 10, 99))
        pilot(METER + r"""
use std::net::{IpAddr,Ipv4Addr,Ipv6Addr};
struct LocalAddress { ip: IpAddr, prefix: u8 }
mod inet {
    pub fn socket_address(addr:&std::net::SocketAddr) -> [u8;16] {
        let std::net::IpAddr::V4(ip)=addr.ip() else {panic!()};
        let mut bytes=[0;16]; bytes[0]=2; bytes[4..8].copy_from_slice(&ip.octets()); bytes
    }
}
""" + functions.replace("pub(super) ", "") + function(source, "ask") + r"""
fn network() -> Vec<LocalAddress> {
    vec![LocalAddress{ip:"192.0.2.1".parse().unwrap(),prefix:24},
         LocalAddress{ip:"2001:db8::".parse().unwrap(),prefix:64}]
}
fn check(family:u8, expected:&[u8]){
    let mut request=[0u8;17];request[4]=22;request[8..12].fill(255);request[16]=family;
    let mut reads=0;
    let data=network();
    costs();
    let result=answer(&request,||{reads+=1; data}).unwrap();
    let cost=costs();
    assert_eq!(reads,1);
    assert_eq!(result.len(),2);
    assert_eq!(result[0],expected);
    assert_eq!(result[1],[20,0,0,0,3,0,2,0,255,255,255,255,0,0,0,0,0,0,0,0]);
    if family==0 { BASE.store(cost.0,Relaxed); println!("dump={cost:?}"); }
}
static BASE:AtomicUsize=AtomicUsize::new(0);
fn main(){
""" + checks + r"""
    let mut req=[0u8;16];
    assert_eq!(answer(&req[..15],||panic!()),Err(-22));
    req[4]=18;assert_eq!(answer(&req,||panic!()),Err(-13));
    req[4]=26;
    let err=answer(&req,||panic!()).unwrap();
    assert_eq!(err.len(),1);
    assert_eq!(err[0][..20],[36,0,0,0,2,0,0,0,0,0,0,0,0,0,0,0,161,255,255,255]);
    assert_eq!(&err[0][20..],&req);
    req[4]=22;assert_eq!(answer(&req,Vec::new).unwrap()[0].len(),92);
    let mut name=[0u8;40];name[..4].copy_from_slice(b"eth0");
    assert_eq!(ask(0x8927,&mut name,||panic!()),-13);
    assert_eq!(ask(0x89ff,&mut name,||panic!()),-25);
    assert_eq!(ask(0x8915,&mut name,Vec::new),-19);
    assert_eq!(ask(0x8915,&mut name,||{let mut v=network(); v.remove(0);v}),-99);
    let mut data=network();data.reverse();data.push(LocalAddress{ip:"192.0.2.2".parse().unwrap(),prefix:0});
    costs();
    assert_eq!(ask(0x8915,&mut name,||data),0);
    let io=costs();
    assert_eq!(name[20..24],[192,0,2,1]);
    let mut lo=[0u8;40];lo[..2].copy_from_slice(b"lo");
    assert_eq!(ask(0x8913,&mut lo,||panic!()),0);
    let mut queried=false;
    assert_eq!(ask(0x8915,&mut lo,||{queried=true;vec![]}),0);
    assert!(queried);assert_eq!(lo[20..24],[127,0,0,1]);
    println!("ioctl={io:?}");
    assert!(BASE.load(Relaxed)<=3);
    assert_eq!(io,(0,0));
}
""")

    def test_proc_lines(self):
        source = (LINUX / "procfs.rs").read_text()
        pilot(METER + r"""
use std::io::Write;
#[derive(Debug,PartialEq)] struct Pending(&'static str);
struct AddressSpace(Option<usize>);
impl AddressSpace{
    fn initial_sp(&self)->Option<usize>{self.0}
    fn virtual_size(&self)->usize{usize::MAX}
}
enum Node {TaskStat(i32)}
mod platforms {pub mod process {pub fn pid()->i32{1234}}}
mod threads {
    use super::*;
    pub static READS:AtomicUsize=AtomicUsize::new(0);
    pub fn cpu_ticks(tid:i32)->Option<(u64,u64,u8)>{
        assert_eq!(tid,77);
        match READS.fetch_add(1,Relaxed) {
            0=>Some((0,0,b'R')),
            1=>Some((u64::MAX,456,b'S')),
            2=>Some((12,1,b'R')),
            _=>None,
        }
    }
    pub fn attached_count()->usize{usize::MAX}
}
mod runtime{
    pub fn process_name()->[u8;16]{*b"a)\xff\0xxxxxxxxxxxx"}
}
""" + source[source.index("fn stat("):source.index("fn maps(")] + r"""
fn expected(id:i32,state:u8,values:&[(usize,u64)])->Vec<u8>{
    let mut row=format!("{id} (").into_bytes();
    row.extend_from_slice(b"a)\xff) ");row.push(state);
    for i in 4..=52 {
        let x=values.iter().find(|(n,_)|*n==i).map_or(0,|(_,val)|*val);
        row.push(b' ');row.extend_from_slice(x.to_string().as_bytes());
    }
    row.push(10);row
}
fn main(){
    assert!(stat(&AddressSpace(None)).is_err());
    let m=u64::MAX;
    costs();
    let process=stat(&AddressSpace(Some(usize::MAX))).unwrap();
    let a=costs();
    assert_eq!(process,expected(1234,b'R',&[(20,m),(23,m),(25,m),(28,m)]));
    assert!(task_stat(b"77x/stat").is_none());
    assert!(matches!(task_stat(b"77/stat"),Some(Node::TaskStat(77))));
    costs();
    let first=task(77).unwrap();
    let b=costs();
    assert_eq!(first,expected(77,b'S',&[(14,m),(15,456),(20,m)]));
    assert_eq!(task(77).unwrap(),expected(77,b'R',&[(14,12),(15,1),(20,m)]));
    assert_eq!(task(77),Err(Pending("procfs: thread encerrada")));
    println!("process={a:?} task={b:?}");
    assert_eq!((a,b),((1,0),(1,0)));
}
""")

    def test_visual_rows(self):
        source = (LINUX / "scan_io/visual.rs").read_text()
        source = source[source.index("use std::"):source.index("#[test]")]
        pilot(METER + r"""
use std::io;
#[derive(Default)]
struct Counts {reads:AtomicU64,bytes:AtomicU64,maps:AtomicU64,mapped:AtomicU64}
impl Counts{fn record(&self,_:usize,_:bool){panic!()}}
mod shared {pub mod algorithms {pub mod digest {
    pub fn sha256_hex(name:&[u8])-> &'static str {
        assert_eq!(name,b"private.so");
        "digest"
    }
}}}
struct Sink {rows:Vec<Vec<u8>>,fault:bool}
static OUTPUT: std::sync::Mutex<Sink>=std::sync::Mutex::new(Sink{rows:Vec::new(),fault:false});
fn stderr()-> &'static std::sync::Mutex<Sink>{&OUTPUT}
impl Sink {
    fn write_all(&mut self,data:&[u8])->io::Result<()>{
        assert_eq!(data.last(),Some(&10));
        assert_eq!(data.iter().filter(|&&b|b==10).count(),1);
        let mut row=Vec::with_capacity(data.len());
        let partial=self.fault&&self.rows.len()==1;
        row.extend_from_slice(if partial{&data[..5]}else{data});
        self.rows.push(row);
        if partial {Err(io::ErrorKind::BrokenPipe.into())} else {Ok(())}
    }
}
""" + source.replace("pub(in crate::subsystems::linux) ", "").replace("pub(super) ", "")
              .replace("std::io::stderr().lock()", "stderr().lock().unwrap()")
              .replace("Iterator<Item = String>", "Iterator<Item = &'static str>") + r"""
fn main(){
    sample(1,b"visual: observing ");
    enable([&b"private.so"[..],b"a.jar"].into_iter(),"");
    let jar=&INDEX.get().unwrap()[b"a.jar".as_slice()];
    jar.opens.store(2,Relaxed);jar.first_ns.store(10,Relaxed);jar.repeat_ns.store(20,Relaxed);
    sample(2,b"visual: observing ");
    sample(1,b"visual: observing");
    assert!(OUTPUT.lock().unwrap().rows.is_empty());
    let mut high=0;
    for (stage,partial) in [("observing",false),("destroyed",false),("destroyed",true)] {
        let destroyed=stage=="destroyed";
        let mut sink=OUTPUT.lock().unwrap();
        sink.rows=Vec::with_capacity(6);sink.fault=partial;
        drop(sink);
        costs();
        if destroyed { sample(1,b"visual: destroyed finishing yes"); }
        else { sample(1,b"visual: observing now"); }
        let (alloc,growth)=costs();
        let mut expected=vec![format!("visual-jars {stage} 1 1 10 20\n")];
        if destroyed {expected.push(if partial{"visua"}else{"visual-idle-dso digest\n"}.into());}
        for (group,counts) in [("hwui","0 0 0 0 0 0 0 0 0"),("dso","1 0 0 0 0 0 0 0 0"),
            ("jar","1 1 0 0 2 0 0 0 0"),("dex","0 0 0 0 0 0 0 0 0")] {
            expected.push(format!("visual-io {stage} {group} {counts}\n"));
        }
        let sink=OUTPUT.lock().unwrap();
        assert_eq!(sink.rows,expected.into_iter().map(String::into_bytes).collect::<Vec<_>>());
        let fresh=alloc-sink.rows.len();
        println!("{stage} fresh={fresh} growth={growth}");
        high=high.max(fresh);
    }
    assert_eq!(high,1);
}
""")

    def test_control_padding(self):
        source = (LINUX / "sockets/rights.rs").read_text()
        pilot(METER + r"""
fn read_u64(buffer:&[u8],offset:usize)->u64 {
    u64::from_le_bytes(buffer[offset..offset+8].try_into().unwrap())
}
mod rights {
""" + source[source.index("pub(super) const HEADER"):source.index("pub(super) const LIMIT")]
              + function(source, "encode") + function(source, "decode") + r"""
}
fn main() {
    let mut growth=0;
    for n in 0..=64 {
        let ids:Vec<i32>=(0..n).map(|i|if i==0 {i32::MAX} else {i}).collect();
        let len=16+4*ids.len();
        for capacity in len..=len+8 {
            costs();
            let bytes=rights::encode(&ids,capacity);
            let (fresh,grow)=costs();
            growth+=grow;
            if n==0 {assert!(bytes.is_empty());assert_eq!(fresh,0);continue;}
            assert_eq!(fresh,1);
            assert_eq!(bytes.len(),((len+7)&!7).min(capacity));
            assert_eq!(read_u64(&bytes,0) as usize,len);
            assert_eq!(&bytes[8..16],&[1,0,0,0,1,0,0,0]);
            assert!(bytes[len..].iter().all(|x|*x==0));
            assert_eq!(rights::decode(&bytes).as_ref(),Some(&ids));
            assert!(rights::decode(&bytes[..len-1]).is_none());
        }
    }
    let mut bytes=rights::encode(&[1],24);
    bytes.push(0);assert!(rights::decode(&bytes).is_none());
    bytes.pop();bytes[8]=2;assert!(rights::decode(&bytes).is_none());
    println!("growth={growth}");assert_eq!(growth,0);
}
""")
