"""AET-249/253. Synthetic routes and behavior, with historical tests excluded."""
import hashlib
from pathlib import Path
import unittest

from .selecao import pilot

ROOT = Path(__file__).resolve().parents[2] / "src/subsystems/android"
BINDER = ROOT / "binder/host_service"
FACADES = ROOT / "facades"


class FacadeOwners(unittest.TestCase):
    def route(self, folder, **owners):
        self.assertFalse(folder.with_suffix(".rs").exists(), folder)
        root = (folder / "mod.rs").read_text()
        for leaf, names in owners.items():
            self.assertEqual(root.count(f"\nmod {leaf};"), 1)
            source = (folder / f"{leaf}.rs").read_text()
            for name in names.split():
                self.assertRegex(source, rf"fn {name}[(<]")
                self.assertNotRegex(root, rf"fn {name}[(<]")
            self.assertNotIn("#[test]", source)
        return root

    def block(self, root, start, end, expected):
        begin = root.index(start)
        stop = root.index(end, begin) + len(end) if end else len(root)
        self.assertEqual(hashlib.sha256(root[begin:stop].encode()).hexdigest(), expected)

    def test_binder(self):
        s = self.route(BINDER, contract="push_binder run", client="new transact_answering",
                       registration="register domain service_handle")
        self.block(s, "#[test]\nfn void_calls", "\n}\n", "1ece37e79702d2e1458baced2a85a1e5dc17974c4e3df79ebbd6f4554457bacd")
        self.block(s, "#[test]\nfn reentrant_callbacks", "", "fd9ad219e861ea7070119deb7f0b70fbf9768bf0176eb883a05f260b4f310dce")

    def test_facades(self):
        s = self.route(FACADES, offers="read supports offers pixel_size",
                       state="new register_device_listener", dispatch="dispatch reply_flags")
        self.block(s, "    #[cfg(test)]\n    pub(crate) fn answer(", "\n    }\n",
                   "2dd1f92000a0be3971df3f342716fb28068df140e90947f2615ef5a324d6e174")
        self.assertIn("#[cfg(test)]\nmod tests;", s)

    def test_accounts(self):
        s = self.route(FACADES / "accounts", visibility="resolved token",
                       session="asks_account_types", protocol="put answer")
        self.block(s, "    #[cfg(test)]\n    pub(crate) fn with_accounts_in", "\n    }\n",
                   "d998dc90c7aa1497d78d770bd70e6c5a4b7e9badd07b112909c3b9b335d9fbaf")
        self.assertIn("#[cfg(test)]\nmod tests;", s)
        self.assertIn("#[cfg(test)]\nuse protocol::{VAL_INTEGER, VAL_STRING, visibilities};", s)
        protocol = (FACADES / "accounts/protocol.rs").read_text()
        for tag in ("VAL_STRING", "VAL_INTEGER"):
            self.assertIn(f"pub(super) const {tag}:", protocol)

    def test_vault(self):
        self.route(FACADES / "accounts/vault", codec="escape encode_u32 load_or_create_keys",
                   directory="accounts_dir load_index", revision="stamp list_public change")

    def test_audio(self):
        s = self.route(FACADES / "audio", client="known answer", volume="rescale drop_unused")
        self.assertIn("#[cfg(test)]\nmod tests;", s)

    def test_channels(self):
        self.route(FACADES / "channels", protocol="invalid known answer",
                   publication="enqueue live")

    def test_connectivity(self):
        s = self.route(FACADES / "connectivity", projection="known read",
                       callbacks="refresh answer")
        self.block(s, "#[cfg(test)]\nmod tests {", "",
                   "3fa469a6325e0458714330fb67256d05b83ad32fe7fda89202a3dc285df0a57a")

    def test_media_session(self):
        s = self.route(FACADES / "media_session", protocol="invalid serves",
                       playback="moved controlled", publication="node")
        self.assertIn("#[cfg(test)]\nmod tests;", s)

    def test_callback(self):
        client = (BINDER / "client.rs").read_text()
        contract = (BINDER / "contract.rs").read_text()
        projection = method(contract, "borrowed") if "fn borrowed(" in contract else ""
        body = method(client, "transact_answering").replace("super::super::", "")
        self.assertIn("self.domain().free_buffer(SLOT)?", contract)
        pilot(COMMON + r"""
use std::io::Write as _;
const ACCEPT_FDS:u32=16;const CLEAR_BUF:u32=32;const ONE_WAY:u32=1;
const STATUS_CODE:u32=8;const INVALID_OPERATION:i32=-38;
struct Parcel{clear:bool,bytes:Vec<u8>,offsets:Vec<u64>}
impl Parcel{fn new(bytes:Vec<u8>,offsets:Vec<u64>)->Self{Self{clear:false,bytes,offsets}}}
struct ReceivedParcel{parcel:Parcel,reply:bool,flags:u32,binder:u64,uid:u32,pid:u32,code:u32,security_context:Vec<u8>}
enum Delivery{Parcel(ReceivedParcel),DeadReply,Node{},Other}
struct Call<'a>{node:u64,pid:u32,uid:u32,code:u32,security_context:&'a[u8],parcel:&'a[u8],objects:&'a[u64]}
struct Domain(RefCell<Vec<u32>>);
impl Domain{
 fn submit_parcel(&self,_:i64,reply:bool,_:u32,_:u32,flags:u32,_:&Parcel)->io::Result<()>{
  self.0.borrow_mut().push(if reply{flags}else{flags+100}); Ok(())}
 fn free_buffer(&self,slot:u32)->io::Result<()>{assert_eq!(slot,1);self.0.borrow_mut().push(2);Ok(())}
}
struct Client{domain:Domain,tid:i64,calls:RefCell<Vec<Delivery>>}
impl<'a> Call<'a>{
""" + projection + r"""
}
impl Client{
 fn next(&self,slot:u32,_:bool,_:Option<()>)->io::Result<Option<Delivery>>{
  assert_eq!(slot,1);Ok(self.calls.borrow_mut().pop())}
""" + body + r"""
}
fn main(){
 for mode in 0..4{
 let item=|reply|Delivery::Parcel(ReceivedParcel{reply,flags:u32::from(mode==2),binder:4,pid:5,uid:6,code:7,
  security_context:vec![8],parcel:Parcel::new(vec![9],vec![10])});
 let c=Client{tid:0,domain:Domain(Default::default()),calls:RefCell::new(if mode==3{vec![Delivery::DeadReply]}else{vec![item(true),item(false)]})};
 let result=c.transact_answering(1,2,3,&Parcel::new(vec![],vec![]),&mut |r|{
   assert_eq!((r.node,r.pid,r.uid,r.code),(4,5,6,7));assert_eq!(r.security_context,[8]);assert_eq!(r.parcel,[9]);assert_eq!(r.objects,[10]);
   c.domain.0.borrow_mut().push(1);(mode==0).then(||Parcel::new(vec![],vec![]))});
 assert_eq!(result.err().map(|e|e.kind()),[None,None,Some(ErrorKind::InvalidData),Some(ErrorKind::NotConnected)][mode]);
 assert_eq!(*c.domain.0.borrow(),[vec![116,1,2,0],vec![116,1,2,8],vec![116,2],vec![116]][mode]);
 }
}
""")
        self.assertIn("Call::borrowed(&nested)", client)
        self.assertIn("Call::borrowed(&call)", contract)

    def test_oneway(self):
        code = (FACADES / "dispatch.rs").read_text()
        branch = code[code.index("let accepted = "):].split("if !accepted")[0]
        pilot(COMMON + r"""
const VOICE_INTERACTION_NODE:u64=4;const NOTIFY_ACTIVITY_EVENT_CHANGED:u32=3;
const VOICE_INTERACTION:&str="voice";
struct Profile(bool);
impl Profile{fn supports(&self,_:u64)->bool{hit();self.0}}
struct Call{node:u64,code:u32}
struct Reader(u32);
impl Reader{
 fn interface(&mut self,_:&str)->Result<(),()>{self.0+=1;Ok(())}
 fn binder_token(&self)->Result<(),()>{Ok(())}
 fn i32(&self)->Result<(),()>{Ok(())}
 fn is_empty(&self)->bool{self.0==1}
}
struct App{profile:Profile}
impl App{fn answer(&self,call:Call)->(bool,u32){let mut request=Reader(0);
""" + branch + r"""
(accepted, request.0)}}
fn main(){
 for granted in [false,true]{let a=App{profile:Profile(granted)};
 for (node,code) in [(5,3),(4,2),(4,3)]{
 let expected=node==4&&code==3;
 assert_eq!(a.answer(Call{node,code}),(expected&&granted,u32::from(expected&&granted)));
 assert_eq!(take(),expected as usize);
 }}}
""")

    def test_visibility(self):
        protocol = (FACADES / "accounts/protocol.rs").read_text()
        revision = (FACADES / "accounts/vault/revision.rs").read_text()
        for src, name in [(protocol, "rec"), (revision, "record")]:
            expr = next(l.strip()[3:-2] for l in src.splitlines()
                        if "visibility.contains_key(" in l and "MAX_ENTRIES" in l)
            pilot(COMMON + r"""
const MAX_ENTRIES:usize=2;
struct Counts(usize,bool);
impl Counts{fn len(&self)->usize{self.0}fn contains_key(&self,_:&str)->bool{hit();self.1}}
struct Record{visibility:Counts}
fn main(){
 for len in [0,1,2,3]{for found in [false,true]{
 let target="a";let package="a";let _=(target,package);
 let """ + name + "=Record{visibility:Counts(len,found)};let refused=" + expr + r""";
 assert_eq!(refused,len>=2&&!found);assert_eq!(take(),usize::from(len>=2));
 }}}
""")

    def test_refresh(self):
        src = (FACADES / "accounts/vault/revision.rs").read_text()
        code = method(src, "read") + method(src, "change")
        if "fn read_in(" in src:
            code += method(src, "read_in")
        pilot(COMMON + r"""
use std::path::{Path,PathBuf};
type Records=Vec<u32>;
const MAX_ACCOUNTS:usize=64;
struct Lock;
impl Lock{fn lock(&self)->io::Result<()>{Ok(())} fn lock_shared(&self)->io::Result<()>{Ok(())}}
fn lock(_:&Path)->io::Result<Lock>{Ok(Lock)}
fn stamp(_:&Path)->io::Result<Option<u64>>{Ok(None)}
fn ensure_private_dir(_:&Path)->io::Result<()>{Ok(())}
fn save_all(_:&Path,x:&Records)->io::Result<()>{assert_eq!(x,&[9,3]);Ok(())}
#[derive(Default)] struct Vault{records:Records,seen:Option<u64>,loaded:bool,fail:bool}
impl Vault{
 fn directory(&mut self)->io::Result<PathBuf>{hit();Ok(PathBuf::from("."))}
 fn refresh(&mut self,_:&Path)->io::Result<()>{if self.fail{return Err(ErrorKind::Interrupted.into())}self.records=vec![9];Ok(())}
 fn replace(&mut self,x:Records){self.records=x;}
""" + code + r"""
}
fn main(){
 let mut v=Vault::default();
 v.change(|_|Ok::<_,io::Error>(())).unwrap();assert_eq!(take(),1);
 let mut calls=0;
 v.change(|r|{calls+=1;r.push(3);Ok::<_,io::Error>(())}).unwrap();
 assert_eq!((v.records.clone(),calls,take()),(vec![9,3],2,1));
 v.fail=true;
 assert_eq!(v.change(|_|->io::Result<()>{panic!()}).unwrap_err().kind(),ErrorKind::Interrupted);
 assert_eq!(v.records,[9,3]);assert_eq!(take(),1);
}
""")

    def test_focus(self):
        src = (FACADES / "audio/client.rs").read_text()
        code = method(src, "died")
        pilot(COMMON + r"""
struct Holder(u32);
impl Holder{fn holds(&self,h:u32)->bool{hit();self.0==h}}
trait App{} impl App for (){}
struct Audio{stack:Vec<Holder>,removed:Vec<usize>}
impl Audio{
 fn remove(&mut self,_:&impl App,at:usize,signal:bool,dead:Option<u32>){
  assert!(signal);assert_eq!(dead,Some(self.stack.remove(at).0));self.removed.push(at);}
""" + code + r"""
}
fn main(){
 let mut a=Audio{stack:[1,2,7,7,3,7].map(Holder).into(),removed:vec![]};
 assert!(!a.died(&(),1<<32));assert_eq!(take(),0);
 assert!(a.died(&(),7));assert_eq!(a.removed,[2,2,3]);assert_eq!(take(),6);
 assert!(!a.died(&(),7));assert_eq!(take(),3);
}
""")

    def test_cancel(self):
        src = (FACADES / "channels/protocol.rs").read_text().split("CANCEL_WITH_TAG => {")[1]
        code = src[src.index("let key = (tag, id);"):src.index("return check_reply(reply);")]
        self.assertLess(src.index("finish(request)?"), src.index(code))
        pilot(COMMON + r"""
struct Notice(bool);
impl Notice{fn of_service(&self)->bool{self.0}}
type Key=(Option<String>,i32);
type Value=(u64,Notice);
struct Active(BTreeMap<Key,Value>);
impl Active{
 fn get(&self,k:&Key)->Option<&Value>{hit();self.0.get(k)}
 fn remove(&mut self,k:&Key)->Option<Value>{hit();self.0.remove(k)}
 fn entry(&mut self,k:Key)->std::collections::btree_map::Entry<'_,Key,Value>{hit();self.0.entry(k)}
}
fn withdraw(p:&mut Vec<u64>,n:u64){p.push(n)}
struct Channels{active:Active}
impl Channels{fn cancel(&mut self,id:i32)->Vec<u64>{let tag=None;let mut present=vec![];
""" + code + r"""
present}}
fn main(){
 let mut c=Channels{active:Active(BTreeMap::from([((None,1),(5,Notice(true))),((None,2),(6,Notice(false)))]))};
 assert!(c.cancel(3).is_empty());assert_eq!(take(),1);
 assert!(c.cancel(1).is_empty());assert_eq!(take(),1);
 assert_eq!(c.cancel(2),[6]);assert_eq!(take(),1);assert_eq!(c.active.0.len(),1);
}
""")

    def test_death(self):
        src = (FACADES / "connectivity/callbacks.rs").read_text()
        pilot(COMMON + r"""
struct Request{messenger:Option<u32>}
trait App{fn forget(&self,h:u32,dead:bool)->io::Result<()>;}
impl App for RefCell<Vec<u32>>{
 fn forget(&self,h:u32,dead:bool)->io::Result<()>{assert!(dead);self.borrow_mut().push(h);Err(ErrorKind::Interrupted.into())}}
struct Requests(BTreeMap<i32,Request>);
impl Requests{
 fn values(&self)->impl Iterator<Item=&Request>{self.0.values().inspect(|_|hit())}
 fn retain(&mut self,mut f:impl FnMut(&i32,&mut Request)->bool){self.0.retain(|k,v|{hit();f(k,v)})}
 fn len(&self)->usize{self.0.len()}
}
struct Networks{requests:Requests}
impl Networks{
""" + method(src, "died") + r"""
}
fn main(){
 let app=RefCell::new(vec![]);
 let mut n=Networks{requests:Requests([None,Some(5),Some(7),Some(5)].into_iter().enumerate().map(|(i,messenger)|(i as i32,Request{messenger})).collect())};
 assert!(!n.died(&app,(1<<32)+5));assert!(app.borrow().is_empty());take();
 assert!(n.died(&app,5));assert_eq!(n.requests.len(),2);assert_eq!(*app.borrow(),[5]);assert_eq!(take(),4);
 assert!(!n.died(&app,5));assert_eq!(*app.borrow(),[5]);
}
""")

    def test_creation(self):
        src = (FACADES / "media_session/protocol.rs").read_text()
        after_user = src.index('return Err(security("media session of another user"));')
        first = src.index("}", after_user) + 1
        code = src[first:src.index("// Only who controls media", first)].rstrip()[:-1]
        pilot(COMMON + r"""
const MAX_SESSIONS:usize=100;const MAX_ENDED:usize=32;const EX_ILLEGAL_STATE:i32=-5;
#[derive(Debug)]enum Refusal{Exception(i32,String)}
fn unanswered(x:&str)->Refusal{Refusal::Exception(-1,x.into())}
#[derive(Default)]struct Session{number:usize,callback:u32,tag:String,info:Vec<u8>,duration:i64,ended:bool}
impl Session{fn node(&self,_:usize)->usize{self.number}}
struct Known(Vec<Session>);
impl Known{
 fn iter(&self)->std::iter::Inspect<std::slice::Iter<'_,Session>,fn(&&Session)>{self.0.iter().inspect(|_|hit())}
 fn len(&self)->usize{self.0.len()}
 fn push(&mut self,s:Session){self.0.push(s)}
 fn remove(&mut self,i:usize){self.0.remove(i);}
}
struct Sessions{known:Known,issued:usize}
struct App(bool);
impl App{fn watch(&self,_:u32)->Result<(),()>{self.0.then_some(()).ok_or(())}}
fn push_binder(_:&mut (),_:&mut (),_:usize){}
impl Sessions{fn create(&mut self,app:App)->Result<(),Refusal>{
 let(handle,tag,info,mut reply,mut objects)=(1,None,vec![9],(),());
""" + code + r"""
Ok(())}}
fn main(){
 for (live,gone) in [(100,1),(1,33),(0,0),(20,32)]{
 let n=live+gone;
 let mut s=Sessions{known:Known((0..n).map(|number|Session{number,ended:number>=live,..Default::default()}).collect()),issued:n};
 assert!(s.create(App(false)).is_err());assert_eq!((s.known.len(),s.issued),(n,n));take();
 assert_eq!(s.create(App(true)).is_ok(),live<100);
 let added=usize::from(live<100);
 assert_eq!((s.known.len(),s.issued),(n+added-usize::from(gone>32),n+added));
 if gone>32{assert_eq!(s.known.0[live].number,live+1)}
 assert_eq!(take(),n);
 }}
""")


