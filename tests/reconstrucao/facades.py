"""AET-249. Isolated QuickCore facade calls, no host service or app data."""
import unittest

from .account_choice import counter, part
from .binder_export import local_binder
from .selecao import ROOT, function
from .constant_modules import pilot
from .facade_owners import mounted
from .wire_text import HARNESS


def example(module, case, dispatch=False):
    android = ROOT / "src/subsystems/android"
    facade = (android / "facades/mod.rs").read_text()
    wire = (android / "binder/wire.rs").read_text()
    wire = counter(wire, "pub(crate) fn interface(&mut self, descriptor: &str) -> &mut Self {", "TOKENS")
    wire = counter(wire, "pub(crate) fn interface(&mut self, descriptor: &str) -> io::Result<()> {", "CHECKS")
    folder = android / "facades" / module
    source = mounted(folder) if folder.is_dir() else folder.with_suffix(".rs").read_text()
    if module == "absent":
        source = counter(source, "fn service(node: u64) -> Option<&'static Absent> {", "LOOKUPS")
    if module == "app_ops":
        table = ROOT / "tests/fixtures/quickcore/r1-app-ops.tsv"
        source = source.replace("../../../../tests/fixtures/quickcore/r1-app-ops.tsv", str(table))
        source = counter(source, "fn find(op: i32) -> Option<Op> {", "LOOKUPS")
    body = (HARNESS.split("const VALUES:")[0]
            + "mod wire{\n" + wire + "}\n"
            + FIXTURE + function(facade, "malformed") + "\n"
            + function(facade, "unanswered") + "\n" + function(facade, "finish") + "\n")
    if module == "content":
        current = next(line for line in facade.splitlines() if line.startswith("const USER_CURRENT:"))
        body += current + "\n" + CONTENT
    if module == "discovery":
        host = (android / "binder/host_service/contract.rs").read_text()
        body += DISCOVERY + function(host, "push_binder") + "\n" + function(host, "push_stable_binder") + "\n"
        body += local_binder(host)
    if dispatch:
        facade = (android / "facades/dispatch.rs").read_text()
        prefix = part(facade, "        let mut request = Reader::with_objects(call.parcel, call.objects);\n        let mut reply",
                      "            (NOTIFICATION_NODE, code)")
        account = part(facade, "            (ACCOUNT_NODE, _) =>", "            (node, _) if node >= FIRST_ABSENT_NODE")
        notify = part(facade, "            (CONTENT_NODE, content::NOTIFY)", "            (INPUT_NODE, REGISTER_INPUT_DEVICES_CHANGED_LISTENER)")
        body += DISPATCH + prefix + account + notify + "_=>unreachable!()}Ok(reply.bytes)}}\n"
    diagnostic = "fn note(args: std::fmt::Arguments<'_>) { eprintln!(\"{args}\"); }"
    pilot(body + "mod " + module + "{\n" + source + "\n" + diagnostic + "\n"
          + case + "\n}fn main(){" + module + "::run()}")


