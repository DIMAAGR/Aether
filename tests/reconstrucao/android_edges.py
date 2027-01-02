"""AEX: focused protocol and allocation controls for Android boundaries."""
import unittest

from .account_choice import part
from .constant_modules import pilot as wire_pilot
from .selecao import ROOT, function, pilot
from .wire_text import HARNESS
from .unix_retire import host


ANDROID = ROOT / "src/subsystems/android"


def source(name):
    return (ANDROID / (name + ".rs")).read_text().partition("\n#[cfg(test)]\nmod tests")[0]


def harness(main):
    pre = HARNESS[:HARNESS.index("const VALUES:")]
    wire_pilot(pre + "\nmod wire{\n" + source("binder/wire") + "\n}\nuse wire::Binder;\nuse std::io;\n" + main)


class AndroidEdges(unittest.TestCase):
    def test_chain(self):
        code = source("activity/authority/neighbors/identity")
        harness(r"""
const PERMISSION_CHECKER:&str="permission";
mod android{pub mod permissions{pub const PERMISSION_GRANTED:i32=0;}}
struct Call<'a>{parcel:&'a [u8],objects:&'a [u64],valid:bool}
struct Permissions;
impl Permissions{
    fn check(&self,_:Option<&str>,id:u32,_:i32,_:u32)->Result<i32,()>{Ok(i32::from(id!=7))}
}
struct Others(Vec<u32>);
impl Others{
 fn admits(&mut self,id:u32,_:Option<&str>)->bool{self.0.push(id);id!=99}
}
struct Start{uid:u32,permissions:Permissions,others:Option<Others>}
struct Owner{start:Start,refresh:usize}
impl Owner{
 fn refresh_for(&mut self,_:&str){self.refresh+=1}
 fn session_client(&self,c:&Call)->bool{c.valid}
}
impl Start{
""" + part(source("activity/authority/opening"), "    pub(crate) fn holds(", "    pub(crate) fn valid_target(") + "}\n"
                + part(code,"const GRANTED:", "impl<A: App>") + "\nimpl Owner{\n" + code[code.index("    fn check_chain("):] + r"""
fn nested(w:&mut Writer,ids:&[i32]){
 let at=w.bytes.len();
 w.i32(0).i32(1).i32(ids[0]).i32(0).i32(-1).i32(-1);
 w.null_binder();w.i32(0);
 if ids.len()==1{w.i32(0);}else{w.i32(1).i32(1);nested(w,&ids[1..]);}
 let len=(w.bytes.len()-at) as i32;w.bytes[at..at+4].copy_from_slice(&len.to_le_bytes());
}
fn request(ids:&[i32],skip:bool)->(Vec<u8>,usize){
 let mut w=Writer::default();
 w.interface(PERMISSION_CHECKER).string("P").i32(1);
 let at=w.bytes.len();nested(&mut w,ids);
 w.i32(-1).i32(0).i32(0).i32(skip as i32).i32(0);
 (w.bytes,at)
}
fn run(o:&mut Owner,bytes:&[u8],valid:bool)->io::Result<i32>{
 o.check_chain(&Call{parcel:bytes,objects:&[],valid})
}
fn main(){
 let mut o=Owner{start:Start{uid:7,permissions:Permissions,others:Some(Others(Vec::with_capacity(32)))},refresh:0};
 let (mut good,at)=request(&[99,1,7,2,3,4,5,6],true);
 let one=request(&[7],false).0;
 let (base,(base_alloc,_))=measured(||run(&mut o,&one,true));
 assert_eq!(base.unwrap(),GRANTED);
 let (result,(alloc,grow))=measured(||run(&mut o,&good,true));
 assert_eq!(result.unwrap(),GRANTED);assert_eq!(o.start.others.as_ref().unwrap().0,[1,2,3,4,5,6]);
 let denied=request(&[7,99,1],false).0;
 assert_eq!(run(&mut o,&denied,true).unwrap(),HARD_DENIED);
 assert_eq!(o.start.others.as_ref().unwrap().0,[1,2,3,4,5,6,99]);
 assert!(run(&mut o,&good,false).is_err());
 assert!(run(&mut o,&request(&[1;9],false).0,true).is_err());
 assert!(run(&mut o,&request(&[-1],false).0,true).is_err());
 good[at]^=1;assert!(run(&mut o,&good,true).is_err());good[at]^=1;
 good.extend([0;4]);assert!(run(&mut o,&good,true).is_err());assert_eq!(o.refresh,3);
 println!("UIDs plus interface decoding {alloc} fresh {grow} growth baseline {base_alloc}");
 assert_eq!((alloc,grow,base_alloc),(1,0,1));
}
""")

    def test_processes(self):
        code=source("activity/authority/processes")
        harness(r"""
trait App{} impl App for (){}
struct Start{pid:u32,uid:u32,bind:Bind}
struct Bind{process_name:String,package_name:String}
struct Companions(Vec<(&'static str,u32)>);
impl Companions{fn processes(&self)->impl Iterator<Item=(&str,u32)>{self.0.iter().copied()}}
struct ActivityAuthority<'a,A:App>{start:Start,companions:Companions,sleep:bool,_app:&'a A}
impl<A:App> ActivityAuthority<'_,A>{fn asleep(&self)->bool{self.sleep}}
const ACTIVITY_MANAGER:&str="manager";const EX_SECURITY:i32=-1;
struct Call<'a>{code:u32,pid:u32,objects:&'a [u64]}
#[derive(Debug)]enum Refusal{Exception(i32,String),Other}
fn malformed(_:io::Error)->Refusal{Refusal::Other}
fn unanswered(_:String)->Refusal{Refusal::Other}
fn finish(r:&Reader)->Result<(),Refusal>{if r.is_empty(){Ok(())}else{Err(Refusal::Other)}}
struct HostMemory{free:u64,file_backed:u64,total:u64}
impl HostMemory{fn current()->io::Result<Self>{panic!()}}
#[derive(PartialEq)]enum PressureLevel{Normal}
impl PressureLevel{fn current()->io::Result<Self>{panic!()}}
mod processes{use super::*;
use crate::core::constants::android::activity::PROCESS_STATE_TOP;
""" + code[code.index("pub(super) const GET_MEMORY_INFO:"):] + r"""
}
fn expected(rows:&[(&str,i32)])->Vec<u8>{
 let mut w=Writer::default();w.i32(rows.len() as i32);
 for &(name,id) in rows{
  let main=id==7;
  w.i32(1).string(name).i32(id).i32(70).i32(1).string("pkg").i32(-1);
  for i in [if main{4}else{0},0,if main{100}else{300},0,0,0,-1,0,if main{2}else{10},main as i32]{w.i32(i);}
  w.i64(0);
 }
 w.bytes
}
fn main(){
 let mut a=ActivityAuthority{start:Start{pid:7,uid:70,bind:Bind{process_name:"app".into(),package_name:"pkg".into()}},
    companions:Companions(vec![("other",8),("third",9)]),sleep:false,_app:&()};
 let call=Call{code:processes::GET_RUNNING_APP_PROCESSES,pid:7,objects:&[]};
 let mut w=Writer::default();w.interface(ACTIVITY_MANAGER);
 let mut dst=Writer{bytes:Vec::with_capacity(4096)};
 let baseline=measured(||Reader::new(&w.bytes).interface(ACTIVITY_MANAGER)).1;
 let (result,cost)=measured(||a.process_call(&call,&mut Reader::new(&w.bytes),&mut dst));
 result.unwrap();assert_eq!(dst.bytes,expected(&[("app",7),("other",8),("third",9)]));
 a.sleep=true;
 for count in [2,0]{
   a.companions.0.truncate(count);
   dst.bytes.clear();a.process_call(&call,&mut Reader::new(&w.bytes),&mut dst).unwrap();
   assert_eq!(dst.bytes,expected(&[("other",8),("third",9)][..count]));
 }
 w.i32(2);dst.bytes.clear();assert!(a.process_call(&call,&mut Reader::new(&w.bytes),&mut dst).is_err());assert!(dst.bytes.is_empty());
 println!("process allocations {cost:?}, interface {baseline:?}");assert_eq!(cost,baseline);
}
""")

    def test_services(self):
        bind=source("activity/bind/mod") + source("activity/bind/encode").replace("pub(super) fn common_services", "fn common_services")
        java=function(source("binder/bundle/validation"),"java_hash")
        harness(r"""
static HASH:AtomicUsize=AtomicUsize::new(0);
mod bundle{use super::*;
""" + java.replace("-> i32 {","-> i32 {HASH.fetch_add(1,Relaxed);") + "\n}\n" +
                part(bind,"const COMMON:","];") + "];\n" + r"""
struct BindApplication{services:Vec<(String,Binder)>}
impl BindApplication{
""" + part(bind,"    fn common_services(","    pub(crate) fn parcel(") + r"""
}
fn main(){
 let inserted=["package","permissionmgr","window","alarm","display","network_management","connectivity",
    "accessibility","input_method","input","graphicsstats","appops","content","jobscheduler","notification",
    "vibrator","account","power","user","mount","platform_compat"];
 let mut expected=inserted.iter().enumerate().map(|(i,&name)|(name,Binder::Handle(1+i as u32))).collect::<Vec<_>>();
 expected.sort_by_key(|(n,_)|bundle::java_hash(n));
 let mut a=BindApplication{services:expected.iter().rev().map(|&(n,b)|(n.to_owned(),b)).collect()};
 a.services.push(("ignored".into(),Binder::Null));
 HASH.store(0,Relaxed);let got=a.common_services().unwrap();let work=HASH.load(Relaxed);
 assert_eq!(got,expected);
 a.services.push(("package".into(),Binder::Local(9)));
 assert_eq!(a.common_services().unwrap_err().kind(),io::ErrorKind::InvalidData);
 for bad in [Binder::Handle(0),Binder::Local(0),Binder::Null]{
   a.services=vec![("window".into(),bad)];assert!(a.common_services().is_err());
 }
 a.services=vec![("display".into(),Binder::Local(3)),("ign".into(),Binder::Null)];
 assert_eq!(a.common_services().unwrap(),[("display",Binder::Local(3))]);
 a.services.clear();assert!(a.common_services().unwrap().is_empty());
 println!("Java hashes {work}");assert_eq!(work,0);
 assert_eq!(COMMON,expected.iter().map(|e|e.0).collect::<Vec<_>>());
}
""")

    def test_transaction(self):
        src=source("activity/transaction/mod")
        body=part(src,"pub(crate) const SCHEDULE_TRANSACTION:","mod delivery;")
        encode = source("activity/transaction/encode").removeprefix("use super::*;")
        body += encode
        body += source("activity/transaction/delivery").removeprefix("use super::*;")
        body += "\n" + part(source("activity/configuration"), "impl Rect {", "\n}") + "\n}"
        harness(r"""
mod bind{pub const DESCRIPTOR:&str="app";}
#[derive(Clone,Copy,PartialEq,Debug,Default)]struct Rect{left:i32,top:i32,right:i32,bottom:i32}
#[derive(Clone,PartialEq,Debug)]struct Configuration(i32);
impl Configuration{fn write(&self,w:&mut Writer){w.i32(self.0);}}
#[derive(Clone,PartialEq,Debug)]struct ActivityInfo;
impl ActivityInfo{fn write_to(&self,w:&mut Writer){w.i32(62);}}
#[derive(Clone,PartialEq,Debug)]struct Intent;
impl Intent{fn write_with_objects(&self,w:&mut Writer,_:&mut Vec<u64>,_:impl Fn(u32)->bool){w.i32(61);}}
fn push_binder(w:&mut Writer,o:&mut Vec<u64>,node:u64){
 o.push(w.bytes.len() as u64);w.i32(0x73622a85).i32(0x1000).i64(node as i64).i64(node as i64).i32(12);
}
mod transaction{
use super::*;
""" + body + r"""
pub fn run(){
 let token=Token::Node(73);
 // Independent String16 words, followed by a real offset-bearing token.
 for (text,words) in [
    (None,&[-1_i32][..]), (Some(""),&[0,0][..]),
    (Some("A"),&[1,65][..]), (Some("💫"),&[2,0xdcabd83du32 as i32,0][..]),
 ] {
    let items=[
        Item::Result{token,result:ActivityResult{who:text.map(str::to_owned),request:81,code:82,
            data:text.map(|_| Box::new(Intent))}},
        Item::NewIntent{token,intent:Box::new(Intent),referrer:text.map(str::to_owned)},
        Item::Launch(Box::new(LaunchActivity{
            token,intent:Intent,ident:63,info:ActivityInfo,config:Configuration(64),
            override_config:Configuration(65),device_id:66,referrer:text.map(str::to_owned),
            proc_state:67,forward:true,assist_token:Token::Node(74),
            activity_client_controller:Token::Null,shareable_activity_token:Token::Null,
            launched_from_bubble:false,task_fragment_token:Token::Null,
            initial_caller_info_access_token:Token::Null,window:Default::default(),
        })),
    ];
    let mut w=Writer::default();
    let mut slots=Vec::new();
    w.interface("app").i32(1).i32(1).i32(3);
    for (class,before) in [
        ("ActivityResultItem",&[1,1][..]),
        ("NewIntentItem",&[1,1,1,61][..]),
        ("LaunchActivityItem",&[1,61,63,1,62,1,64,1,65,66][..]),
    ] {
        w.string(&format!("android.app.servertransaction.{class}"));
        push_binder(&mut w,&mut slots,73);
        for &word in before.iter().chain(words){w.i32(word);}
        if class=="ActivityResultItem"{
            w.i32(81).i32(82);
            if text.is_some(){w.i32(1).i32(61);}else{w.i32(0);}
        }
        w.null_binder();
    }
    w.i32(67).i32(-1).i32(-1).i32(-1).i32(-1).i32(0).i32(1).i32(0);
    push_binder(&mut w,&mut slots,74);
    w.null_binder();w.null_binder();w.i32(0);w.null_binder();w.null_binder();w.i32(1);
    for _ in 0..9 {w.i32(0);}
    let (actual,offsets)=schedule(&items);
    assert_eq!(actual,w.bytes,"transaction text {text:?}");
    assert_eq!(offsets,slots,"transaction offsets {text:?}");
 }
 let mut probe=Writer::default();
 probe.i32(91);
 let mut slots=vec![7];
 Token::Null.write(&mut probe,&mut slots);
 assert_eq!(slots,[7]);
 let window=ActivityWindowInfo{
    embedded:true,
    task_bounds:Rect{left:-9,top:2,right:800,bottom:600},
    task_fragment_bounds:Rect{left:3,top:-2,right:127,bottom:95},
 };
 window.write(&mut probe);
 let exact=[91_i32,0x7362_2a85,0,0,0,0,0,0,1,-9,2,800,600,3,-2,127,95];
 assert_eq!(probe.bytes,exact.into_iter().flat_map(i32::to_le_bytes).collect::<Vec<_>>());
 let items=[Item::Stop{token},Item::NoResults{token:Token::Null},Item::Destroy{token,finished:true},
            Item::Relaunch{token,changes:3,global:Box::new(Configuration(7)),config:Box::new(Configuration(8)),window:Default::default()}];
 let mut expected=Writer::default();let mut offsets=vec![];
 for (i,class) in ["StopActivityItem","ActivityResultItem","DestroyActivityItem","ActivityRelaunchItem"].iter().enumerate(){
    expected.string(&format!("android.app.servertransaction.{class}"));
    if i==1{expected.null_binder();expected.i32(0);continue;}
    push_binder(&mut expected,&mut offsets,73);
    if i==2 {expected.i32(1);}
    if i==3 {expected.i32(-1).i32(-1).i32(3).i32(1).i32(7).i32(8).i32(8).i32(0).i32(1);for _ in 0..9{expected.i32(0);}}
 }
 let mut w=Writer{bytes:Vec::with_capacity(4096)};let mut objects=Vec::with_capacity(4);
 let (_,cost)=measured(||for item in &items{item.write(&mut w,&mut objects)});
 assert_eq!(w.bytes,expected.bytes);assert_eq!(objects,offsets);
 let (bytes,positions)=schedule(&items);
 let mut prefix=Writer::default();prefix.interface("app").i32(1).i32(1).i32(4);
 let at=prefix.bytes.len();prefix.bytes.extend(expected.bytes);assert_eq!(bytes,prefix.bytes);
 assert_eq!(positions,offsets.iter().map(|p|p+at as u64).collect::<Vec<_>>());
 println!("transaction allocations {cost:?}");assert_eq!(cost,(0,0));
}
}
fn main(){transaction::run()}
""")
        for field in ("result.who", "referrer", "self.referrer"):
            self.assertEqual(encode.count(f"writer.nullable_string({field}.as_deref())"), 1, field)

    def test_remote(self):
        harness(r"""
const BLACK:u32=0xff000000;
struct Meta{token:u64,slot:u32,generation:u32,width:u32,height:u32,opaque:u32}
struct Image{slot:Option<Meta>}
impl Meta{fn meta(&self)->&Self{self}}
#[derive(Clone,Copy)]
enum Source<'a>{Color(u32),Image{image:&'a Image,crop:[i32;4]}}
#[derive(Clone,Copy)]
struct Item<'a>{frame:[f32;4],clip:[i32;4],alpha:f32,opaque:bool,source:Source<'a>}
mod remote{
""" + source("display/surface_flinger/app_layers/remote") + r"""
}
fn main(){
 let screen=[10,12];
 let image=Image{slot:Some(Meta{token:99,slot:1,generation:17,width:10,height:12,opaque:1})};
 let color=Item{frame:[0.,0.,10.,12.],clip:[0,0,10,12],alpha:2.,opaque:false,source:Source::Color(0x123456)};
 let photo=Item{source:Source::Image{image:&image,crop:[1,2,9,11]},alpha:0.25,..color};
 let mut items=[color;8];items[3]=photo;
 let (scene,cost)=measured(||remote::scene(&items,screen));let scene=scene.unwrap();
 assert_eq!(scene.len(),644);assert_eq!(scene[..4],8u32.to_le_bytes());
 let mut expected=8u32.to_le_bytes().to_vec();
 for n in 0..8 {
   let image=n==3;
   expected.extend((if image{99u64}else{0}).to_le_bytes());
   for v in if image{[1u32,17,2,0]}else{[0,0,1,0xff123456]}{expected.extend(v.to_le_bytes());}
   for v in [0f32,0.,10.,12.]{expected.extend(v.to_le_bytes());}
   for v in [0i32,0,10,12]{expected.extend(v.to_le_bytes());}
   for v in if image{[1i32,2,9,11]}else{[0;4]}{expected.extend(v.to_le_bytes());}
   expected.extend((if image{0.25f32}else{1.}).to_le_bytes());expected.extend([0u8;4]);
 }
 assert_eq!(scene,expected);assert!(remote::scene(&[],screen).is_none());assert!(remote::scene(&[color;9],screen).is_none());
 for bad in [Item{alpha:f32::NAN,..color},Item{clip:[0,0,11,12],..color},Item{source:Source::Image{image:&image,crop:[0,1,11,8]},..photo}]{
   assert!(remote::scene(&[color,bad],screen).is_none());
 }
 println!("scene allocations {cost:?}");assert_eq!(cost,(1,0));
}
""")

    def test_bridge(self):
        src = source("activity/authority/file_bridge")
        for target in ("done","closed"):
            marker=target+".store(true, Ordering::Release);"
            assert src.count(marker)==1
            src=src.replace(marker,"super::STORES.fetch_add(1,Ordering::SeqCst);"+marker)
        pilot(host() + r"""
use std::sync::atomic::{AtomicUsize,Ordering};
static STORES:AtomicUsize=AtomicUsize::new(0);
mod bridge {
""" + src + r"""
use super::STORES;
pub fn run(){
 for (case,opcode,expected) in [("close",CLOSE,2),("overflow",WRITE,1),("eof",0,1)]{
   STORES.store(0,Ordering::SeqCst);
   let (bridge,client)=FileBridge::start(File::create(case).unwrap(),1).unwrap();
   let mut socket=UnixStream::from(OwnedFd::from(client));
   socket.set_read_timeout(Some(std::time::Duration::from_secs(3))).unwrap();
   if opcode==0{
     drop(socket);
     let deadline=std::time::Instant::now()+std::time::Duration::from_secs(3);
     while !bridge.is_closed() && std::time::Instant::now()<deadline{std::thread::yield_now();}
   }
   else{
     let frame=[opcode.to_be_bytes(),2u32.to_be_bytes()].concat();
     socket.write_all(&frame).unwrap();
     if opcode==CLOSE{
       let mut response=[0;8];socket.read_exact(&mut response).unwrap();
       assert_eq!(response.as_slice(),frame.as_slice());assert!(bridge.is_closed());
     }
   assert_eq!(socket.read(&mut [0u8;1]).unwrap(),0);
   }
   let count=STORES.load(Ordering::SeqCst);println!("{case} completion stores {count}");
   assert_eq!(count,expected);assert!(bridge.is_closed());assert_eq!(std::fs::metadata(case).unwrap().len(),0);
 }
}
}
fn main(){bridge::run()}
""")
