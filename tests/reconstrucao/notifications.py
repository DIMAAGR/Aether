"""AET-249. Notification parsing, channel lists, replies and toast ownership."""
import unittest

from .facade_owners import mounted

from .account_choice import counter
from .selecao import ROOT, function, pilot
from .constant_modules import CORE
from .wire_text import HARNESS


def example(module, case):
    android = ROOT / "src/subsystems/android"
    binder = android / "binder"
    root = android / "facades"
    facade = (root / "mod.rs").read_text()
    parcel = (binder / "parcel/mod.rs").read_text()
    limit = next(l for l in parcel.splitlines() if "const MAX_PARCEL:" in l)
    body = (HARNESS.split("const VALUES:")[0] + limit + "\n"
            + f'#[path="{binder}/wire.rs"] pub mod wire;\n'
            + f'#[path="{binder}/kept.rs"] mod kept;\n'
            + f'#[allow(unfulfilled_lint_expectations)] #[path="{binder}/bundle/mod.rs"] pub mod bundle;\n'
            + FIXTURE
            + function(facade, "malformed") + "\n" + function(facade, "unanswered") + "\n"
            + function(facade, "finish") + "\n")
    for name in ("channels", "notification", "toast"):
        source = mounted(root / name) if (root / name / "mod.rs").exists() else (root / f"{name}.rs").read_text()
        if name == "notification":
            source = counter(source, "fn plain(text: &str, limit: usize, lines: bool) -> String {", "PLAIN")
        body += "mod " + name + "{\n" + source + "\n"
        if name == module:
            body += case
        body += "\n}\n"
    pilot(CORE + body + "fn main(){" + module + "::run()}\n")


FIXTURE = r"""
use crate::core::constants::units::KIB;
fn note(args: std::fmt::Arguments<'_>) { eprintln!("{args}"); }
use std::io;
use toast::ToastAction;
static PLAIN:AtomicUsize=AtomicUsize::new(0);
const EX_BAD_PARCELABLE:i32=-2;
const EX_UNSUPPORTED_OPERATION:i32=-7;
const EX_ILLEGAL_ARGUMENT:i32=-3;
const EX_ILLEGAL_STATE:i32=-5;
const EX_SECURITY:i32=-1;
mod android {pub mod binder {
    pub use crate::bundle;
    pub struct FixturePrincipal;
    impl FixturePrincipal{pub fn matches_visual_context(context:&[u8])->bool{context==b"visual"}}
}}
mod platforms {pub mod window_actions {
    pub enum Reply{Tapped(u64),Dismissed(u64),Button(u64,u8)}
}}
#[derive(Debug)]
enum Refusal{Exception(i32,String)}
struct Call<'a>{code:u32,uid:u32,security_context:&'a[u8],objects:&'a[u64],parcel:&'a[u8]}
struct Parcel{bytes:Vec<u8>}
impl Parcel{fn new(bytes:Vec<u8>,objects:Vec<u64>)->Self{assert!(objects.is_empty());Self{bytes}}}
trait App{
    fn send(&self,handle:u32,code:u32,parcel:Parcel)->io::Result<()>;
    fn watch(&self,handle:u32)->io::Result<()>;
    fn forget(&self,handle:u32,dead:bool)->io::Result<()>;
}
struct Facades<'a,A:App>{app:&'a A,toast:Option<toast::Visible>}
"""


