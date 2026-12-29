"""Exercise Linux interval indexes without mapping or starting guest threads."""
import re
import unittest
from textwrap import dedent

from .selecao import ROOT, pilot

MEMORY = ROOT / "src/subsystems/linux/memory"


def method(src, name):
    found = re.search(r"^    (?:pub\([^)]*\) )?fn " + name + r"\b.*?^    }", src, re.M | re.S)
    if not found:
        raise AssertionError(name)
    return re.sub(r"pub\([^)]*\) ", "", dedent(found.group()))


def pins():
    src = (MEMORY / "pins.rs").read_text()
    lookup = method((MEMORY / "mod.rs").read_text(), "mapping_at")
    body = lookup + "".join(method(src, name) for name in
                            ("pin_thread_mapping", "unpin_thread_mapping", "check_thread_backing",
                             "thread_position") if f"fn {name}(" in src)
    # Probe predicates in the original scans and binary searches. The
    # acceptance oracle below is never instrumented.
    body = body.replace(".find(|m| m.range.contains", ".find(|m| visit() && m.range.contains")
    body = body.replace(".any(|r| r.start", ".any(|r| visit() && r.start")
    body = body.replace(".partition_point(|m| ", ".partition_point(|m| visit() && ")
    body = body.replace(".partition_point(|r| ", ".partition_point(|r| visit() && ")
    return r"""
use std::{cell::Cell,ops::Range,sync::atomic::{AtomicUsize,Ordering::Relaxed}};
#[derive(Debug,PartialEq)] struct Pending(&'static str);
#[derive(PartialEq)] enum Backing{Anonymous,File}
struct Mapping{range:Range<usize>,backing:Backing}
#[derive(Default)] struct AddressSpace{
    owned:Vec<Mapping>,thread_mappings:Vec<Range<usize>>,checks:Cell<usize>,fault:Cell<usize>
}
static VISITS:AtomicUsize=AtomicUsize::new(0);
fn visit()->bool{VISITS.fetch_add(1,Relaxed);true}
const P:usize=16384;
fn fixture(n:usize)->AddressSpace{
    let mut space=AddressSpace::default();
    for i in 1..=n {
        let base=2*i*P;
        space.owned.push(Mapping{range:base..base+P,backing:Backing::Anonymous});
    }
    space
}
impl AddressSpace {
    fn accessible(&self,a:usize,n:usize,w:bool)->Result<bool,Pending>{
        assert!(w && (n==4 || n==16));
        self.checks.set(self.checks.get()+1);
        if self.fault.get()==a{return Err(Pending("protection"));}
        Ok(true)
    }
    fn atomic_word(&self,a:usize,w:bool)->Result<bool,Pending>{
        Ok(a%4==0 && self.accessible(a,4,w)?)
    }
    fn pin(&mut self,a:usize)->Result<Range<usize>,Pending>{
        self.pin_thread_mapping(a,a+16,a+32,a+32)
    }
""" + body + "\n}\n"