FIXTURE = r"""
use std::{io,cell::{RefCell,Cell},collections::BTreeSet,sync::{Arc,Weak}};
static TOKENS:AtomicUsize=AtomicUsize::new(0);
static CHECKS:AtomicUsize=AtomicUsize::new(0);
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
const EX_BAD_PARCELABLE:i32=-2;
const EX_UNSUPPORTED_OPERATION:i32=-7;
const EX_ILLEGAL_ARGUMENT:i32=-3;
const EX_SECURITY:i32=-1;
const EX_NULL_POINTER:i32=-4;
const FIRST_ABSENT_NODE:u64=300;
mod android{
    pub mod binder{
        pub struct FixturePrincipal;
        impl FixturePrincipal{pub fn matches_visual_context(s:&[u8])->bool{s==b"visual"}}
    }
    pub mod settings{pub fn public_namespace(_:&str)->bool{false}}
    pub mod display{pub const VIRTUAL_KEYBOARD_ID:i32=-1;}
}
mod virtual_keys{
    pub const PATH:&str="fixture";pub const KEYS:&[(i32,i32,i32,&[(i32,i32,i32)])]=&[];
    pub const DESCRIPTOR:&str="fixture";
}
#[derive(Debug)]
enum Refusal{Exception(i32,String)}
struct Call<'a>{node:u64,code:u32,uid:u32,security_context:&'a[u8],objects:&'a[u64],parcel:&'a[u8]}
fn call<'a>(code:u32,w:&'a Writer,objects:&'a[u64])->Call<'a>{
    Call{node:1,code,uid:42,security_context:b"visual",objects,parcel:&w.bytes}
}
struct Parcel{bytes:Vec<u8>}
impl Parcel{fn new(bytes:Vec<u8>,objects:Vec<u64>)->Self{assert!(objects.is_empty());Self{bytes}}}
trait App{
    fn send(&self,handle:u32,code:u32,parcel:Parcel)->io::Result<()>;
    fn watch(&self,handle:u32)->io::Result<()>;
    fn forget(&self,handle:u32,dead:bool)->io::Result<()>;
}
#[derive(Default)]
struct Recorder{
    fail:Cell<u32>,events:RefCell<Vec<(u32,bool)>>,sent:RefCell<Vec<(u32,u32,Vec<u8>)>>
}
impl App for Recorder{
    fn watch(&self,h:u32)->io::Result<()>{
        self.events.borrow_mut().push((h,true));
        if h==self.fail.get(){return Err(io::ErrorKind::NotFound.into())}Ok(())
    }
    fn forget(&self,h:u32,dead:bool)->io::Result<()>{
        if dead{assert_eq!(h,7);}self.events.borrow_mut().push((h,false));Ok(())
    }
    fn send(&self,h:u32,code:u32,p:Parcel)->io::Result<()>{
        self.sent.borrow_mut().push((h,code,p.bytes));
        if h==self.fail.get(){return Err(io::ErrorKind::NotFound.into())}Ok(())
    }
}
"""

CONTENT = r"""
struct Caller{target_sdk:i32}
struct SettingsAuthority{callers:fn(u32)->Option<Caller>}
impl SettingsAuthority{fn can_observe_global(&self,_:u32,_:&str)->bool{false}}
struct Facades<'a,A:App>{
    app:&'a A,observers:BTreeSet<u32>,uri_observers:Vec<content::UriObserver>,authorities:BTreeSet<String>,
    accounts:Weak<[u32]>,account_types:Arc<[u32]>,account_listeners:usize,
}
impl<'a,A:App> Facades<'a,A>{
    fn fixture(app:&'a A)->Self{
        let types:Arc<[u32]>=Arc::from([14,19]);
        Self{app,observers:BTreeSet::new(),uri_observers:vec![],authorities:BTreeSet::new(),
             accounts:Arc::downgrade(&types),account_types:types,account_listeners:0}
    }
}
"""

DISPATCH = r"""

const ACCOUNT_NODE:u64=2;
const CONTENT_NODE:u64=1;
fn descriptor(n:u64)->Option<&'static str>{
    match n{ACCOUNT_NODE=>Some("Accounts"),CONTENT_NODE=>Some(content::DESCRIPTOR),_=>None}
}
mod accounts{
    use super::*;
    pub(super) fn answer(accounts:&mut Weak<[u32]>,listeners:&mut usize,types:&[u32],
             _: &Call<'_>,package:&str,request:&mut Reader<'_>,reply:&mut Writer)->Result<(),Refusal>{
        assert_eq!(types,[14,19]);assert_eq!(package,"demo");finish(request)?;
        *listeners=accounts.strong_count();reply.i32(23);Ok(())
    }
}
impl<A:App> Facades<'_,A>{
    fn selected(&mut self,call:&Call<'_>,package:&str)->Result<Vec<u8>,Refusal>{
"""

