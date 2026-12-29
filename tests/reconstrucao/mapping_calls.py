"""AET-241. No VM, host files or executable pages. Count only the measured calls."""
import re
import unittest

from .allocations import FRESH_COUNTER
from .linux_memory import LINUX, method
from .selecao import function, pilot

MEMORY = LINUX / "memory"
DATA = FRESH_COUNTER.replace("unsafe { System.realloc", "GROW.fetch_add(1, Relaxed); unsafe { System.realloc") + r"""
use std::{ops::Range, sync::Arc};
static GROW:AtomicUsize=AtomicUsize::new(0);
static VISITS:AtomicUsize=AtomicUsize::new(0);
fn visit(){VISITS.fetch_add(1,Relaxed);}
fn reset(){FRESH.store(0,Relaxed); GROW.store(0,Relaxed); VISITS.store(0,Relaxed);}
fn costs()->(usize,usize){(FRESH.load(Relaxed),GROW.load(Relaxed))}
#[derive(Clone,Copy,PartialEq,Debug)]
enum Backing{Plain,BinderReceiver,PendingIndex{backed:u64},RecoveryIndex,ReadOnlyIndex,
             ExecutableFile,Relro{sealed:bool},SharedMemory{}}
#[derive(Clone,Copy,PartialEq)]
enum IndexFormat{Wal,IcingArray{}}
#[derive(Clone)]
struct Pin{format:IndexFormat,end:u64}
#[derive(Clone)]
enum ViewSource{Index{_pin:Pin,private_file:Option<()>}}
#[derive(Clone)]
struct FileView{offset:u64,source:ViewSource,credit:Arc<()>}
type Reservation=();
struct Mapping{range:Range<usize>, backing:Backing, aux:Option<Arc<Reservation>>, file:Option<FileView>}
struct Page{address:usize}
#[derive(Default)]
struct AddressSpace{owned:Vec<Mapping>, names:Vec<(Range<usize>,Vec<u8>)>,image:Vec<Page>}
fn row(range:Range<usize>,backing:Backing)->Mapping{Mapping{range,backing,aux:None,file:None}}
fn index(offset:u64,credit:Arc<()>)->FileView{
    FileView{offset,credit,source:ViewSource::Index{_pin:Pin{format:IndexFormat::IcingArray{},end:128},private_file:None}}
}
"""


def fixture(*methods, sync=False):
    src = (MEMORY / "mapping.rs").read_text()
    body = "\n".join(method(src, name) for name in methods)
    extra = ""
    if sync:
        advice = (MEMORY / "syscalls/advice.rs").read_text().replace("pub(in crate::subsystems::linux) ", "")
        root = (MEMORY / "mod.rs").read_text()
        extra = function((MEMORY / "syscalls/mod.rs").read_text(), "page_align")
        body += method(advice, "msync_probe") + method(root, "mapping_at") + method(root, "owns_page")
    # Count candidate visits and binary-search comparisons in the same logical unit.
    body = re.sub(r"(self\s*\.owned(?:\[first\.\.\])?\s*\.iter\(\))", r"\1.inspect(|_|visit())", body)
    body = body.replace("in &self.owned {", "in self.owned.iter().inspect(|_|visit()) {")
    body = body.replace("in &self.owned[first..] {", "in self.owned[first..].iter().inspect(|_|visit()) {")
    body = body.replace("|m| m.range.end <=", "|m| {visit(); m.range.end} <=")
    return DATA + extra + "impl AddressSpace{\n" + body + "\n}"


