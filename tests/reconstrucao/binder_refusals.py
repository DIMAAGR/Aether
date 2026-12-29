"""AET-245. Real Binder service envelopes with inert dispatch and private stderr."""
import unittest

from .activity_owners import method
from .refusal_clients import run
from .selecao import ROOT


ANDROID = ROOT / "src/subsystems/android"
DISPLAY = "display/display_manager/mod"
WINDOW = "display/window_manager/dispatch"
SESSION = "display/window_session/protocol"
FACADES = "facades/dispatch"
PACKAGE = "package/authority/mod"
CLIENTS = [(DISPLAY, "answer", "display-manager"), (WINDOW, "control", "window-manager"),
           (FACADES, "answer_with_toast", "facades"), (PACKAGE, "answer", "package-authority")]


def source(path):
    return (ANDROID / (path + ".rs")).read_text()


def exercise(code):
    # Only dispatch and external dependencies are synthetic. Every service
    # uses the same real Binder writer and diagnostic vocabulary.
    binder = ANDROID / "binder"
    common = 'mod android {pub mod binder {\nconst TYPE_FD:u32=0;\n'
    common += f'#[path="{binder}/wire.rs"]pub mod wire;\n'
    common += f'#[path="{binder}/refusal.rs"]pub mod refusal;\n'
    return run(common + "}}\n" + BASE + code, closed=True)


BASE = r"""
use android::binder::wire::{Writer,Reader};
use std::{io,cell::Cell};
const STATUS_CODE:u32=8;
const UNKNOWN_TRANSACTION:i32=-74;
const PING:u32=10;
const INTERFACE:u32=11;
const DESCRIPTOR:&str="demo";
const SESSION:&str="session";
const REASON:&str="PRIVATE_SENTINEL\n🌙";
struct Call<'a>{node:u64,uid:u32,pid:u32,code:u32,parcel:&'a[u8],objects:&'a[u64]}
fn call(code:u32)->Call<'static> {
    Call{node:123456,uid:765432,pid:654321,code,parcel:&[],objects:&[]}
}
struct Parcel {bytes:Vec<u8>,offsets:Vec<u64>,file:bool}
impl Parcel {
    fn new(bytes:Vec<u8>,offsets:Vec<u64>)->Self{Self{bytes,offsets,file:false}}
    fn check(&self,bytes:&[u8]){
        assert!(self.bytes==bytes && self.offsets.is_empty() && !self.file);
    }
}
fn problem(code:i32,reason:&str)->Vec<u8>{
    let mut out=Writer::default();
    out.i32(code).string(reason).i32(0);
    out.bytes
}
struct Compositor<'a,'b>(&'a (),&'b ());
struct SettingsAuthority;
type ToastAction<'a>=&'a ();
fn descriptor(_:u64)->Option<&'static str>{Some(DESCRIPTOR)}
thread_local!{static DISPATCHED:Cell<usize>=Cell::new(0)}
"""


