"""AET-248/249. No guest, service, hardware, credentials or real worker."""
from hashlib import sha256
import unittest

from .account_choice import part
from .selecao import ROOT, pilot

LINUX = ROOT / "src/subsystems/linux"
ANDROID = LINUX.parent / "android"
AUDIO = ANDROID / "audio"
SETTINGS = ANDROID / "settings"


def owner(folder, leaf):
    target = folder / f"{leaf}.rs"
    return (target if target.exists() else folder / "mod.rs").read_text()


def fn(src, name, indent="    "):
    start = src.index("fn " + name + "(")
    return src[start:src.index("\n" + indent + "}", start) + len(indent) + 2] + "\n"


class ServiceOwners(unittest.TestCase):
    def route(self, folder, digest, **leaves):
        root = owner(folder, "mod")
        for leaf, symbols in leaves.items():
            self.assertIn(f"\nmod {leaf};", root)
            code = (folder / (leaf + ".rs")).read_text()
            for symbol in symbols.split():
                self.assertIn("fn " + symbol + "(", code)
                self.assertNotIn("fn " + symbol + "(", root)
            self.assertNotIn("#[test]", code)
        tail = root[root.index("#[cfg(test)]\nmod tests"):]
        self.assertEqual(sha256(tail.encode()).hexdigest(), digest)
        return root

    def test_audio(self):
        self.route(AUDIO, "c69a31e092d7f9e35ae03235f4546b2e5f2a9ab2c8a010f0afa1bfd9632e240d",
                   events="notice died remove_clients_by_handle", attributes="write_volume_groups parse",
                   volume="init_volume stream_group", protocol="child request transact")

    def test_node(self):
        src = owner(AUDIO, "events")
        body = part(src, "Notice::SystemReady => {", "Notice::Absolute(device,")
        body = body.split("{", 1)[1].rstrip()[:-1]
        pilot(AUDIO_STUB + audio_helpers(src) + """
impl Policy{fn ready(&mut self)->Result<(),i32>{
""" + body + """
Ok(())}}
fn main(){
 let mut p=Policy::default();
 p.flinger=true;
 for i in 0..256{p.clients.0.insert((0,i,1),Client{handle:i});}
 p.clients.0.insert((u64::MAX,0,0),Client{handle:88});
 assert!(p.ready().is_err());assert_eq!(p.service.lookups.get(),0);
 assert_eq!(VISITS.replace(0),0);
 for key in [(2,u32::MAX,u32::MAX),(2,0,0)]{
 p.clients.0.insert(key,Client{handle:888});
 p.ready().unwrap();p.ready().unwrap();assert_eq!(p.service.lookups.get(),1);
 assert_eq!(VISITS.replace(0),2);
 p.clients.0.remove(&key);
 }
 p.flinger=false;assert!(p.ready().is_err());assert_eq!(VISITS.get(),0);
}
""")

    def test_death(self):
        src = owner(AUDIO, "events")
        pilot(AUDIO_STUB + audio_helpers(src) + "impl Policy{\n" + fn(src, "died") + """
}
fn main(){
 let mut p=Policy::default();
 p.clients.0.insert((2,8,2),Client{handle:5});
 p.clients.0.insert((2,8,3),Client{handle:5});
 p.clients.0.insert((2,8,4),Client{handle:6});
 p.clients.0.insert((1,8,4),Client{handle:7});
 p.clients.0.insert((1,9,4),Client{handle:10});
 p.audio_manager=Some(());
 p.died(5);assert!(p.audio_manager.is_some());assert_eq!(p.clients.len(),3);
 p.died(5);p.died(6);assert!(p.audio_manager.is_none());
 assert_eq!(p.service.forgot.get(),2);assert!(!p.failed);
 VISITS.set(0);p.service.fail=true;p.died(7);
 assert_eq!(VISITS.get(),0);assert!(p.failed);
 assert_eq!(p.service.forgot.get(),3);
 p.capture_listener=Some(8);p.died(8);assert_eq!(p.capture_listener,None);
 p.dose.owner=Some((0,9));p.died(9);assert_eq!(p.dose.owner,None);
 assert_eq!(p.service.forgot.get(),5);
}
""")

    def test_settings(self):
        self.route(SETTINGS, "27009511353b66d8c58d803f11982b66ff2be02a497a38f9345edec80599641a",
                   request="of call value_reply answer", retained="len new kept_reply for_application")

    def test_retained(self):
        src = owner(SETTINGS, "retained")
        branch = part(src, "Some(bundle::Value::String(value)) => {", "Some(bundle::Value::Null)")
        code = branch.split("{", 1)[1].rstrip()[:-1]
        pilot(r"""
use std::{cell::Cell,collections::BTreeMap};
const KEPT_UNITS:usize=4096;
#[derive(Default)]struct Names{data:BTreeMap<String,Vec<u16>>, probes:Cell<usize>,copies:usize}
impl Names{
 fn get_mut(&mut self,key:&str)->Option<&mut Vec<u16>>{self.probes.set(self.probes.get()+1);self.data.get_mut(key)}
 fn insert(&mut self,key:String,v:Vec<u16>){self.copies+=1;self.data.insert(key,v);}
}
fn update(names:&mut Names,name:&str,value:&str,full:bool)->Option<()>{
""" + code + """
Some(())}
fn main(){
 let mut n=Names::default();
 for i in 0..64{let k=i.to_string();update(&mut n,&k,"a",false).unwrap();}
 assert_eq!(n.copies,64);assert!(n.probes.get()<=64);
 let wide="a".repeat(4094)+"😀";
 assert!(update(&mut n,"missing",&wide,true).is_none());
 assert!(update(&mut n,"0",&(wide.clone()+"a"),true).is_none());
 assert_eq!(n.data["0"],[97]);
 update(&mut n,"0",&wide,true).unwrap();assert_eq!(n.data["0"].len(),4096);
 n.data.remove("1");update(&mut n,"0",&"b".repeat(4095),false).unwrap();
 assert_eq!(n.data["0"].len(),4095);assert_eq!(n.copies,64);
}
""")

    def test_binding(self):
        auth = ANDROID / "activity/authority"
        transport = (auth / "transport.rs").read_text()
        gate = part(transport, "if call.node == SETTINGS_NODE {", "            let mut reply = Writer")
        process = fn((auth / "session.rs").read_text(), "own_process")
        pilot(BINDING + process + """
fn check(&mut self,call:&Call<'_>)->bool{
""" + gate + """
 return false;
} false
}}
fn main(){
 let mut a=Authority::new();
 for (uid,pid,node) in [(8,11,2),(7,13,2),(7,11,3),(100007,11,2)]{
 assert!(!a.check(&Call{uid,pid,node,marker:&0}));
 }
 let call=Call{uid:7,pid:11,node:2,marker:&0};
 a.settings_issued=false;assert!(!a.check(&call));a.settings_issued=true;
 a.bound=false;assert!(!a.check(&call));a.bound=true;
 a.active=false;assert!(!a.check(&call));a.active=true;
 assert_eq!(a.start.settings.as_ref().unwrap().1.0,0);
 assert!(a.check(&call));assert!(a.check(&Call{pid:12,..call}));
 assert_eq!(a.start.settings.unwrap().1.0,2);
}
""")

    def test_linux(self):
        root = self.route(LINUX, "9c051a6e675e5f0314ebc8297f41da318c512b0a78c9da921c0f1243639b5e38",
                          supervision="visual_product provisioning_roles supervise_observed_session",
                          entry="aether_linux_svc aether_linux_clone report_abort")
        for name, expected in [
            ("visual_product_requires_one_reviewed_consumer", "fab52e1ab8643966057b19f00a9b5533f3aa1fc9c12fac1c4fc46b9671894ffb"),
            ("provisioning_has_no_application_or_allocator", "ca96c3ca42f33aeaab0bf2452361247299ff3aa54ad037506501b250b3254a22")]:
            block = "#[test]\n" + fn(root, name, "")
            self.assertIn(block, root)
            self.assertEqual(sha256(block.encode()).hexdigest(), expected)

    def test_roles(self):
        src = owner(LINUX, "supervision")
        pilot(r"""
mod android{pub mod admission{pub type AdmittedApp=u8;}}
#[derive(Clone,Copy)]enum BinderFixturePrincipal{ActivityProbe,VisualProbe(u8),HomeProbe,SystemUi,SystemServer,Shell,GraphicsAllocator,Manager}
""" + fn(src,"visual_product","") + fn(src,"provisioning_roles","") + r"""
fn main(){
 use BinderFixturePrincipal::*;
 for app in [0,1,255]{
 let v=VisualProbe(app);
 assert_eq!(visual_product([Manager,v].into_iter()),Some(app));
 for conflict in [v,HomeProbe,SystemUi,ActivityProbe]{
 assert_eq!(visual_product([v,conflict].into_iter()),None);
 assert_eq!(visual_product([conflict,v].into_iter()),None);}
 }
 assert!(!provisioning_roles([SystemServer].into_iter()));
 assert!(provisioning_roles([Shell,Manager,SystemServer].into_iter()));
 for bad in [Shell,SystemServer,VisualProbe(0),GraphicsAllocator]{
 assert!(!provisioning_roles([Shell,SystemServer,bad].into_iter()));}
}
""")

    def test_shutdown(self):
        src = owner(LINUX, "entry")
        body = part(src,"    let nr = regs[8];","// SAFETY: o stub auditado")
        pilot(r"""
use std::{cell::RefCell,sync::OnceLock,time::Instant};
static BOOTSTRAP_START:OnceLock<Instant>=OnceLock::new();
thread_local!{static EVENTS:RefCell<Vec<i32>>=RefCell::new(vec![]);}
fn event(n:i32){EVENTS.with_borrow_mut(|v|v.push(n))}
fn trace_enabled()->bool{false}
mod threads{pub fn settle(){super::event(1)}}
mod process{pub fn exit_worker(s:i32)->!{super::event(s);panic!("sentinel")}}
struct Pending(&'static str);
fn syscall(n:u64,_:[u64;6])->Result<i64,Pending>{event(2);if n==240{Err(Pending("fixture"))}else{Ok(8)}}
fn report_abort(_:usize){event(9)}
fn run(regs:&[u64;9])->i64{
""" + body + r"""
fn main(){
 for (nr,expected) in [(94,vec![1,255]),(7,vec![1,2]),(240,vec![1,2,9,3])]{
 let got=std::panic::catch_unwind(||run(&[511,0,6,0,0,0,0,0,nr]));
 assert_eq!(got.ok(),(nr==7).then_some(8));assert_eq!(EVENTS.take(),expected);
 }}
""")

    def test_abi(self):
        src = owner(LINUX, "entry")
        block = src[src.index("// Diagnose a pending"):].rstrip() + "\n"
        self.assertEqual(sha256(block.encode()).hexdigest(),
                         "a7750f756f7ef55c9960b046bff04bf4a5e3b2c05505f8703990f5efd36f781a")