class MappingCalls(unittest.TestCase):
    def test_fragments(self):
        pilot(fixture("remove", "insert", "clear_names") + r"""
fn main(){
    let mut worst=(0,0);
    for a in 0..22 {for b in a+1..=22 {
        let mut s=AddressSpace::default();
        s.owned.reserve(8);
        let credit=Arc::new(());
        let aux=Arc::new(());
        let mut expected=vec![];
        for r in [11..18,1..6,6..9] {
            s.insert(r.clone(),Backing::Plain,Some(aux.clone()),Some(index(100,credit.clone())));
            if r.start<a {expected.push((r.start..r.end.min(a),100));}
            if r.end>b {expected.push((r.start.max(b)..r.end,100+b.saturating_sub(r.start) as u64));}
        }
        expected.sort_by_key(|e|e.0.start);
        reset();s.remove(&(a..b));worst=worst.max(costs());
        assert_eq!(Arc::strong_count(&credit),1+expected.len());
        assert_eq!(Arc::strong_count(&aux),1+expected.len());
        for m in &s.owned {
            assert!(Arc::ptr_eq(&credit,&m.file.as_ref().unwrap().credit));
            assert!(Arc::ptr_eq(&aux,m.aux.as_ref().unwrap()));
            assert_eq!(m.backing,Backing::Plain);
        }
        assert_eq!(s.owned.iter().map(|m|(m.range.clone(),m.file.as_ref().unwrap().offset)).collect::<Vec<_>>(),expected);
    }}
    assert_eq!(worst,(0,0));
}
""")

    def test_names(self):
        pilot(fixture("clear_names") + r"""
fn main(){
    let mut worst=(0,0);let mut residual=0;
    for n in 0..=3 {for a in 0..22 {for b in a+1..=22 {
        let mut s=AddressSpace::default();
        if n>0{s.names.reserve(4);}
        let mut expected=vec![];let mut copies=0;
        for (r,value) in [(11..18,vec![255]),(1..6,vec![]),(6..9,vec![1,2])].into_iter().take(n){
            if r.start<a {expected.push((r.start..r.end.min(a),value.clone()));}
            if r.end>b {expected.push((r.start.max(b)..r.end,value.clone()));}
            copies+=usize::from(r.start<a && b<r.end && !value.is_empty());
            s.names.push((r,value));
        }
        reset();s.clear_names(&(a..b));let (fresh,grow)=costs();
        worst=worst.max((fresh.abs_diff(copies),grow));
        assert_eq!(s.names,expected);
        if s.names.is_empty(){residual=residual.max(s.names.capacity());}
    }}}
    assert_eq!((worst,residual),((0,0),0));
}
""")

    def test_queries(self):
        pilot(fixture("mapped_prefix","overlaps_immutable_file") + r"""
fn main(){
    use Backing::*;
    let mut s=AddressSpace::default();
    for (i,kind) in [Plain,BinderReceiver,PendingIndex{backed:1},RecoveryIndex,ReadOnlyIndex,
        ExecutableFile,Relro{sealed:false},Relro{sealed:true}].into_iter().enumerate(){
        let a=i*3+i/2;
        s.owned.push(row(a..a+3,kind));
    }
    for a in 0..31{for b in a+1..=31{
        let mut prefix=a;
        while prefix<b && s.owned.iter().any(|m|m.range.contains(&prefix)){prefix+=1;}
        let protected=(a..b).any(|x| s.owned.iter().any(|m|m.range.contains(&x)
                        && !matches!(m.backing,Plain|Relro{sealed:false})));
        assert_eq!(s.mapped_prefix(&(a..b)),prefix);
        assert_eq!(s.overlaps_immutable_file(&(a..b)),protected);
    }}
    s.owned=(0..4096).map(|i|row(i..i+1,Plain)).collect();
    reset();assert_eq!(s.mapped_prefix(&(4095..4096)),4096);let p=VISITS.load(Relaxed);
    reset();assert!(!s.overlaps_immutable_file(&(4095..4096)));let i=VISITS.load(Relaxed);
    println!("prefix={p} immutable={i}");
    assert!((1..=16).contains(&p)&&(1..=16).contains(&i),"{p} {i}");
}
""")

    def test_sync(self):
        pilot(fixture(sync=True) + r"""
const PAGE_SIZE:usize=16384;
const EINVAL:i64=22;
const ENOMEM:i64=12;
#[derive(Debug,PartialEq)]
struct Pending(&'static str);
static CALLS:std::sync::Mutex<Vec<(usize,usize)>>=std::sync::Mutex::new(Vec::new());
mod file{
    pub unsafe fn sync_shared(start:usize,size:usize)->Result<(),()>{
        super::CALLS.lock().unwrap().push((start,size));
        if start==0{Err(())}else{Ok(())}
    }
}
fn main(){
    use Backing::*;
    let p=PAGE_SIZE;
    let mut s=AddressSpace::default();
    let args=|at:usize,n:u64,f:u64|[at as u64,n,f,0,0,0];
    s.owned=(0..4096).map(|i|row(i*p..(i+1)*p,SharedMemory{})).collect();
    let a=4095*p;
    s.image.push(Page{address:a+p});
    assert_eq!(s.msync_probe(args(1,1,4)),Ok(-22));
    assert_eq!(s.msync_probe(args(p,u64::MAX,4)),Ok(-12));
    assert_eq!(s.msync_probe(args(a,1,1)),Ok(0));
    assert_eq!(s.msync_probe(args(a,p as u64+1,4)),Ok(-12));
    reset();assert_eq!(s.msync_probe(args(a,p as u64+1,0)),Ok(0));let zero=VISITS.load(Relaxed);
    assert_eq!(s.msync_probe(args(a,2*p as u64+1,0)),Ok(-12));
    assert_eq!(s.msync_probe(args(0,1,4)),Ok(-5));
    assert_eq!(s.msync_probe(args(a,1,4)),Ok(0));
    let last=&mut s.owned[4095];last.backing=PendingIndex{backed:22};last.file=Some(index(20,Arc::new(())));
    assert!(s.msync_probe(args(a,2,1)).is_err());
    assert_eq!(s.msync_probe(args(a,3,4)),Ok(-22));
    reset();assert_eq!(s.msync_probe(args(a,2,4)),Ok(0));let sync=VISITS.load(Relaxed);
    s.owned[4095].backing=RecoveryIndex;
    s.owned[4095].file.as_mut().unwrap().offset=u64::MAX;
    assert_eq!(s.msync_probe(args(a,2,4)),Ok(-22));
    let f=s.owned[4095].file.as_mut().unwrap();f.offset=0;
    let ViewSource::Index{_pin,..}=&mut f.source;_pin.format=IndexFormat::Wal;
    assert!(s.msync_probe(args(a,2,4)).is_err());
    let ViewSource::Index{private_file,_pin}=&mut s.owned[4095].file.as_mut().unwrap().source;
    _pin.format=IndexFormat::IcingArray{};
    *private_file=Some(());
    assert!(s.msync_probe(args(a,2,4)).is_err());
    assert_eq!(*CALLS.lock().unwrap(),[(0,p),(a,p),(a,2)]);
    println!("zero={zero} sync={sync}");
    assert!((1..=30).contains(&zero)&&(1..=15).contains(&sync),"{zero} {sync}");
}
""")
