"""LMKD contracts with synthetic records, no signal, listener or OS process."""
import unittest

from .account_choice import counter, part
from .selecao import ROOT, pilot
from .wire_text import HARNESS

ANDROID = ROOT / "src/subsystems/android"
LMK = ANDROID / "lmkd"
METER = HARNESS.split("const VALUES:")[0].replace("use wire::{Reader, Writer};", "")
USAGE = r"""
mod platforms{pub mod process_identity {
    #[derive(Clone,Copy,Debug,Default,PartialEq)]
    pub struct Usage{pub footprint:u64,pub faults:u64,pub pageins:u64,pub resident:u64,pub start_ns:u64}
}}
"""


def source(name):
    return (LMK / (name + ".rs")).read_text().split("#[cfg(test)]")[0]


def packet(body):
    pilot(METER + USAGE + r"""
mod registry {pub const MAX_ADJ:i32=1000;pub const MIN_ADJ:i32=-1000;}
mod protocol {
""" + source("protocol") + body + "\n}\nfn main(){protocol::run()}")


class LmkdState(unittest.TestCase):
    def test_settings(self):
        reader = (ANDROID / "properties/reader.rs").read_text()
        parse = part(reader, "pub(crate) fn parse_bool(", "// libbase ParseInt")
        pilot(METER + "mod android{pub mod properties{" + parse + "}}\nmod settings{\n"
              + source("settings") + r"""
pub fn run(){
    use crate::measured;
    use std::cell::Cell;
    let calls=Cell::new(0);
    let ((a,b),cost)=measured(||{
        let s=Settings::load(|_|{calls.set(calls.get()+1);None});
        (s.medium,s.critical)
    });
    assert_eq!((a,b,calls.get()),(800,0,13));
    calls.set(0);
    let s=Settings::load(|name|{
        calls.set(calls.get()+1);
        if name.starts_with("persist.device_config.lmkd_native."){Some("1".into())}
        else{Some("0".into())}
    });
    assert_eq!((s.medium,s.critical,s.kill_timeout),(1,1,Duration::from_millis(1)));
    assert!(s.kill_heaviest && s.use_minfree && s.wait_for_boot && !s.send_statistics);
    let full=calls.get();
    let mut names=std::cell::RefCell::new(Vec::new());
    let s=Settings::load(|name|{
        names.borrow_mut().push(name.to_owned());
        match name{
            "persist.device_config.lmkd_native.critical"=>Some("broken".into()),
            "ro.lmk.critical"=>Some("-012".into()),
            "persist.device_config.lmkd_native.medium"=>Some("0x3e8".into()),
            "ro.lmk.use_minfree_levels"=>Some("yes".into()),
            "persist.device_config.lmkd_native.kill_timeout_ms"=>Some("-1".into()),
            _=>None,
        }
    });
    assert_eq!((s.medium,s.critical),(1000,-10));
    assert!(s.use_minfree && s.send_statistics && s.kill_timeout.as_millis()==u32::MAX as u128);
    println!("all overrides={full} cost of absent={cost:?} mixed={}",names.get_mut().len());
    assert_eq!(full,7);assert_eq!(cost,(0,0));
    assert_eq!(names.get_mut().len(),11);
    assert!(!names.get_mut().iter().any(|s|s=="ro.lmk.medium"));
}
}
fn main(){settings::run()}
""")

    def test_requests(self):
        packet(r"""
pub fn run(){
    use crate::measured;
    let decode=|args:&[i32],tail:&[u8]|{
        let mut bytes:Vec<u8>=args.iter().flat_map(|v|v.to_be_bytes()).collect();
        bytes.extend_from_slice(tail);
        measured(||Request::parse(&bytes))
    };
    let (a,x)=decode(&[4,-999,901],&[0xfe,0xff,0x11]);
    assert_eq!(a,Some(Request::KillCount{min:-999,max:901}));
    let (b,y)=decode(&[11,9,80,-1000,1,8,70,900,2,7,60,1001,0],&[]);
    let Some(Request::Priorities(rows))=b else{panic!()};
    assert_eq!(rows.len(),3);assert_eq!(rows[0].pid,9);
    assert_eq!(rows.iter().map(Priority::is_valid).collect::<Vec<_>>(),[true,false,false]);
    let (c,z)=decode(&[0,1,2,3,4],&[]);
    assert_eq!(c,Some(Request::Targets(vec![(1,2),(3,4)])));
    for fields in [&[0;14][..],&[11],&[5,-1],&[5,2],&[6],&[2],&[]]{
        assert_eq!(decode(fields,&[]).0,None);
    }
    assert_eq!(decode(&[5,1],&[]).0,Some(Request::Subscribe(2)));
    println!("{x:?} {y:?} {z:?}");
    assert_eq!((x,y,z),((0,0),(1,0),(1,0)));
}
""")

    def test_responses(self):
        packet(r"""
pub fn run(){
    use crate::measured;
    let (_,cost)=measured(||{
        assert_eq!(properties_updated(),[0,0,0,7,0,0,0,0]);
        assert_eq!(killed(-1,42),[0,0,0,6,255,255,255,255,0,0,0,42]);
        assert_eq!(kill_count(256),[0,0,0,4,0,0,1,0]);
        assert_eq!(boot_completed(BootStatus::NotCompleted),[0,0,0,10,255,255,255,255]);
    });
    let name="z".repeat(145);
    let s=Statistics{uid:77,adj:-700,min_adj:-800,free:1025,free_swap:u64::MAX,name:&name,
        usage:Usage{resident:991,faults:92,pageins:11,start_ns:3,..Default::default()}};
    let (bytes,stats)=measured(||s.encode());
    let mut expected=8_i32.to_be_bytes().to_vec();
    for n in [92_i64,11,991,-1,-1,3]{expected.extend(n.to_be_bytes());}
    for n in [77,-700,-800,1,i32::MAX,-1,0,0]{expected.extend(n.to_be_bytes());}
    expected.extend([0,127]);expected.extend([b'z';127]);expected.push(0);
    assert_eq!(bytes,expected);
    println!("fixed={cost:?}, statistics={stats:?}");
    assert_eq!((cost,stats),((0,0),(1,0)));
}
""")

    def test_registry(self):
        src=source("registry").replace("{ProcessIdentity, Usage}", "Usage")
        src=src[:src.index("impl Process for ProcessIdentity")] + src[src.index("struct Record<P>"):]
        pilot(METER + USAGE + "mod registry {\n" + src + r"""
use crate::{AtomicUsize,Relaxed};
static LIVES:AtomicUsize=AtomicUsize::new(0);
struct Fake(bool);
impl Process for Fake{
    fn is_alive(&self)->bool{LIVES.fetch_add(1,Relaxed);self.0}
    fn usage(&self)->io::Result<Usage>{unreachable!()}
    fn kill(&self)->io::Result<()>{unreachable!()}
}
pub fn run(){
    use crate::measured;
    let mut r=Registry::default();
    r.register(33,7,20,101,Fake(true));
    let before=r.clock;
    assert_eq!(r.update(33,30,102),Some(Err(NotOwner)));
    let denied=r.clock;
    assert_eq!(r.remove(33,102),Err(NotOwner));
    assert_eq!(r.records[&33].adj,20);
    r.release_claims(101);
    assert_eq!(r.update(33,50,102),Some(Ok(())));
    assert_eq!((r.records[&33].uid,r.records[&33].adj),(7,50));
    assert_eq!(r.remove(33,101),Err(NotOwner));
    assert_eq!(r.remove(33,102),Ok(()));assert!(r.is_empty());
    assert_eq!(r.remove(33,102),Ok(()));
    assert_eq!(r.update(33,30,101),None);
    r.register(33,88,20,101,Fake(false));
    assert_eq!(r.update(33,60,102),None);assert!(r.is_empty());
    assert_eq!(LIVES.load(Relaxed),3);
    assert_eq!(denied,before);
}
}
fn main(){registry::run()}
""")
# Watchdog and delivery use no process handles.
    def test_watchdog(self):
        watched = counter(source("watchdog"), "fn expired(&self, timeout: Duration) -> bool {", "ENTER")
        pilot(METER + "static ENTER:AtomicUsize=AtomicUsize::new(0);\nmod watchdog {\n" + watched + r"""
pub fn run(){
    use std::sync::mpsc;
    let (sent,released)=mpsc::channel::<()>();
    let w=Watchdog::with_timeout(Duration::from_secs(20),move ||{let _=sent.send(());}).unwrap();
    let end=Instant::now()+Duration::from_secs(3);
    while crate::ENTER.load(crate::Relaxed)==0{
        assert!(Instant::now()<end);thread::yield_now();
    }
    drop(w);
    assert_eq!(released.recv_timeout(Duration::from_secs(2)),Err(mpsc::RecvTimeoutError::Disconnected));
    let (sent,events)=mpsc::channel();
    let active=Watchdog::with_timeout(Duration::from_millis(20),move ||{let _=sent.send(());}).unwrap();
    let busy=active.watch();
    for _ in 0..2{events.recv_timeout(Duration::from_secs(3)).unwrap();}
    drop(busy);
    // A notification already committed by the worker may be in flight.
    thread::sleep(Duration::from_millis(60));
    while events.try_recv().is_ok(){}
    assert_eq!(events.recv_timeout(Duration::from_millis(80)),Err(mpsc::RecvTimeoutError::Timeout));
    drop(active);
    assert_eq!(events.recv_timeout(Duration::from_secs(2)),Err(mpsc::RecvTimeoutError::Disconnected));
}
}
fn main(){watchdog::run()}
""")

    def test_subscriptions(self):
        module = source("pressure")
        packet_src = counter(source("protocol"), "fn encode(&self) -> Vec<u8> {", "ENCODE")
        pilot(METER + USAGE + r"""
mod registry {pub const MAX_ADJ:i32=1000;pub const MIN_ADJ:i32=-1000;}
mod protocol {
""" + packet_src + r"""
}
use protocol::{Statistics,EVENT_STATISTICS,EVENT_KILL};
use platforms::process_identity::Usage;
static ENCODE:AtomicUsize=AtomicUsize::new(0);
struct Admitted{name:String}
struct Kill<P>{process:P,pid:i32,uid:i32,adj:i32,usage:Usage}
struct HostMemory{free:u64,swap_free:u64}
struct Client{events:u8,id:i32}
struct Settings{send_statistics:bool}
struct Service{clients:Vec<Client>,settings:Settings,out:Vec<(i32,u8)>}
impl Service{
    fn reply(&mut self,i:usize,packet:&[u8]){
        let id=self.clients[i].id;
        self.out.push((id,packet[3]));
        if id==9{self.clients.remove(i);}
    }
""" + module[module.index("    fn announce("):] + r"""
fn main(){
    let mut s=Service{clients:vec![],settings:Settings{send_statistics:true},out:vec![]};
    let emit=|s:&mut Service|{
        ENCODE.store(0,Relaxed);
        s.announce(710,&Kill{pid:4,uid:76,adj:801,process:Admitted{name:"fixture".into()},
            usage:Usage::default()},&HostMemory{free:1,swap_free:2});
        ENCODE.load(Relaxed)
    };
    let empty=emit(&mut s);
    s.clients.push(Client{id:2,events:1});
    let ignored=emit(&mut s);
    assert_eq!(s.out,[(2,6)]);s.out.clear();
    s.clients.extend([Client{id:5,events:3},Client{id:9,events:3}]);
    let both=emit(&mut s);
    assert_eq!(s.out,[(9,8),(5,8),(5,6),(2,6)]);s.out.clear();
    s.settings.send_statistics=false;
    let off=emit(&mut s);
    assert_eq!(s.out,[(5,6),(2,6)]);
    assert_eq!((empty,ignored,both,off),(0,0,1,0));
}
""")
# Exercise construction, including the property authorization boundary.
    def test_initial(self):
        module = source("mod")
        reader = (ANDROID / "properties/reader.rs").read_text()
        parse = part(reader, "pub(crate) fn parse_bool(", "// libbase ParseInt")
        settings = counter(source("settings"), "fn load(property: impl Fn(&str) -> Option<String>) -> Self {", "LOADS")
        service = (part(module, "pub struct Config", "/// A process of the session")
                   + part(module, "struct Service {", "impl Service {")
                   + part(source("supervision"), "pub fn serve(", "/// Where the pressure")
                   + "impl Service{\n" + module[module.index("    fn property("):])
        pilot(METER + "mod android{pub mod properties{" + parse + "}}\nmod settings{\n" + settings + "}\n"
              + service + r"""
use std::{io,time::Instant,sync::{Arc,Mutex}};
use settings::Settings;
static LOADS:AtomicUsize=AtomicUsize::new(0);
static PERMITS:AtomicUsize=AtomicUsize::new(0);
static READS:AtomicUsize=AtomicUsize::new(0);
static BOOT:AtomicUsize=AtomicUsize::new(0);
type UnixStream=();
type PathBuf=();
type Budget=();
struct Client;
struct Dying;
struct Domain;
enum FixturePrincipal{Lmkd}
enum PressureLevel{Normal}
enum Source{Script(()),Host(PressureMonitor)}
struct PressureMonitor;
impl PressureMonitor{fn new()->io::Result<Self>{unreachable!()}}
mod platforms{pub mod process{pub fn pid()->u32{123}}}
impl Domain{
    fn remote(_:(),_:FixturePrincipal)->io::Result<Self>{Ok(Self)}
    fn serve_lmkd(&self)->io::Result<()>{Ok(())}
    fn permits(&self,pid:i64,k:&str,class:u16,flags:u32)->io::Result<bool>{
        assert_eq!((pid,class,flags),(123,6,2|16|1024|262144));
        PERMITS.fetch_add(1,Relaxed);
        Ok(k!="persist.device_config.lmkd_native.medium")
    }
}
struct PropertyReader;
impl PropertyReader{
    fn open(_:())->io::Result<Self>{Ok(Self)}
    fn get_if(&self,k:&str,permit:impl FnOnce(&str)->bool)->Option<String>{
        if !permit(k){return None}
        READS.fetch_add(1,Relaxed);
        Some(match k{
            "persist.device_config.lmkd_native.medium"=>panic!(),
            "sys.boot_completed"=>{BOOT.fetch_add(1,Relaxed);"1"},
            "ro.lmk.medium"=>"732",
            _=>"1",
        }.into())
    }
}
struct PropertyClient;
impl PropertyClient{
    fn new(_:())->io::Result<Self>{Ok(Self)}
    fn set(&mut self,k:&str,v:&str)->io::Result<()>{assert_eq!((k,v),("sys.lmk.reportkills","1"));Ok(())}
}
#[derive(Default)]
struct Registry;
struct Shared{registry:Registry,budget:Budget,scripted:Option<PressureLevel>}
impl Shared{fn bite(&mut self){unreachable!()}}
struct Watchdog;
impl Watchdog{fn start(_:impl Fn())->io::Result<Self>{Ok(Self)}}
impl Service{
    fn run(&mut self,_:(),_:Source,_:&Watchdog)->io::Result<()>{
        assert!(self.monitoring);assert_eq!(self.settings.medium,if self.reader.is_some(){732}else{800});Ok(())
    }
}
fn main(){
    for properties in [None,Some(((),()))]{
        serve(Config{channel:(),properties,budget:(),script:Some(())}).unwrap();
    }
    assert_eq!((PERMITS.load(Relaxed),READS.load(Relaxed),BOOT.load(Relaxed)),(9,8,1));
    assert_eq!(LOADS.load(Relaxed),2);
}
""")