def method(source, name):
    start = source.index("fn " + name + "(") if "fn " + name + "(" in source else source.index("fn " + name + "<")
    return source[start:source.index("\n    }", start)+6] + "\n"


COMMON = """
use std::{io::{self,ErrorKind},cell::{Cell,RefCell},collections::BTreeMap};
thread_local!{static CALLS:Cell<usize>=Cell::new(0);}
fn hit(){CALLS.set(CALLS.get()+1)}
fn take()->usize{CALLS.replace(0)}
"""


def mounted(folder):
    """Inline each implementation leaf under its actual Rust namespace."""
    source = (folder / "mod.rs").read_text()
    for path in sorted(folder.glob("*.rs")):
        if path.stem in ("mod", "tests"):
            continue
        marker = f"mod {path.stem};"
        assert source.count(marker) == 1
        source = source.replace(marker, f"mod {path.stem} {{\n{path.read_text()}\n}}")
    return source


def network_source():
    """Project the networking excerpts used by the socket-free job pilots."""
    from .account_choice import part
    folder = FACADES / "connectivity"
    front = (folder / "mod.rs").read_text()
    projection, callbacks = (
        (folder / f"{leaf}.rs").read_text().split("use super::*;", 1)[1]
        .replace("pub(super) fn ", "fn ").replace("pub(in super::super) fn ", "pub(super) fn ")
        for leaf in ("projection", "callbacks"))
    return (front[:front.index("mod callbacks;")] + part(projection, "pub(super) fn known", "fn host_link(")
            + part(front, "/// ACCESS_NETWORK_STATE", "#[derive(Clone, Debug, PartialEq, Eq)]\nstruct Current")
            + part(projection, "fn host_link(", "fn write_bytes(")
            + part(front, "#[derive(Clone, Debug, PartialEq, Eq)]\nstruct Current", "/// The fields of")
            + part(projection, "fn write_bytes(", "impl Capabilities {")
            + part(front, "/// The fields of", "#[cfg(test)]")
            + projection[projection.index("impl Capabilities {"):] + callbacks + "#[cfg(test)]")