class Facades(unittest.TestCase):
    def test_audio_attribute_markers(self):
        android = ROOT / "src/subsystems/android"
        audio_front = (android / "facades/audio/mod.rs").read_text()
        markers = part(audio_front, "use crate::core::constants::android::parcel::{", "mod client;")
        audio = (android / "facades/audio/volume.rs").read_text()
        channels = (android / "facades/channels/protocol.rs").read_text()
        channel = function(channels.replace("pub(in super::super) ", ""), "skip_attributes")
        pilot(f"""
use crate::core::constants::android::binder::TYPE_FD;
{markers}
#[path="{android}/binder/wire.rs"] mod wire;
""" + function(audio, "attributes") + "\n" + channel + r"""
use std::io::{self, ErrorKind::{InvalidData,Unsupported}};
use wire::Reader;
mod bundle {
    pub fn envelope(r:&mut super::Reader)->std::io::Result<i32>{r.i32()}
}
fn parse(words:&[i32],channel:bool)->(io::Result<()>,u64){
    let bytes=words.iter().flat_map(|x|x.to_le_bytes()).collect::<Vec<_>>();
    let mut r=Reader::new(&bytes);
    let result=if channel {skip_attributes(&mut r)}else{attributes(&mut r)};
    (result,r.position())
}
fn main(){
    for channel in [false,true] {
        for fields in [&[1,0,0,0,0,1,-1,-1977][..],&[1,0,0,0,0,0,1,1,65,-1977][..]]{
            let (result,at)=parse(fields,channel);
            result.unwrap();
            assert_eq!(at,fields.len() as u64*4);
        }
    }
    assert_eq!(parse(&[0],false).0.unwrap_err().kind(),InvalidData);
    assert!(parse(&[0],true).0.is_ok());
    let with_bundle=[1,0,0,0,0,0,0,1980,0];
    assert!(parse(&with_bundle,false).0.is_ok());
    assert_eq!(parse(&with_bundle,true).0.unwrap_err().kind(),Unsupported);
    let negative=[1,0,0,0,0,0,-1,-1977];
    assert!(parse(&negative,false).0.is_ok());
    assert_eq!(parse(&negative,true).0.unwrap_err().kind(),InvalidData);
}
""")
        for path in ("audio/mod.rs", "channels/protocol.rs"):
            consumer = (android / "facades" / path).read_text()
            self.assertNotIn("-1977", consumer)
            self.assertIn("AUDIO_ATTRIBUTES_FLATTEN_TAGS", consumer)
            self.assertIn("AUDIO_ATTRIBUTES_NULL_BUNDLE", consumer)

    def test_audio_clients(self):
        example("audio", r"""
mod bundle {
    pub fn envelope(_: &mut super::Reader<'_>)->std::io::Result<()> { unreachable!() }
}
fn holder(client:&str,h:u32)->Holder{
    Holder{client:client.into(),gain:GAIN,flags:0,callback:h,dispatcher:Some(h),
           lost:LOSS_TRANSIENT,notified:true}
}
fn invoke(a:&mut Audio,app:&Recorder,code:u32,w:&Writer,objects:&[u64])->Result<Vec<u8>,Refusal>{
    let mut out=Writer::default();
    a.answer(app,&call(code,w,objects),"demo",&mut Reader::with_objects(&w.bytes,objects),&mut out)?;
    Ok(out.bytes)
}
pub(super) fn run(){
    for code in [ABANDON_FOCUS,UNREGISTER_FOCUS_CLIENT] {
        let abandon=code==ABANDON_FOCUS;
        for name in [None,Some("missing"),Some("top"),Some("first")] {
            let app=Recorder::default();
            let mut a=Audio::default();
            a.stack=vec![holder("first",11),holder("top",12)];
            let mut w=Writer::default();
            let mut objects=vec![];
            if abandon {w.handle(&mut objects,12);}
            w.nullable_string(name);
            if abandon {w.i32(0).string("demo");}
            let out=invoke(&mut a,&app,code,&w,&objects).unwrap();
            assert_eq!(out,if abandon{REQUEST_GRANTED.to_le_bytes().to_vec()}else{vec![]});
            let target=match name {Some("top")=>Some(12),Some("first")=>Some(11),_=>None};
            assert_eq!(*app.events.borrow(),target.into_iter().map(|h|(h,false)).collect::<Vec<_>>());
            assert_eq!(a.stack.len(),if target.is_some(){1}else{2});
            let signal=abandon && name==Some("top");
            assert_eq!(a.stack[0].lost,if signal{0}else{LOSS_TRANSIENT});
            let sent=app.sent.borrow();
            assert_eq!(sent.len(),usize::from(signal));
            if signal {
                let mut expected=Writer::default();
                expected.interface(DISPATCHER).i32(GAIN).string("first");
                assert_eq!(sent[0],(11,DISPATCH_FOCUS_CHANGE,expected.bytes));
            }
        }
        let app=Recorder::default();
        let mut a=Audio::default();a.stack.push(holder("top",12));
        let mut bad=Writer::default();
        if abandon {bad.null_binder();}
        bad.i32(-2);
        assert!(matches!(invoke(&mut a,&app,code,&bad,&[]),Err(Refusal::Exception(EX_BAD_PARCELABLE,_))));
        assert_eq!(a.stack.len(),1);assert!(app.events.borrow().is_empty());
    }
    let app=Recorder::default();
    let mut a=Audio::default();a.stack=vec![holder("first",11),holder("top",12)];
    a.stack[0].notified=false;
    let mut w=Writer::default();let mut objects=vec![];
    w.handle(&mut objects,12);w.string("top");
    assert!(matches!(invoke(&mut a,&app,ABANDON_FOCUS,&w,&[]),Err(Refusal::Exception(EX_BAD_PARCELABLE,_))));
    assert_eq!(a.stack.len(),2);assert!(app.events.borrow().is_empty());
    invoke(&mut a,&app,ABANDON_FOCUS,&w,&objects).unwrap();
    assert_eq!(a.stack[0].lost,0);assert!(app.sent.borrow().is_empty());
    for (name,tag) in [(None,false),(Some("other"),false),(Some("demo"),true)] {
        let mut a=Audio::default();let before=a.volume;
        let mut w=Writer::default();
        w.i32(3).i32(1).i32(0).nullable_string(name);
        let code=if tag {w.i32(-2);SET_VOLUME_WITH_ATTRIBUTION}else{SET_VOLUME};
        let expected=if tag{EX_BAD_PARCELABLE}else{EX_SECURITY};
        assert!(matches!(invoke(&mut a,&Recorder::default(),code,&w,&[]),Err(Refusal::Exception(e,_)) if e==expected));
        assert_eq!(a.volume,before);
    }
}
""")
        client = (ROOT / "src/subsystems/android/facades/audio/client.rs").read_text()
        self.assertEqual(client.count("self.position(&client)"), 1)

    def test_quota(self):
        example("content", r"""
fn register(f:&mut Facades<'_,Recorder>,h:u32,name:&str)->Result<(),Refusal>{
    let settings=SettingsAuthority{callers:|uid|(uid==42).then_some(Caller{target_sdk:35})};
    let mut w=Writer::default();let mut o=vec![];
    w.i32(1).i32(1).string8(Some(name)).i32(1);w.handle(&mut o,h);w.i32(0).i32(35);
    f.observer(Some(&settings),&call(REGISTER,&w,&o),&mut Reader::with_objects(&w.bytes,&o))
}
pub(super) fn run(){
    let app=Recorder::default();let mut f=Facades::fixture(&app);
    let uri="content://media/fixture";
    app.fail.set(7);
    assert!(register(&mut f,7,uri).is_err());assert!(f.observers.is_empty()&&f.uri_observers.is_empty());
    app.fail.set(0);app.events.take();
    for _ in 0..1024{register(&mut f,7,uri).unwrap();}
    assert_eq!(app.events.take(),[(7,true)]);
    assert!(register(&mut f,7,uri).is_err());
    assert!(register(&mut f,8,uri).is_err());
    register(&mut f,9,"content://settings/system/example").unwrap();
    let mut w=Writer::default();let mut o=vec![];w.handle(&mut o,7);
    f.observer(Some(&SettingsAuthority{callers:|_|Some(Caller{target_sdk:35})}),
         &call(UNREGISTER,&w,&o),&mut Reader::with_objects(&w.bytes,&o)).unwrap();
    assert!(f.uri_observers.is_empty());
    assert_eq!((app.events.take(),f.observers),(vec![(9,true),(7,false)],BTreeSet::from([9])));
}
""")

    def test_batch(self):
        example("content", r"""
pub(super) fn run(){
    let app=Recorder::default();let mut f=Facades::fixture(&app);
    let base="content://media/rows";
    f.uri_observers.push(UriObserver{uri:base.into(),handle:7,descendants:true});
    f.uri_observers.push(UriObserver{uri:base.into(),handle:8,descendants:false});
    let mut list:Vec<_>=(0..257).map(|i|format!("{base}/{i}")).collect();list.push(base.into());
    list.push("content://media/rows2".into());
    app.sent.borrow_mut().reserve(8);
    let (_,cost)=measured(||f.changed(0,&list,Some((7,true))));
    let expected=|h,own:bool,flags,uris:&[String]|{
        let mut w=Writer::default();w.interface("android.database.IContentObserver");
        w.i32(own.into()).i32(uris.len() as i32);
        for s in uris{w.i32(1).i32(1).string8(Some(s));}
        w.i32(flags).i32(0);(h,ON_CHANGE_ETC,w.bytes)
    };
    assert_eq!(app.sent.take(),[expected(7,true,0,&list[..256]),expected(7,true,0,&list[256..258]),
        expected(8,false,0,&list[257..258])]);
    f.changed(SKIP_DESCENDANTS,&list[257..],Some((8,false)));assert!(app.sent.take().is_empty());
    let (_,none)=measured(||f.changed(0,&list[258..],None));assert_eq!(none,(0,0));
    assert_eq!(cost.0,3,"only the parcel of each receiver may allocate");
}
""")

    def test_clipboard(self):
        example("clipboard", r"""
fn clip(icon:i32)->Writer{
    let mut w=Writer::default();
    w.i32(1).i32(1).string8(None).i32(0).i32(-1).i64(0).i32(0).i32(0).i32(-1)
        .i32(icon).i32(1).i32(1).string8(Some("hello"));
    w.bytes.extend([3;32768]);w.string("demo").i32(-1).i32(0).i32(0);w
}
pub(super) fn run(){
    let app=Recorder::default();let mut board=Clipboard::default();
    let submit=|board:&mut Clipboard,w:&Writer,context:&[u8]|{
        let mut c=call(SET,w,&[]);c.security_context=context;
        board.answer(&app,&c,"demo",&mut Reader::new(&w.bytes),&mut Writer::default())
    };
    assert!(matches!(submit(&mut board,&clip(1),b"other"),Err(Refusal::Exception(EX_UNSUPPORTED_OPERATION,_))));
    let w=clip(0);
    let (result,denied)=measured(||submit(&mut board,&w,b"other"));
    assert!(matches!(result,Err(Refusal::Exception(EX_SECURITY,_))));
    assert!(board.clip.is_none()&&app.sent.take().is_empty());
    let (result,accepted)=measured(||submit(&mut board,&w,b"visual"));result.unwrap();
    let current=board.clip.as_ref().unwrap();
    assert!(current.has_text);assert_eq!(current.description,36);
    assert_ne!(&current.data[16..24],&[0;8]);assert_eq!(current.data[24..],w.bytes[28..28+current.data.len()-24]);
    // The refusal string replaces the retained payload. No extra clip copy.
    assert_eq!(denied,accepted);
}
""")

    def test_callbacks(self):
        example("clipboard", r"""
pub(super) fn run(){
    let app=Recorder::default();let mut board=Clipboard::default();
    TOKENS.store(0,Relaxed);board.changed(&app);assert_eq!(TOKENS.load(Relaxed),0);
    board.listeners=vec![3,4,5];app.sent.borrow_mut().reserve(3);
    let (_,cost)=measured(||board.changed(&app));
    let tokens=TOKENS.load(Relaxed);
    let mut expected=Writer::default();expected.interface(LISTENER);
    assert_eq!(app.sent.take(),[3,4,5].map(|h|(h,DISPATCH_CHANGED,expected.bytes.clone())));
    app.fail.set(4);board.changed(&app);
    assert_eq!(app.sent.take(),[3,4,5].map(|h|(h,DISPATCH_CHANGED,expected.bytes.clone())));
    assert_eq!(board.died(4),Some(4));assert_eq!(board.died(4),None);
    board.release(&app).unwrap();board.release(&app).unwrap();
    assert_eq!(app.events.take(),[(3,false),(5,false)]);
    assert_eq!((tokens,cost.0),(1,3));
}
""")

    def test_keys(self):
        example("keyboard", r"""
fn ask(id:i32,mask:i32,keys:&[i32],end:i32,extra:bool)->(Writer,(usize,usize),bool){
    let mut w=Writer::default();w.i32(id).i32(mask).i32(keys.len() as i32);
    for k in keys{w.i32(*k);}
    w.i32(end);if extra{w.i32(1);}
    let mut reply=Writer::default();reply.bytes.reserve(8192);reply.i32(0);
    let (result,cost)=measured(||query(&call(HAS_KEYS,&w,&[]),&mut Reader::new(&w.bytes),&mut reply));
    if result.is_err(){assert_eq!(reply.bytes,[0;4]);}
    (reply,cost,result.is_ok())
}
pub(super) fn run(){
    let mut keys=[501;1024];keys[0]=4;keys[512]=19;keys[1023]=113;
    let (result,cost,ok)=ask(-1,0x101,&keys,1024,false);
    assert!(ok);let mut expected=Writer::default();expected.i32(0).i32(1).i32(1024);
    for i in 0..1024{expected.i32(matches!(i,0|512|1023).into());}
    assert_eq!(result.bytes,expected.bytes);
    assert_eq!(ask(-1,0x201,&[],0,false).0.bytes,[0;12]);
    for (id,mask) in [(0,0x101),(-1,1)]{
        let (reply,_,ok)=ask(id,mask,&[4],1,false);assert!(ok);
        assert_eq!(reply.bytes,[0,0,0,0,0,0,0,0,1,0,0,0,0,0,0,0]);
    }
    assert!(!ask(-1,0x101,&keys,10,false).2);
    assert!(!ask(-1,0x101,&[7;1025],1025,false).2);
    assert!(!ask(-1,0x101,&[7],1,true).2);
    let mut w=Writer::default();w.i32(-1).i32(0x101).i32(2).i32(4);
    assert!(query(&call(HAS_KEYS,&w,&[]),&mut Reader::new(&w.bytes),&mut Writer::default()).is_err());
    assert_eq!(cost,(0,0));
}
""")

    def test_app_ops_text(self):
        example("app_ops", r"""
fn invoke(code:u32,w:&Writer,objects:&[u64])->Result<Vec<u8>,i32>{
    let mut r=Reader::with_objects(&w.bytes,objects);
    let mut out=Writer::default();
    answer(&call(code,w,objects),"demo",true,false,&mut r,&mut out)
        .map_err(|Refusal::Exception(code,_)|code)?;
    Ok(out.bytes)
}
pub(super) fn run(){
    for tag in [None,Some(""),Some("💫")] {
        let mut w=Writer::default();
        w.i32(92).i32(42).string("demo").nullable_string(tag);
        assert_eq!(invoke(CHECK_RAW,&w,&[]).unwrap(),[0;4]);
        w.i32(0).nullable_string(None).i32(1);
        let mut expected=Writer::default();
        expected.i32(1).i32(if tag.is_some(){12}else{8}).i32(0).i32(92);
        if let Some(text)=tag{expected.string(text);}
        expected.string("demo");
        assert_eq!(invoke(NOTE,&w,&[]).unwrap(),expected.bytes);
        w.i32(0);
        assert_eq!(invoke(NOTE,&w,&[]),Err(EX_BAD_PARCELABLE));
    }
    let mut w=Writer::default();w.i32(92).i32(42).i32(-1);
    assert_eq!(invoke(CHECK,&w,&[]),Err(EX_SECURITY));
    let mut w=Writer::default();w.i32(92).i32(42).string("demo").i32(-2);
    assert_eq!(invoke(CHECK_RAW,&w,&[]),Err(EX_BAD_PARCELABLE));
    let mut w=Writer::default();w.i32(92).i32(42).string("demo").i32(-1).i32(1).i32(-2).i32(0);
    assert_eq!(invoke(NOTE,&w,&[]),Err(EX_BAD_PARCELABLE));
    for name in [None,Some("demo"),Some("other")] {
        let mut w=Writer::default();let mut slots=vec![];
        w.i32(OP_NONE).nullable_string(name).i32(1);
        w.handle(&mut slots,4);
        if name==Some("other"){
            assert_eq!(invoke(START_WATCHING_WITH_FLAGS,&w,&slots),Err(EX_SECURITY));
        }else{
            assert_eq!(invoke(START_WATCHING_WITH_FLAGS,&w,&slots),Ok(vec![]));
            for bad in [&[][..],&[0][..],&[slots[0],slots[0]][..]] {
                assert_eq!(invoke(START_WATCHING_WITH_FLAGS,&w,bad),Err(EX_BAD_PARCELABLE));
            }
        }
    }
    let mut w=Writer::default();w.i32(OP_NONE).i32(-1);w.null_binder();
    assert_eq!(invoke(START_WATCHING,&w,&[]),Ok(vec![]));
}
""")

    def test_modes(self):
        example("app_ops", r"""
pub(super) fn run(){
    let rows:Vec<_>=TABLE.lines().filter(|l|!l.starts_with('#')).map(|l|l.split('\t').collect::<Vec<_>>()).collect();
    assert_eq!(rows.len(),149);
    let mut total=0;let mut same=0;
    for (code,row) in rows.iter().enumerate(){
        let switch=row[1].parse::<usize>().unwrap();
        let expected=if rows[switch][3]!="-" {1}else{rows[switch][2].parse::<i32>().unwrap()};
        LOOKUPS.store(0,Relaxed);
        assert_eq!(mode(code as i32).unwrap(),expected);total+=LOOKUPS.load(Relaxed);
        if switch==code{same+=1;}
    }
    for (op,uid,name,all,install,expected) in [
        (92,42,"demo",true,false,0),(66,42,"demo",false,true,0),
        (92,42,"demo",false,true,3),(66,42,"demo",true,false,3),
        (92,41,"demo",true,true,EX_SECURITY),(66,42,"other",true,true,EX_SECURITY),
        (-1,1,"other",true,true,EX_ILLEGAL_ARGUMENT),(149,42,"demo",true,true,EX_ILLEGAL_ARGUMENT)
    ]{
        let mut w=Writer::default();w.i32(op).i32(uid).string(name);
        let mut out=Writer::default();
        let result=answer(&call(CHECK,&w,&[]),"demo",all,install,&mut Reader::new(&w.bytes),&mut out);
        if expected<0{assert!(matches!(result,Err(Refusal::Exception(code,_)) if code==expected));}
        else{result.unwrap();assert_eq!(out.bytes,expected.to_le_bytes());}
    }
    assert_eq!(total,2*rows.len()-same);
}
""")

    def test_dispatch(self):
        example("content", r"""
pub(super) fn run(){
    let app=Recorder::default();let mut f=Facades::fixture(&app);
    let mut w=Writer::default();w.interface("Accounts");
    let mut c=call(1,&w,&[]);c.node=ACCOUNT_NODE;
    assert_eq!(f.selected(&c,"demo").unwrap(),[0,0,0,0,23,0,0,0]);
    let mut w=Writer::default();w.interface(DESCRIPTOR).i32(1).i32(1).i32(1).string8(Some("content://notes/1"));
    w.null_binder();w.i32(0).i32(0).i32(0).i32(35).string("demo");
    let c=call(NOTIFY,&w,&[]);
    assert!(matches!(f.selected(&c,"demo"),Err(Refusal::Exception(EX_SECURITY,_))));
    f.admit_authority("content://notes");
    CHECKS.store(0,Relaxed);
    assert_eq!(f.selected(&c,"demo").unwrap(),[0;4]);
    let checks=CHECKS.load(Relaxed);
    assert_eq!(named(&c).unwrap(),["content://notes/1"]);
    let mut bad=Writer::default();bad.interface("wrong");
    assert!(matches!(f.selected(&call(NOTIFY,&bad,&[]),"demo"),Err(Refusal::Exception(EX_SECURITY,_))));
    assert!(Notice::read(&call(NOTIFY,&bad,&[])).is_err());
    assert_eq!((f.account_listeners,checks),(1,1));
}
""", dispatch=True)

    def test_notify_context(self):
        example("content", r"""
pub(super) fn run(){
    let app=Recorder::default();let mut f=Facades::fixture(&app);
    let uri="content://notes/fixture";
    f.admit_authority(uri);
    f.uri_observers.push(UriObserver{uri:uri.into(),handle:3,descendants:false});
    for (user,package,context) in [(0,"demo",b"visual".as_slice()),(1,"demo",b"visual"),
            (0,"other",b"visual"),(0,"demo",b"outside")]{
        let mut w=Writer::default();w.interface(DESCRIPTOR).i32(1).i32(1).i32(1).string8(Some(uri));
        w.null_binder();w.i32(0).i32(0).i32(user).i32(35).string(package);
        let mut c=call(NOTIFY,&w,&[]);c.security_context=context;
        let accepted=f.selected(&c,"demo").is_ok();let sent=app.sent.take().len();
        println!("user={user} package={package} visual={} accepted={accepted} sent={sent}",context==b"visual");
        if context!=b"visual"{assert!(!accepted&&sent==0);}
        if context==b"visual"&&user==0&&package=="demo"{assert!(accepted&&sent==1);}
    }
}
""", dispatch=True)