SYNC = r"""
enum Refusal {Exception(i32,String)}
fn response(c:&Call)->Result<Parcel,Refusal>{
    DISPATCHED.set(DISPATCHED.get()+1);
    if c.code==1 {return Err(Refusal::Exception(-3,REASON.into()))}
    assert_eq!(c.code,2);
    Ok(Parcel{bytes:vec![3;24],offsets:vec![0],file:true})
}
struct Display;
struct Window {root:u64}
struct Facades;
struct Package;
impl Display {fn dispatch(&self,c:&Call)->Result<Parcel,Refusal>{response(c)}}
impl Window {
    fn dispatch(&self,c:&Call,_:&mut Compositor)->Result<Parcel,Refusal>{response(c)}
    fn window_id(&self,_:u64)->Option<usize>{None}
}
impl Facades {
    fn dispatch(&self,_:Option<&SettingsAuthority>,c:&Call,_:&str,
                _:impl FnMut(ToastAction<'_>)->io::Result<bool>)->Result<Parcel,Refusal>{response(c)}
}
impl Package {
    fn dispatch(&self,c:&Call)->Result<Vec<u8>,Refusal>{response(c).map(|p|p.bytes)}
}
fn main(){
    for index in 0..4 {
        let invoke=|c:&Call|match index {
            0=>Display.answer(c),
            1=>Window{root:123456}.control(c,&mut Compositor(&(),&())),
            2=>Facades.answer_with_toast("demo",None,c,|_|unreachable!()),
            _=>Package.answer(c),
        };
        invoke(&call(PING)).check(&[]);
        let mut desc=Writer::default();
        desc.string(DESCRIPTOR);
        invoke(&call(INTERFACE)).check(&desc.bytes);
        invoke(&call(1)).check(&problem(-3,REASON));
        let reply=invoke(&call(2));
        assert_eq!(reply.bytes,[3;24]);
        assert_eq!(reply.file,index!=3);
        assert_eq!(reply.offsets.len(),usize::from(index!=3));
        invoke(&call(99)).check(&UNKNOWN_TRANSACTION.to_le_bytes());
    }
    assert_eq!(DISPATCHED.get(),8);
}
"""


WINDOWS = r"""
struct Answer {parcel:Parcel,drawn:Option<u32>}
struct Sessions;
struct Refusal {exception:i32,reason:String}
const EX_SECURITY:i32=-1;
const FINISH_DRAWING:u32=20;
const SET_ON_BACK_INVOKED_CALLBACK_INFO:u32=21;
const RELAYOUT_ASYNC:u32=22;
const UPDATE_REQUESTED_VISIBLE_TYPES:u32=23;
const ON_RECTANGLE_ON_SCREEN_REQUESTED:u32=24;
const REPORT_SYSTEM_GESTURE_EXCLUSION_CHANGED:u32=25;
impl Sessions {
    fn dispatch(&self,node:u64,owner:(u32,u32),c:&Call,_:&mut Compositor)->Result<Answer,Refusal>{
        assert_eq!((node,owner),(123456,(765432,654321)));
        DISPATCHED.set(DISPATCHED.get()+1);
        if c.code==1{return Err(refused(-3,REASON))}
        Ok(Answer{parcel:Parcel::new(vec![],vec![]),drawn:Some(owner.1)})
    }
}
fn main(){
    let invoke=|c:&Call| Sessions.answer((765432,654321),c,&mut Compositor(&(),&()));
    for code in 20..=25 {
        let bad=invoke(&call(code));
        assert_eq!(bad.drawn,None);
        bad.parcel.check(&problem(-1,"not the session's process"));
        let ok=invoke(&Call{pid:0,..call(code)});
        assert_eq!(ok.drawn,Some(654321));
        ok.parcel.check(&[]);
    }
    for bad in [Call{uid:88,..call(1)},Call{pid:0,..call(1)}]{
        invoke(&bad).parcel.check(&problem(-1,"not the session's process"));
    }
    let rejected=invoke(&call(1));
    rejected.parcel.check(&problem(-3,REASON));
    assert_eq!(rejected.drawn,None);
    assert_eq!(DISPATCHED.get(),7);
}
"""


ASYNC = r"""
struct Facades {profile:Profile}
struct Profile;
impl Profile{fn supports(&self,_:u64)->bool{true}}
struct Package;
const NOTIFY_DEX_LOAD:u32=1;
const VIBRATOR_MANAGER_NODE:u64=5;
const PERFORM_HAPTIC_FEEDBACK:u32=7;
const AUDIO_NODE:u64=8;
const AUDIO:&str="audio";
const APP_WIDGET_NODE:u64=9;
const VOICE_INTERACTION_NODE:u64=10;
const VOICE_INTERACTION:&str="voice";
const NOTIFY_ACTIVITY_EVENT_CHANGED:u32=1;
mod audio { pub const PLAY_SOUND_EFFECT:u32=1;pub fn told(_:u32)->bool{false} }
mod widgets {pub const NOTIFY_INHERITANCE:u32=2;pub const DESCRIPTOR:&str="widget";}
fn virtual_key_feedback(_: &Call,_:&str)->Result<bool,()>{unreachable!()}
impl Facades {fn sound_effect(&mut self,_:&Call)->Result<(),()>{unreachable!()}}
fn main(){
    let mut w=Writer::default();w.interface(DESCRIPTOR);
    let _:()=Package.oneway(&Call{parcel:&w.bytes,..call(NOTIFY_DEX_LOAD)});
    let _:()=Package.oneway(&call(1));
    let mut widget=Writer::default();widget.interface(widgets::DESCRIPTOR);
    let mut facades=Facades{profile:Profile};
    let _:()=facades.oneway(&Call{parcel:&widget.bytes,node:9,..call(2)},"demo");
    let _:()=facades.oneway(&call(2),"demo");
}
"""