class ThreadPins(unittest.TestCase):
    def test_mapping_lookup(self):
        pilot(pins() + r"""
fn main(){
    let n=4096;
    let mut s=fixture(n);
    let base=n*2*P;
    s.owned[2].backing=Backing::File;
    let last=base+P;
    let r=s.pin_thread_mapping(last-16,base,last-4,last-4).unwrap();
    let visits=VISITS.swap(0,Relaxed);
    assert_eq!(r,base..last);assert_eq!(s.checks.get(),4);
    s.unpin_thread_mapping(&r);
    for a in [0,2*P,6*P,base-16,base,last,last+P] {
        let expected=s.owned.iter().find(|m|m.range.contains(&a)&&m.backing==Backing::Anonymous)
            .map(|m|m.range.clone());
        assert_eq!(s.pin(a).ok(),expected);
        if let Some(r)=expected{s.unpin_thread_mapping(&r);}
    }
    for (sp,tls,parent,child) in [
        (base+1,base,base,base),(base,base+1,base,base),(base,base,base+1,base),
        (base,base,last,base),(base,base,base,usize::MAX),(base,last,base,base)
    ] {assert!(s.pin_thread_mapping(sp,tls,parent,child).is_err());}
    s.fault.set(base+16);
    assert_eq!(s.pin(base),Err(Pending("protection")));
    assert!(s.thread_mappings.is_empty());
    println!("owned={visits}");
    assert!((1..=16).contains(&visits),"{visits} candidates");
}
""")

    def test_thread_reservations(self):
        pilot(pins() + r"""
fn main(){
    let mut s=fixture(256);
    let mut live=Vec::<Range<usize>>::new();
    for i in 0..256 {
        let base=(1+(i*73)%256)*2*P;
        let r=s.pin(base).unwrap();
        s.checks.set(0);
        assert!(s.pin(base).is_err());
        assert_eq!(s.checks.get(),4);
        live.push(r);
    }
    VISITS.store(0,Relaxed);
    assert!(s.check_thread_backing(&(514*P..515*P)).is_ok());
    let cost=VISITS.swap(0,Relaxed);
    let check=|s:&AddressSpace,live:&Vec<Range<usize>>|{
        for i in 1..515 {
            let a=i*P;
            for q in [a..a+P,a..a,a+6..a+6,a-1..a,a..a+4*P]{
                let conflict=live.iter().any(|r|r.start<q.end && q.start<r.end);
                assert_eq!(s.check_thread_backing(&q).is_err(),conflict);
            }
        }
    };
    check(&s,&live);
    s.unpin_thread_mapping(&(2*P..3*P-1));
    assert_eq!(s.thread_mappings.len(),256);
    for r in live.drain(0..128){s.unpin_thread_mapping(&r);}
    check(&s,&live);
    let first=s.pin(2*P).unwrap();live.push(first);
    check(&s,&live);
    println!("thread={cost}");
    assert!((1..=12).contains(&cost),"{cost} candidates");
    assert!(s.thread_mappings.windows(2).all(|w|w[0].end<=w[1].start));
    for r in live{s.unpin_thread_mapping(&r);}
    assert!(s.thread_mappings.is_empty());
}
""")

    def test_named_views(self):
        src = (MEMORY / "observation.rs").read_text()
        data = src[src.index("#[derive(Clone)]"):src.index("impl AddressSpace")]
        data = data.replace("pub(in crate::subsystems::linux) ", "")
        body = method(src,"views") + method(src,"describe_range")
        body += method((MEMORY / "mapping.rs").read_text(),"clear_names")
        body = body.replace("in &self.names {", "in self.names.iter().inspect(count) {")
        body = body.replace("self.names.iter().find(", "self.names.iter().inspect(count).find(")
        body = body.replace(
            "|(r, _)| r.end <= ", "|(r, _)| visit() && r.end <= ")
        body = body.replace("|(r, _)| r.start", "|(r, _)| {other(r);r.start}")
        body = body.replace("self.names.iter().collect", "self.names.iter().inspect(other).collect")
        body = body.replace("in &names[first..] {", "in names[first..].iter().inspect(other) {")
        pilot(r"""
use std::{alloc::{System,GlobalAlloc,Layout},ops::Range,os::unix::fs::MetadataExt,
    sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static ALLOC:AtomicUsize=AtomicUsize::new(0);
static OTHER:AtomicUsize=AtomicUsize::new(0);
fn other<T>(_:&T){OTHER.fetch_add(1,Relaxed);}
static VISITS:AtomicUsize=AtomicUsize::new(0);
fn count<T>(_:&T){visit();}
fn visit()->bool{VISITS.fetch_add(1,Relaxed);true}
struct Meter;
// SAFETY: preserve System allocation layout and pointers with a nonallocating counter.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self,l:Layout)->*mut u8 {
        ALLOC.fetch_add(1,Relaxed);unsafe{System.alloc(l)}
    }
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)}}
}
#[global_allocator]static M:Meter=Meter;
#[derive(Debug)]struct Pending;
fn host(_:std::io::Error)->Pending{Pending}
const PAGE_SIZE:usize=16;
#[derive(PartialEq)]enum ImagePurpose{Stack}
struct Page{address:usize,image:Option<(String,u64)>,purpose:ImagePurpose}
enum Backing{Anonymous,SharedReadOnlyFile,RecoveryIndex,PendingIndex{},SharedMemory{}}
enum ViewSource{File(std::fs::File),Index{key:(u64,u64),private_file:Option<()>}}
struct FileView{name:Vec<u8>,offset:u64,source:ViewSource}
struct Mapping{range:Range<usize>,backing:Backing,file:Option<FileView>}
#[derive(Default)]struct AddressSpace{owned:Vec<Mapping>,image:Vec<Page>,names:Vec<(Range<usize>,Vec<u8>)>}
mod platforms {pub mod memory{
    use super::super::*;
    pub struct Region{pub range:Range<usize>,pub protection:&'static str}
    pub fn protections(r:Range<usize>)->std::io::Result<[Region;2]>{
        if r.start==0{return Err(std::io::ErrorKind::Other.into());}
        let mid=r.len()/2;
        Ok([Region{range:0..mid,protection:"r--"},Region{range:mid..r.len(),protection:"rw-"}])
    }
}}
""" + data + "\nimpl AddressSpace {\n" + body + r"""
}
fn main(){
    let mut s=AddressSpace::default();
    s.owned.push(Mapping{range:16..144,backing:Backing::Anonymous,file:None});
    ALLOC.store(0,Relaxed);
    let rows=s.views().unwrap();
    let zero=ALLOC.swap(0,Relaxed);
    assert_eq!(rows.len(),2);
    s.names.push((192..208,b"x".to_vec()));
    ALLOC.store(0,Relaxed);
    assert_eq!(s.views().unwrap().len(),2);
    let one=ALLOC.swap(0,Relaxed);
    s.names[0].0=32..96;
    let split=s.views().unwrap();
    assert_eq!(split.len(),4);
    assert_eq!(split[1].range,32..80);
    assert_eq!(split[2].range,80..96);
    assert_eq!(split[2].name,b"[anon:x]");
    s.names.clear();
    s.owned.clear();
    for i in 1..=128 {
        let a=i*128;
        s.owned.push(Mapping{range:a..a+128,backing:Backing::RecoveryIndex,file:Some(FileView{
            name:b"/file".to_vec(),offset:50,source:ViewSource::Index{key:(16,9),private_file:None}
        })});
    }
    s.owned.reverse();
    for i in 1..=128{
        let a=i*128;
        s.names.push((a+16..a+96,b"x".to_vec()));
        s.names.push((a+96..a+112,b"x".to_vec()));
    }
    s.clear_names(&(160..176));
    s.names.push((160..176,b"y".to_vec()));
    s.names.reverse();
    VISITS.store(0,Relaxed);
    OTHER.store(0,Relaxed);
    let rows=s.views().unwrap();
    let cost=VISITS.load(Relaxed);
    let all=cost+OTHER.load(Relaxed);
    let mut expected=Vec::new();
    for i in 1..=128{
        let a=i*128;
        for (start,prot) in [(a,"r--"),(a+64,"rw-")]{
            let end=start+64;
            let mut points=vec![start,end];
            for (r,_) in &s.names {
                points.extend([r.start,r.end].into_iter().filter(|p|start<*p&&*p<end));
            }
            points.sort();points.dedup();
            for w in points.windows(2){
                let named=s.names.iter().find(|(r,_)|r.contains(&w[0]));
                let (name,offset)=match named {
                    Some((_,name))=>([b"[anon:".as_slice(),name,b"]"].concat(),50),
                    None=>(b"/file".to_vec(),50+(w[0]-a) as u64)
                };
                expected.push((w[0]..w[1],prot,name,offset));
            }
        }
    }
    assert_eq!(rows.len(),expected.len());
    for (r,(range,prot,name,offset)) in rows.into_iter().zip(expected) {
        assert_eq!((r.range,r.protection.as_str(),r.name,r.offset),(range,prot,name,offset));
        assert_eq!((r.shared,r.dev,r.inode),(true,16,9));
    }
    s.owned[0].range=0..16;
    assert!(s.views().is_err());
    println!("zero={zero} one={one} probes={cost} total={all}");
    assert_eq!((zero,one),(3,3));
    // Include comparisons during sorting and visits during emission too.
    assert!((1..=3000).contains(&cost),"{cost} probes");
    assert!(all<128*128 && all>cost,"{all} total visits");
}
""")