DISCOVERY = r"""
const TYPE_BINDER:u32=0x7362_2a85;
const DISCOVERY_NODE:u64=101;
const FIRST_CONNECTOR_NODE:u64=401;
enum Stability{System=12}
"""


class FacadesExtras(unittest.TestCase):
    def test_absent(self):
        example("absent", r"""
pub(super) fn run(){
    let mut counts=BTreeSet::new();
    assert_eq!(offers().count(),18);
    for (name,node) in offers(){
        let entry=&SERVICES[(node-FIRST_ABSENT_NODE) as usize];
        assert_eq!(descriptor(node),Some(entry.descriptor));assert!(!known(node,0));
        for &(code,words) in entry.answers{
            assert!(known(node,code));
            for permitted in [false,true]{
                let w=Writer::default();let mut c=call(code,&w,&[]);c.node=node;
                let mut reply=Writer::default();reply.i32(0);
                LOOKUPS.store(0,Relaxed);
                let result=answer(permitted,&c,&mut reply);
                counts.insert(LOOKUPS.load(Relaxed));
                if name=="rollback" || (name=="wifi" && matches!(code,61|63) && !permitted){
                    let Err(Refusal::Exception(EX_SECURITY,message))=result else{panic!()};
                    if name=="wifi"{assert!(message.contains("WAKE_LOCK"));}
                    else{assert!(message.contains(ROLLBACK_CALLS[code as usize-1]));}
                    assert_eq!(reply.bytes,[0;4]);
                }else{
                    result.unwrap();let mut expected=Writer::default();expected.i32(0);
                    for &word in words{expected.i32(word);}
                    if name=="wifi" && code==42{no_connection(&mut expected);}
                    assert_eq!(reply.bytes,expected.bytes,"{name} {code}");
                }
            }
        }
    }
    for node in [0,FIRST_ABSENT_NODE-1,FIRST_ABSENT_NODE+18,u64::MAX]{
        assert_eq!(descriptor(node),None);assert!(!known(node,1));
    }
    assert_eq!(counts,BTreeSet::from([1]));
}
""")

    def test_discovery(self):
        example("discovery", r"""
fn open(d:&mut Discovery,app:&Recorder,h:u32)->Result<u64,Refusal>{
    let mut w=Writer::default();let mut o=vec![];
    w.handle(&mut o,h);w.i32(1);
    let mut reply=Writer::default();let mut offsets=vec![];
    d.connect(app,&mut Reader::with_objects(&w.bytes,&o),&mut reply,&mut offsets)?;
    assert_eq!(offsets,[0]);
    Ok(Reader::with_objects(&reply.bytes,&offsets).nullable_local_binder().unwrap().unwrap())
}
pub(super) fn run(){
    let app=Recorder::default();let mut d=Discovery::default();
    assert!(matches!(open(&mut d,&app,7),Err(Refusal::Exception(EX_SECURITY,_))));
    assert!(app.events.take().is_empty());
    d.allowed=true;
    let first=open(&mut d,&app,7).unwrap();assert!(d.died(&app,7));assert!(!d.died(&app,7));
    let mut w=Writer::default();w.i32(451);
    let mut old=call(3,&w,&[]);old.node=first;
    assert!(d.answer(&app,&old,&mut Reader::new(&w.bytes)).is_err());
    let second=open(&mut d,&app,8).unwrap();
    let stale=d.answer(&app,&old,&mut Reader::new(&w.bytes));
    let recipients:Vec<_>=app.sent.take().into_iter().map(|(h,_,_)|h).collect();
    println!("same node={} accepted={} recipients={recipients:?}",first==second,stale.is_ok());
    let mut current=call(3,&w,&[]);current.node=second;
    d.answer(&app,&current,&mut Reader::new(&w.bytes)).unwrap();
    let sent=app.sent.take();assert_eq!(sent.len(),1);assert_eq!((sent[0].0,sent[0].1),(8,2));
    d.release(&app).unwrap();d.release(&app).unwrap();
    assert_eq!(app.events.take(),[(7,true),(7,false),(8,true),(8,false)]);
}
""")