def refused(label, code=1, exception=-3):
    return (f"level=WARN event=binder.refused service={label} "
            f"code={code} exception={exception}\n").encode()


def notice(label, code):
    return f"level=WARN event=binder.unanswered service={label} code={code}\n".encode()


class BinderRefusals(unittest.TestCase):
    def test_clients(self):
        body = SYNC
        expected = b""
        for owner, (path, name, label) in zip(["Display", "Window", "Facades", "Package"], CLIENTS):
            body += f"impl {owner} {{\n" + """
    fn reply_flags(&self,_:u64,code:u32)->u32{if code==99{STATUS_CODE}else{0}}
""" + method(source(path), name) + "\n}\n"
            expected += refused(label) + notice(label, 99)
        self.assertTrue(exercise(body) == expected, "unexpected diagnostic or number of replies")

    def test_session(self):
        text = source(SESSION)
        body = WINDOWS + method(text, "refused") + "\nimpl Sessions {\n" + method(text, "answer") + "\n}"
        expected = b"".join(refused("window-session", n, -1) for n in [*range(20, 26), 1, 1])
        self.assertTrue(exercise(body) == expected + refused("window-session"))

    def test_oneway(self):
        body = ASYNC
        for label, path in [("Facades", FACADES), ("Package", PACKAGE)]:
            operation = method(source(path), "oneway")
            self.assertNotRegex(operation, r"write_refusal\(|Parcel::new\(|Writer::default\(")
            body += f"impl {label} {{\n" + operation + "\n}\n"
        self.assertTrue(exercise(body) == notice("package-authority", 1) + notice("facades", 2))

    def test_sources(self):
        for path, name, label in CLIENTS + [(SESSION, "answer", "window-session")]:
            with self.subTest(label=label):
                body = method(source(path), name)
                self.assertEqual(body.count("crate::android::binder::refusal::write_refusal("), 1)
                self.assertIn(f'"{label}"', body)
                self.assertNotRegex(body, r"eprintln!|\.string\(&reason\)")
        for path in [FACADES, PACKAGE]:
            self.assertIn("refusal::notice(", method(source(path), "oneway"))
        components = source("package/authority/components")
        self.assertNotIn("provider {authority} not in sight", components)
        self.assertNotIn("not matched uid=", components)
        self.assertNotIn("eprintln!", components)
        for event in ["package.provider_absent", "package.activity_unmatched"]:
            self.assertEqual(components.count(f"event={event}"), 1)
        vocabulary = source("binder/refusal")
        for operation in ["display-release-callback", "window-first-draw", "window-release-callback",
                          "facade-release-observer", "facade-release-alarm", "facade-release-clipboard",
                          "facade-release-device", "facade-release-client"]:
            self.assertIn(f'"{operation}"', vocabulary)
        for path, name in [(DISPLAY, "died"), (WINDOW, "answer"),
                           (WINDOW, "forget_last"), (FACADES, "died")]:
            with self.subTest(path=path, function=name):
                body = method(source(path), name)
                self.assertNotIn("eprintln!", body)
                self.assertEqual(body.count("refusal::report_io("), 5 if path == FACADES else 1)