class Notifications(unittest.TestCase):
    def test_vibration_words(self):
        android = ROOT / "src/subsystems/android"
        protocol = (android / "facades/channels/protocol.rs").read_text()
        protocol = protocol.replace("pub(in super::super) ", "")
        methods = "\n".join(function(protocol, name) for name in
                            ("invalid", "size", "skip_sound", "skip_alerts"))
        pilot(CORE + f"""
use crate::core::constants::android::binder::TYPE_FD;
#[path="{android}/binder/wire.rs"] mod wire;
use std::io;
use wire::Reader;
""" + methods + r"""
fn main(){
    for n in [-1_i32,0,1,3] {
        for width in [4,8] {
            let mut bytes=n.to_le_bytes().to_vec();
            bytes.resize(4+n.max(0) as usize*width,0x57);
            bytes.extend(79_i32.to_le_bytes());
            let mut r=Reader::new(&bytes);
            r.skip_nullable_words(width).unwrap();
            assert_eq!(r.i32().unwrap(),79);
            assert!(r.is_empty());
        }
    }
    for n in [-2_i32,2,i32::MAX] {
        let mut bytes=n.to_le_bytes().to_vec();
        bytes.extend(77_i64.to_le_bytes());
        let mut r=Reader::new(&bytes);
        assert_eq!(r.skip_nullable_words(8).unwrap_err().kind(),io::ErrorKind::InvalidData);
        assert_eq!(r.position(),4);
        assert_eq!(r.i64().unwrap(),77);
    }
    let mut overflow=Reader::new(&[2,0,0,0]);
    assert_eq!(overflow.skip_nullable_words(usize::MAX).unwrap_err().kind(),io::ErrorKind::InvalidData);
    let mut bytes=Vec::new();
    // A four-byte stride would mistake the second duration for a flag.
    for word in [0_i32,1,2,10,0,0,0,0,99] {bytes.extend(word.to_le_bytes());}
    let mut r=Reader::new(&bytes);
    skip_alerts(&mut r).unwrap();
    assert_eq!(r.i32().unwrap(),99);
    for end in 0..32 {
        assert!(skip_alerts(&mut Reader::new(&bytes[..end])).is_err());
    }
}
""")
        notification = (android / "facades/notification.rs").read_text()
        self.assertNotIn("fn words(", notification)
        self.assertEqual(notification.count(".skip_nullable_words(4)"), 2)
        self.assertIn("request.skip_nullable_words(8)", notification)
        self.assertIn("request.skip_nullable_words(8)", methods)

    def test_text(self):
        example("notification", r"""
pub(super) fn run(){
    let cases=[
        ("",0,false,""),("x",0,false,"…"),("    ",4,false,""),
        (" ä\t\r\nβ ",90,true,"ä  \nβ"),(" ä\t\r\nβ ",90,false,"ä   β"),
        ("ab🙂é",6,true,"ab🙂…"),("ab🙂",5,false,"ab…"),("éé",4,false,"éé"),
        ("\u{2003}x\u{2003}",10,true,"x"),("a\n",2,true,"a"),
        ("a\u{0085}b",3,false,"a b"),("a \n",2,true,"a …")
    ];
    for (s,n,lines,out) in cases {assert_eq!(plain(s,n,lines),out);}
    let s="  abc\n🙂".repeat(700);
    let (text,cost)=measured(||plain(&s,MAX_TEXT,true));
    assert!(text.starts_with("abc\n🙂"));assert!(text.ends_with('…'));
    assert_eq!(cost,(1,0),"one bounded output buffer");
}
""")

    def test_actions(self):
        example("notification", r"""
fn make(count:i32,bad:bool)->(Writer,Vec<u64>){
    let mut w=Writer::default();let mut offsets=vec![];
    w.i32(count);
    for i in 0..count {
        w.i32(1).i32(0).i32(1).string8(Some(if i==1{"  "}else{" A "}));
        if i==0 {w.i32(0);} else {
            let node=i64::from(i)+10;
            w.i32(1);offsets.push(w.bytes.len() as u64);
            w.i32(0x7362_2a85).i32(0).i64(node).i64(node).i32(12);
        }
        w.i32(-1).i32(i32::from(bad && i+1==count)).i64(0).i64(0);
    }
    w.i32(0).i32(0).i32(0).i32(0).i32(0).i32(1).string8(Some("tail"));
    (w,offsets)
}
pub(super) fn run(){
    let (w,offsets)=make(64,false);
    let mut r=Reader::with_objects(&w.bytes,&offsets);
    let mut notice=Notice::default();PLAIN.store(0,Relaxed);
    tail(&mut r,&mut notice,false).unwrap();
    let normalized=PLAIN.load(Relaxed);
    assert_eq!(notice.actions,[("A".into(),12),("A".into(),13),("A".into(),14)]);
    assert_eq!(notice.channel.as_deref(),Some("tail"));assert!(r.is_empty());
    let (w,offsets)=make(64,true);
    let mut partial=Notice::default();
    let error=tail(&mut Reader::with_objects(&w.bytes,&offsets),&mut partial,false).unwrap_err();
    assert_eq!(error.kind(),std::io::ErrorKind::Unsupported);
    assert!(partial.actions.is_empty() && partial.channel.is_none());
    let (w,mut offsets)=make(6,false);offsets.pop();
    assert!(tail(&mut Reader::with_objects(&w.bytes,&offsets),&mut partial,false).is_err());
    let (w,offsets)=make(65,false);
    assert_eq!(tail(&mut Reader::with_objects(&w.bytes,&offsets),&mut partial,false).unwrap_err().kind(),InvalidData);
    assert_eq!(normalized,4,"only normalize eligible slots until three readable actions");
}
""")

    def test_reply(self):
        example("channels", r"""
pub(super) fn run(){
    let mut c=Channels::default();
    let key=(Some("session-tag".into()),9);
    let notice=Notice{content:Some(14),delete:Some(15),actions:vec![("go".into(),16)],..Notice::default()};
    c.active.insert(key.clone(),(1,notice));
    let (answers,cost)=measured(||[
        c.answered(Reply::Tapped(1)),c.answered(Reply::Button(1,0)),
        c.answered(Reply::Button(1,8)),c.answered(Reply::Dismissed(2))
    ]);
    assert_eq!(answers,[Some(14),Some(16),None,None]);
    assert_eq!(c.active.len(),1);
    assert_eq!(c.answered(Reply::Dismissed(1)),Some(15));
    assert!(c.active.is_empty());assert_eq!(c.answered(Reply::Dismissed(1)),None);
    c.active.insert(key,(2,Notice{flags:notification::AUTO_CANCEL,..Notice::default()}));
    assert_eq!(c.answered(Reply::Tapped(1)),None);
    assert_eq!(c.active.len(),1);
    assert_eq!(c.answered(Reply::Tapped(2)),None);assert!(c.active.is_empty());
    assert_eq!(cost,(0,0),"retained replies copied the tag");
}
""")


    def test_groups(self):
        example("channels", r"""
fn list(c:&mut Channels,code:u32)->(Vec<u8>,(usize,usize)){
    let mut w=Writer::default();w.string("demo");
    if code==LIST{w.string("demo").i32(0);}
    let call=Call{code,uid:42,security_context:b"visual",objects:&[],parcel:&w.bytes};
    let mut output=Writer::default();output.bytes.reserve(MAX_REPLY);
    let (result,cost)=measured(||c.answer(&call,"demo",&mut Reader::new(&w.bytes),
        &mut output,|_|unreachable!()));
    result.unwrap();(output.bytes,cost)
}
fn check(c:&mut Channels)->[(usize,usize);2]{
    let mut output=Writer::default();
    output.i32(1).i32(c.groups.len() as i32);
    if !c.groups.is_empty(){output.string(GROUP);}
    for g in c.groups.values(){
        output.i32(1);
        write_marked(&mut output,Some(&g.id));write_marked(&mut output,Some(&g.name));
        write_marked(&mut output,g.description.as_deref());
        let members:Vec<_>=c.live().filter(|x|x.group.as_ref()==Some(&g.id)).collect();
        output.i32(1).string(SLICE).i32(members.len() as i32);
        if !members.is_empty(){output.string(CHANNEL);}
        for x in members{output.i32(1);x.write(&mut output);}
        output.i32(g.blocked).i32(g.locked_fields);
    }
    let (actual,groups)=list(c,LIST_GROUPS);assert_eq!(actual,output.bytes);
    let mut output=Writer::default();
    output.i32(1).i32(c.live().count() as i32);
    if c.live().next().is_some(){output.string(CHANNEL);}
    for x in c.live(){output.i32(1);x.write(&mut output);}
    let (actual,channels)=list(c,LIST);assert_eq!(actual,output.bytes);
    [groups,channels]
}
pub(super) fn run(){
    let mut c=Channels::default();check(&mut c);
    for n in 0..20{
        let g=format!("g{n}");
        c.create_group(Group{id:g.clone(),name:g.clone(),description:None,blocked:0,locked_fields:0}).unwrap();
        if n==0{continue}
        for i in 0..4{
            let id=format!("id{i}-{n}");
            c.create(Channel{id:id.clone(),name:Some(id.clone()),description:None,importance:3,
                 bypass_dnd:0,lockscreen:-1000,alerts:vec![0;16],locked_fields:0,task_shown:0,
                 vibration:0,badge:0,deleted:0,group:Some(g.clone()),audio:vec![0;8],blockable:0,
                 bubbles:-1,original_importance:3,parent:None,conversation:None,demoted:0,
                 important_conversation:0,deleted_time:-1,locked_default_app:0}).unwrap();
            if i==2{c.channels.get_mut(&id).unwrap().delete();}
        }
    }
    let costs=check(&mut c);
    println!("LIST_GROUPS and LIST {costs:?}");
    assert!(costs[0].0<=2 && costs[0].1==0 && costs[1]==(2,0),"per-group or LIST scratch: {costs:?}");
}
""")

    def test_toast(self):
        example("toast", r"""
use std::cell::{Cell,RefCell};
#[derive(Default)]
struct Recorder{fail:Cell<bool>,events:RefCell<Vec<(u32,u32)>>}
impl App for Recorder{
    fn watch(&self,h:u32)->io::Result<()>{
        self.events.borrow_mut().push((h,10));
        if h==8 && self.fail.get(){return Err(io::ErrorKind::NotFound.into())}Ok(())
    }
    fn forget(&self,h:u32,dead:bool)->io::Result<()>{
        self.events.borrow_mut().push((h,if dead{12}else{11}));Ok(())
    }
    fn send(&self,h:u32,code:u32,p:Parcel)->io::Result<()>{
        let mut w=Writer::default();w.interface(CALLBACK);assert_eq!(p.bytes,w.bytes);
        self.events.borrow_mut().push((h,code));Ok(())
    }
}
fn show(f:&mut Facades<'_,Recorder>,receipt:Option<bool>)->Result<i32,Refusal>{
    let mut w=Writer::default();let mut offsets=vec![];
    w.string("demo");w.handle(&mut offsets,7);
    w.i32(1).i32(1).string8(Some("hello")).i32(0).i32(1).i32(0);
    w.handle(&mut offsets,8);
    let mut out=Writer::default();
    f.text_toast(&Call{code:ENQUEUE,uid:42,security_context:b"visual",objects:&offsets,parcel:&w.bytes},
       "demo",&mut Reader::with_objects(&w.bytes,&offsets),&mut out,
       |a|{assert!(matches!(a,ToastAction::Show("hello",false)));Ok(receipt.unwrap())})?;
    Ok(i32::from_le_bytes(out.bytes.try_into().unwrap()))
}
pub(super) fn run(){
    let app=Recorder::default();let mut f=Facades{app:&app,toast:None};
    app.fail.set(true);assert!(show(&mut f,None).is_err());assert!(f.toast.is_none());
    assert_eq!(app.events.take(),[(7,10),(8,10),(7,11)]);
    app.fail.set(false);assert_eq!(show(&mut f,Some(false)).unwrap(),0);assert!(f.toast.is_none());
    assert_eq!(app.events.take(),[(7,10),(8,10),(7,11),(8,11)]);
    assert_eq!(show(&mut f,Some(true)).unwrap(),1);
    assert_eq!(show(&mut f,None).unwrap(),0);
    assert_eq!(app.events.take(),[(7,10),(8,10),(8,SHOWN)]);
    f.toast.as_mut().unwrap().died(&app,7);
    assert!(f.toast_deadline(Instant::now(),||Ok(true)).unwrap().is_none());
    assert!(f.toast_deadline(Instant::now(),||unreachable!()).unwrap().is_none());
    assert_eq!(app.events.take(),[(7,12),(8,HIDDEN),(8,11)]);
}
""")

    def test_trailing(self):
        example("channels", r"""
pub(super) fn run(){
    let mut observed=vec![];
    for code in [CANCEL_ALL,CANCEL_WITH_TAG,DELETE,DELETE_GROUP]{
        for bad in [false,true]{
            let mut c=Channels::default();
            c.active.insert((Some("tag".into()),2),(5,Notice::default()));
            c.active.insert((Some("tag".into()),3),(6,Notice{flags:notification::FOREGROUND_SERVICE,..Notice::default()}));
            c.create_group(Group{id:"g".into(),name:"G".into(),description:None,blocked:0,locked_fields:0}).unwrap();
            c.create(Channel{id:"x".into(),name:Some("X".into()),description:None,importance:3,
                 bypass_dnd:0,lockscreen:-1000,alerts:vec![0;16],locked_fields:0,task_shown:0,
                 vibration:0,badge:0,deleted:0,group:Some("g".into()),audio:vec![0;8],blockable:0,
                 bubbles:-1,original_importance:3,parent:None,conversation:None,demoted:0,
                 important_conversation:0,deleted_time:-1,locked_default_app:0}).unwrap();
            let mut w=Writer::default();w.string("demo");
            match code{
                CANCEL_ALL=>w.i32(0),
                CANCEL_WITH_TAG=>w.string("demo").string("tag").i32(2).i32(0),
                DELETE=>w.string("x"),
                DELETE_GROUP=>w.string("g"),
                _=>unreachable!(),
            };
            if bad{w.i32(42);}
            let mut withdrawn=vec![];
            let result=c.answer(&Call{code,uid:42,security_context:b"visual",objects:&[],parcel:&w.bytes},
                "demo",&mut Reader::new(&w.bytes),&mut Writer::default(),|a|{
                    let ToastAction::Withdraw(n)=a else{panic!()};withdrawn.push(n);Ok(true)
                });
            assert!(c.active.contains_key(&(Some("tag".into()),3)));
            if bad{
                assert!(matches!(result,Err(Refusal::Exception(EX_BAD_PARCELABLE,_))));
                observed.push((c.active.len(),withdrawn.len(),c.groups.len(),c.live().count(),c.channels["x"].deleted_time));
            }else{
                result.unwrap();
                if matches!(code,CANCEL_ALL|CANCEL_WITH_TAG){
                    assert_eq!(withdrawn,[5]);assert_eq!(c.active.len(),1);
                }else{
                    assert!(withdrawn.is_empty());assert_eq!(c.live().count(),0);
                    assert_eq!(c.groups.is_empty(),code==DELETE_GROUP);
                }
            }
        }
    }
    assert_eq!(observed,[(2,0,1,1,-1);4]);
    let mut w=Writer::default();w.string("demo").string(DEFAULT_CHANNEL).i32(42);
    let result=Channels::default().answer(&Call{code:DELETE,uid:42,security_context:b"visual",
        objects:&[],parcel:&w.bytes},"demo",&mut Reader::new(&w.bytes),&mut Writer::default(),|_|unreachable!());
    assert!(matches!(result,Err(Refusal::Exception(EX_ILLEGAL_ARGUMENT,_))));
}
""")