def audio_helpers(src):
    code = fn(src, "remove_clients_by_handle", "")
    if "fn has_parameter_clients(" in src:
        code += fn(src, "has_parameter_clients", "")
    return code


AUDIO_STUB = r"""
use std::{cell::Cell,collections::BTreeMap,io};
thread_local!{static VISITS:Cell<usize>=Cell::new(0);}
mod parameters{pub const NODE:u64=2;}
const EX_ILLEGAL_STATE:i32=-5;
type Key=(u64,u32,u32);
struct Client{handle:u32}
#[derive(Default)]struct Clients(BTreeMap<Key,Client>);
impl Clients{
 fn keys(&self)->impl Iterator<Item=&Key>{self.0.keys().inspect(|_|VISITS.set(VISITS.get()+1))}
 fn range(&self,r:std::ops::RangeInclusive<Key>)->impl Iterator<Item=(&Key,&Client)>{
 self.0.range(r).inspect(|_|VISITS.set(VISITS.get()+1))}
 fn len(&self)->usize{self.0.len()}
 fn retain(&mut self,f:impl FnMut(&Key,&mut Client)->bool){self.0.retain(f)}
}
#[derive(Default)]struct Service{lookups:Cell<usize>,forgot:Cell<usize>,fail:bool}
impl Service{
 fn lookup(&self,name:&str)->io::Result<()>{assert_eq!(name,"audio");self.lookups.set(self.lookups.get()+1);Ok(())}
 fn forget(&self,h:u32,c:u64,dead:bool)->io::Result<()>{assert!(dead);assert_eq!(u64::from(h),c);
 self.forgot.set(self.forgot.get()+1);if self.fail{Err(io::ErrorKind::Interrupted.into())}else{Ok(())}}
}
#[derive(Default)]struct Dose{owner:Option<(u64,u32)>}
impl Dose{fn died(&mut self,_:u32){self.owner=None;}}
#[derive(Default)]struct Policy{service:Service,clients:Clients,audio_manager:Option<()>,flinger:bool,
 capture_listener:Option<u32>,dose:Dose,failed:bool}
"""

BINDING = r"""
const NODE:u64=1;const SETTINGS_NODE:u64=2;
#[derive(Clone,Copy)]struct Call<'a>{uid:u32,pid:u32,node:u64,marker:&'a u8}
struct Provider(usize);
impl Provider{
 fn keep_for_itself(&mut self){self.0+=1}
 fn answer(&self,c:&Call<'_>)->bool{assert_eq!((c.uid,c.node),(7,1));true}
}
struct Permissions;
impl Permissions{fn store(&self,uid:u32)->bool{uid==7}}
struct Start{uid:u32,pid:u32,permissions:Permissions,settings:Option<((),Provider)>}
struct Companions;
impl Companions{fn contains(&self,pid:u32)->bool{pid==12}}
struct Authority{start:Start,companions:Companions,active:bool,bound:bool,settings_issued:bool}
impl Authority{
 fn new()->Self{Self{start:Start{uid:7,pid:11,permissions:Permissions,settings:Some(((),Provider(0)))},
 companions:Companions,active:true,bound:true,settings_issued:true}}
 fn active(&self)->bool{self.active}fn bound(&self)->bool{self.bound}
"""
