"""Admin operations with deterministic inputs. No actual commands or journals."""
import re
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot

ADMIN = ROOT / "interfaces/admin/src"


def src(name):
    return (ADMIN / (name+".rs")).read_text().replace("pub fn ", "fn ")


COUNTER = r"""
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static N:AtomicUsize=AtomicUsize::new(0);
"""


class AdminCalls(unittest.TestCase):
    def test_capture(self):
        counter = FRESH_COUNTER.replace("FRESH.fetch_add(1, Relaxed);",
                                        "if layout.size()>=65536 { FRESH.fetch_add(1, Relaxed); }")
        pilot(counter + function(src("journal"),"clean") + function(src("actions"),"capture") + r"""
use std::io;
struct Command;
struct Stdio;
struct Status(bool);
struct Out{status:Status,stdout:Vec<u8>,stderr:Vec<u8>}
static NEXT:std::sync::Mutex<Option<Out>>=std::sync::Mutex::new(None);
impl Stdio{fn null()->Self{Self}}
fn cli()->io::Result<()>{Ok(())}
impl Status{fn success(&self)->bool{self.0}}
impl Command{
    fn new(_:())->Self{Self}
    fn args(self,_:&[&str])->Self{self}
    fn stdin(self,_:Stdio)->Self{self}
    fn output(self)->io::Result<Out>{NEXT.lock().unwrap().take().ok_or_else(||io::ErrorKind::NotFound.into())}
}
fn main(){
    let supply=|ok,out:Vec<u8>,err:Vec<u8>|{
        *NEXT.lock().unwrap()=Some(Out{status:Status(ok),stdout:out,stderr:err});
        FRESH.store(0,Relaxed);
        capture(&[]).unwrap()
    };
    assert!(capture(&[]).is_err());
    let result=supply(true,"a\u{202e}\n\n".repeat(20000).into_bytes(),vec![b'z']);
    let cost=FRESH.load(Relaxed);
    assert_eq!(result,(true,vec!["a".to_string();64]));
    assert_eq!(supply(false,b"prefix".to_vec(),b"suffix\n\n\xff".to_vec()),
        (false,vec!["prefixsuffix".to_string(),"�".to_string()]));
    assert_eq!(supply(true,b"\xff".to_vec(),b"ignored".to_vec()),(true,vec!["�".to_string()]));
    assert_eq!(supply(false,b"error".to_vec(),vec![]),(false,vec!["error".to_string()]));
    assert_eq!(cost,0);
}
""")

    def test_refusal(self):
        bench = src("bench")
        body = bench[bench.index("#[derive("):bench.index("fn header(")]
        anchor = "fn launch(lines: &[&str]) -> Option<Launch> {"
        self.assertEqual(body.count(anchor),1)
        pilot(COUNTER + function(src("journal"), "clean") + body.replace(
            anchor, anchor+"N.fetch_add(1,Relaxed);") + r"""
use std::path::PathBuf;
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Regime;
impl Regime{fn parse(_: &str)->Option<Self>{Some(Self)}}
fn main(){
    let ok="bench · x · v\nbench phases_ns 1 1 1 1 1 1 1 1 1\nbench memory 7 5 na 3 6 2 4\nbench startup_ns=9 shutdown_ns=2\n";
    assert!(parse("bench · x · v\n").is_empty());
    assert!(parse(&ok.replace("startup_ns=9","startup_ns=8")).is_empty());
    N.store(0,Relaxed);
    let rows=parse(&format!("execução 1/4\n{ok}execução 1 inválida (exit)\nerro: falha fatal abc\nerro: def\nexecução 2/4\n{ok}execução 3/4\n{ok}execução 3 inválida\nexecução 4/4\n{ok}bench · interação durante teste\namostras válidas 1/4\n"));
    let calls=N.load(Relaxed);
    assert_eq!(rows.len(),4);
    assert_eq!(rows[0].version,"v");
    assert_eq!(rows[1].result.as_ref().unwrap().startup_ns,9);
    assert_eq!((calls,rows[0].result.as_ref().err().map(String::as_str)),(1,Some("falha fatal abc")));
    assert_eq!(rows[2].result.as_ref().unwrap_err(),"execução 3 inválida");
    assert!(rows[3].result.as_ref().unwrap_err().contains("interação"));
}
""")

    def test_compare(self):
        bench = src("bench")
        body = bench[bench.index("pub struct Summary"):bench.index("/// What must match")]
        body += bench[bench.rindex("#[derive(",0,bench.index("pub enum Verdict")):bench.index("#[cfg(test)]")]
        anchor = "v.sort_by(f64::total_cmp);"
        self.assertGreater(body.count(anchor),0)
        pilot(COUNTER + body.replace(anchor, "N.fetch_add(1,Relaxed);"+anchor) + r"""
fn main(){
    let a=[1.,2.,3.,4.,5.];
    let b=[10.,11.,12.,13.,14.];
    assert_eq!(compare(&a,&[4.,4.,4.,4.,4.]).1,Verdict::Same);
    assert_eq!(compare(&a,&[f64::INFINITY;7]),(None,Verdict::TooFew));
    assert_eq!(compare(&a,&[1.,2.,3.,4.,f64::NAN]).1,Verdict::TooFew);
    assert_eq!(compare(&b,&a),(Some(-9./12.),Verdict::Faster));
    assert_eq!(compare(&[0.;6],&b),(None,Verdict::Slower));
    let s=summary(&[1.,f64::NAN,4.,5.,8.]).unwrap();
    assert_eq!((s.n,s.median,s.p95,s.p99),(4,4.5,8.,None));
    assert_eq!(summary(&[1.;100]).unwrap().p99,Some(1.));
    N.store(0,Relaxed);
    let got=compare(&[1.,2.,3.,4.,5.,f64::INFINITY,f64::NAN],&b);
    assert_eq!((N.load(Relaxed),got),(2,(Some(3.),Verdict::Slower)));
}
""")

    def test_meter(self):
        body = src("meter").split("#[cfg(test)]")[0].replace("//!", "//").replace(
            "use crate::{host, sessions::Session};", "use sessions::Session;")
        pilot(COUNTER + body + r"""
mod sessions {
    pub struct Worker{pub name:String,pub pid:i32,pub start:u64}
    pub struct Session{pub id:String,pub worker:Worker}
    impl Session { pub fn running(&self)->std::iter::Once<&Worker>{std::iter::once(&self.worker)} }
}
mod host {
    use super::*;
    pub static START:AtomicUsize=AtomicUsize::new(1);
    pub static DETAILS:AtomicUsize=AtomicUsize::new(0);
    #[derive(Clone,Debug,PartialEq)]
    pub struct Usage{pub start:u64,pub disk_read:u64,pub disk_write:u64,pub cpu_ns:u64,
                    pub footprint:u64,pub resident:u64,pub threads:u32}
    pub type Thread=u8;
    pub fn alive(pid:i32,start:u64)->bool{pid>0&&start>0}
    pub fn usage(_:i32)->Option<Usage>{
        let start=START.load(Relaxed) as u64;
        Some(Usage{start,disk_read:10*start,disk_write:0,cpu_ns:20*start,footprint:1,resident:2,threads:3})
    }
    pub fn descriptors(_:i32)->usize{DETAILS.fetch_add(1,Relaxed);4}
    pub fn threads(_:i32)->Vec<Thread>{N.fetch_add(1,Relaxed);vec![1]}
}
fn main(){
    let mut m=Meter::default();
    let mut s=Session{id:"s".into(),worker:sessions::Worker{name:"w".into(),pid:7,start:1}};
    m.sample([&s],&[]);
    assert_eq!(m.usage["s"].now(),None);
    assert_eq!(N.load(Relaxed),0);
    for _ in 0..62{m.sample([&s],&[7]);}
    assert_eq!(m.usage["s"].cpu.len(),60);
    assert_eq!(m.usage["s"].now(),Some(0.));
    assert_eq!(N.load(Relaxed),62);
    host::START.store(2,Relaxed);
    s.worker.start=2;
    m.sample([&s],&[]);
    let live=&m.usage["s"];
    let rates=(live.processes[0].cpu,live.io);
    host::START.store(3,Relaxed);
    host::DETAILS.store(0,Relaxed);
    m.sample([&s],&[7]);
    let race=(m.usage["s"].processes.len(),host::DETAILS.load(Relaxed),N.load(Relaxed));
    m.sample([], &[]);
    assert!(m.usage.is_empty()&&m.previous.is_empty());
    assert_eq!((rates,race),((None,0.),(0,0,62)));
}
""")

    def test_gc(self):
        art = src("art")
        body = art[art.index("#[derive("):art.index("fn read(")]
        pilot(FRESH_COUNTER + body + "\n".join(function(art,n) for n in ("add","cycle","bytes","millis")) + r"""
use std::path::PathBuf;
mod sessions{
    pub struct Line{pub text:String,pub pid:String,pub tag:String,pub source:String,
                    pub time:String,pub file:std::path::PathBuf,pub number:usize}
}
fn main(){
    let text="Alloc GC freed 1MB bytes, 4KB/8MB, paused 0.1s,500us,1ms,200ns total 150ms";
    FRESH.store(0,Relaxed);
    assert!(std::hint::black_box(cycle(text)).is_some());
    let cost=FRESH.load(Relaxed);
    let mut input=sessions::Line{text:format!("heap.cc:1 {text}"),pid:"2".into(),tag:"t".into(),
        source:"s".into(),time:"1".into(),file:"x".into(),number:1};
    let mut all=vec![];
    add(&mut all,&input);
    assert_eq!(all[0].heap,Some((4096,8<<20)));
    assert_eq!((all[0].freed,all[0].longest_ms),(1<<20,100.));
    assert_eq!(all[0].paused_ms,101.5+200.*1e-6);
    let saved=all.clone();
    for invalid in ["200ns","8MB","1MB"," GC freed "] {
        input.text=format!("heap.cc:2 {}",text.replace(invalid,"bad"));
        add(&mut all,&input);
        assert_eq!(all,saved);
    }
    assert_eq!(cost,0);
}
""")

    def test_denial(self):
        body=function(src("faults"),"denial").replace(".split_ascii_whitespace()",
             ".split_ascii_whitespace().inspect(|_|{N.fetch_add(1,Relaxed);})")
        pilot(COUNTER + function(src("journal"),"clean") + body + r"""
fn main(){
    for invalid in ["no marker","policy av: a b c requested=2","policy av: a b c requested=2 allowed=3",
        "policy av: a b c requested=ffffffff allowed=0","policy av: a b c requested=xyz allowed=0"]{
        assert_eq!(denial(invalid),None);
    }
    let s=format!("event policy av: u:r:src:s0 u:r:dst:s0 file requested=0xf allowed=0x5 {}", "tail ".repeat(4096));
    N.store(0,Relaxed);
    assert_eq!(denial(&s).as_deref(),Some("src to dst, class file, bits a refused"));
    assert_eq!(N.load(Relaxed),5);
}
""")

    def test_group(self):
        s=src("faults")
        body=s[s.rindex("#[derive",0,s.index("pub struct Hit")):s.index("impl Group {")]
        method=function(s,"group").replace("f.signature.clone()","{N.fetch_add(1,Relaxed); f.signature.clone()}")
        pilot(COUNTER + body + method + r"""
use std::collections::HashMap;
type Kind=u8;
type Regime=u8;
struct Session{id:String,started:u64,regime:Option<u8>}
impl Session{fn app(&self)->String{self.id.clone()}}
#[derive(Clone,Debug,PartialEq)]
pub struct Fault{category:&'static str,kind:u8,signature:String}
fn main(){
    let build=||{
        let f=|kind,category,sign:&str|Fault{category,kind,signature:sign.into()};
        let session=|id:&str,started|Session{id:id.into(),started,regime:Some(3)};
        let sessions=[session("a",1),session("b",3),session("c",3)];
        let lists=[vec![f(1,"first","x"),f(1,"other","y"),f(2,"other","x")],
                   vec![f(1,"next","x")],vec![f(1,"next","x")]];
        group(sessions.iter().zip(lists.iter().map(Vec::as_slice)))
    };
    let groups=build();
    assert_eq!(groups.len(),3);assert_eq!(groups[0].category,"first");
    assert_eq!(groups[0].hits.iter().map(|h|h.session.as_str()).collect::<Vec<_>>(),["b","c","a"]);
    assert_eq!((groups[1].kind,groups[1].signature.as_str()),(1,"y"));
    assert_eq!((groups[2].kind,groups[2].signature.as_str()),(2,"x"));
    assert_eq!(N.load(Relaxed),3);
}
""")

    def test_judge(self):
        s=src("catalog")
        body=s[s.index("#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]"):s.index("pub struct App {")]
        body=body[:body.rindex("#[derive")]
        method=re.sub(r"scenarios\s*\.iter\(\)","scenarios.iter().inspect(|_|{N.fetch_add(1,Relaxed);})",
                      function(s,"judge"))
        method=method.replace("in scenarios {","in scenarios.iter().inspect(|_|{N.fetch_add(1,Relaxed);}) {")
        pilot(COUNTER + body + method + r"""
fn main(){
    use Outcome::*;
    let names=["Install one","First frame","Other","Install two","First frame later"];
    let mut worst=0;
    for n in 0..=5{
        for mut code in 0..3usize.pow(n as u32){
            let rows:Vec<_>=names[..n].iter().map(|name|{
                let outcome=[Pending,Passed,Failed][code%3];code/=3;
                Scenario{name,case:String::new(),outcome}
            }).collect();
            let count=rows.iter().filter(|s|s.outcome==Passed).count();
            let want=if rows.iter().any(|s|s.outcome==Failed){Verdict::Failed}
                else if count==n{Verdict::Functional}
                else if count>2{Verdict::Partial}
                else if n>=2&&rows[1].outcome==Passed{Verdict::Boots}
                else if n>=1&&rows[0].outcome==Passed{Verdict::Installs}
                else{Verdict::Inspected};
            N.store(0,Relaxed);assert_eq!(judge(&rows),want);
            let visits=N.load(Relaxed);if n>0{assert!(visits>0);}
            worst=worst.max(visits.saturating_sub(n));
        }
    }
    assert_eq!(worst,0);
}
""")
