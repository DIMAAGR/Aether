"""AET-249. Account choice, consent and return paths with synthetic callers only."""
import unittest

from .bundle import bundle_source
from .binder_export import local_binder
from .selecao import ROOT, function
from .constant_modules import pilot
from .wire_text import HARNESS


def part(source, begin, end):
    start = source.index(begin)
    return source[start:source.index(end, start)]


def counter(source, marker, name):
    assert source.count(marker) == 1
    return source.replace(marker, marker + f" crate::{name}.fetch_add(1,crate::Relaxed);")


def account_source(accounts):
    # Project the same wire and callback slices under a single synthetic owner.
    front = (accounts / "mod.rs").read_text()
    protocol, discovery, session = (
        (accounts / (name + ".rs")).read_text()
        .replace("pub(super) fn ", "fn ").replace("pub(in super::super) fn ", "pub(super) fn ")
        for name in ("protocol", "discovery", "session")
    )
    return (front[:front.index("/// What an app asked")] + protocol[:protocol.index("fn put_strings")]
            + part(front, "/// What an app asked", "/// What the app that asked")
            + part(protocol, "fn put_strings", "impl Outcome")
            + part(front, "/// What the app that asked", "/// Who hears")
            + part(protocol, "impl Outcome", "impl Asker")
            + part(front, "/// Who hears", "struct Session {")
            + protocol[protocol.index("impl Asker"):]
            + part(front, "struct Session {", "#[derive(Default)]\npub(super) struct Sessions")
            + discovery[discovery.index("/// A Bundle"):discovery.index("impl<A: App>")]
            + front[front.index("/// The text under"):] + discovery[discovery.index("impl<A: App>"):].rstrip()[:-1]
            + session[session.index("    fn open_account_session("):])


def exercise(main):
    android = ROOT / "src/subsystems/android"
    binder = android / "binder"
    accounts = android / "activity/authority/accounts"
    parent = account_source(accounts)
    host = (binder / "host_service/contract.rs").read_text()
    bundle = bundle_source(binder)
    bundle = counter(bundle, "pub(crate) fn with(&self, removed: &[&str], added: &[(&str, Extra<'_>)]) -> io::Result<Self> {", "BUILDS")
    bundle = counter(bundle, "pub(crate) fn write(&self, writer: &mut Writer) {", "COPIES")
    adding = counter((accounts / "adding.rs").read_text(),
                     "fn screen_in(result: &PrivateExtras) -> Option<io::Result<Intent>> {", "SCREENS")
    ask = part(parent, "#[derive(Clone, Debug, Default, PartialEq, Eq)]\npub(super) struct Ask", "fn put_strings")
    ask += "impl Ask {\n" + part(parent, "    fn account(&self)", "/// What the app that asked")
    ask += part(parent, "#[derive(Clone, Debug, PartialEq, Eq)]\npub(super) enum Outcome", "impl Outcome")
    ask += part(parent, "pub(super) const FIRST_ACCOUNT_NODE:", "pub(crate) fn answers")
    methods = part(parent, "    fn account_result(", "    /// One account of a search")
    methods += part(parent, "    pub(super) fn tell(&mut self, asker:", "    /// `IAccountManagerResponse`")
    lookup = part(parent, "    fn authenticator(", "    /// `IAccountManager`")
    methods += counter(lookup, "fn authenticator(&self, account_type: &str) -> Option<Registered> {", "LOOKUPS")
    limit = next(l for l in (binder / "parcel/mod.rs").read_text().splitlines() if "const MAX_PARCEL:" in l)
    pilot(compose(android,binder,accounts,parent,host,bundle,adding,ask,methods,limit,main))


def compose(android,binder,accounts,parent,host,bundle,adding,ask,methods,limit,main):
    return (HARNESS.split("const VALUES:")[0] + "use crate::core::constants::units::KIB;\n" + limit + '\n'
            + f'#[path="{binder}/wire.rs"] pub mod wire;\n'
            + f'#[path="{binder}/kept.rs"] mod kept;\n'
            + '#[allow(unfulfilled_lint_expectations)] pub mod bundle {\n' + bundle + '\n}\n'
            + f'#[path="{android}/intent/mod.rs"] mod intent;\n'
            + "pub mod android { pub mod binder {pub use crate::{wire,bundle};pub mod refusal {pub fn note(line:std::fmt::Arguments){eprintln!(\"{line}\")}}}\n"
            + "pub mod activity { pub mod transaction {pub(crate) use crate::ActivityResult;} } }\n"
            + "mod subsystems {pub use crate::android;}\n" + FIXTURE
            + "mod accounts { use super::*;\n" + ask
            + part(parent, "fn text<'a>(", "\n}\n") + "\n}\n"
            + function(parent,"searches") + "\n"
            + "const TYPE_BINDER:u32=0x7362_2a85;\n"
            + function(host,"push_binder") + "\n" + function(host,"push_stable_binder") + "\n"
            + local_binder(host)
            + part(host,"pub(crate) enum Stability", "/// What a service does")
            + f'#[path="{accounts}/choice.rs"] mod choice;\n'
            + f'#[path="{accounts}/consent.rs"] mod consent;\n'
            + "mod adding {\n" + adding + "\n}\n"
            + OWNER + "\n" + methods + "\n}\n" + main + "\n}\nfn main(){accounts::run()}\n")


FIXTURE = r"""
use std::{io,collections::VecDeque};
use intent::Intent;
use bundle::{PrivateExtras,Extra,VAL_PARCELABLE,java_hash};
static BUILDS:AtomicUsize=AtomicUsize::new(0);
static COPIES:AtomicUsize=AtomicUsize::new(0);
static SCREENS:AtomicUsize=AtomicUsize::new(0);
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
mod handoff {pub const NEW_TASK:i32=0x10000000;}
struct ActivityResult { who:Option<String>,request:i32,code:i32,data:Option<Box<Intent>> }
#[derive(Clone,Copy)]
enum Token { Node(u64) }
#[derive(Debug)]
enum Refusal { Exception(i32,String) }
fn malformed(_:io::Error)->Refusal {Refusal::Exception(-1,String::new())}
trait App {}
impl App for () {}
struct Bind { package_name:String }
struct Start { bind:Bind,uid:u32 }
#[derive(Clone)]
struct Auth { package:String,account_type:String }
#[derive(Clone)]
struct Registered { authenticator:Auth,managed:bool }
#[derive(Default)]
struct Facades {
    known:Vec<Registered>,
    snapshots:VecDeque<io::Result<Vec<(String,i32)>>>,
    read:usize,
    grants:usize,
    save:Option<bool>,
}
impl Facades {
    fn register(&mut self,kind:&str){
        self.known.push(Registered{managed:false,
            authenticator:Auth{account_type:kind.into(),package:"app".into()}});
    }
    fn account_types(&self)->&[Registered]{&self.known}
    fn accounts_shown(&mut self,_:&str,pkg:&str,_:bool,hidden:bool)->io::Result<Vec<(String,i32)>> {
        assert_eq!(pkg,"app");
        assert!(hidden);
        self.read+=1;
        self.snapshots.pop_front().expect("unplanned read")
    }
    fn show_account(&mut self,_:&(String,String),_:&str,_:bool)->io::Result<bool>{Ok(true)}
    fn allow_account_token(&mut self,key:&(String,String),pkg:&str,kind:&str)->io::Result<bool>{
        assert_eq!(key,&("T".into(),"A".into()));
        assert_eq!((pkg,kind),("app","K"));
        self.grants+=1;
        self.save.ok_or(io::ErrorKind::Other.into())
    }
    fn account_token_allowed(&mut self,_:&(String,String),_:&str,_:&str)->bool{false}
}
#[derive(Default)]
struct Services(Vec<u32>);
impl Services {fn release<A:App>(&mut self,_:&A,id:u32){self.0.push(id);}}
fn rows(names:&[&str])->io::Result<Vec<(String,i32)>> {
    Ok(names.iter().map(|s|(s.to_string(),1)).collect())
}
"""


OWNER = r"""
use choice::{Key,Offer,Hears};
type LaunchActivity=Intent;
#[derive(Clone,Copy)]
enum Asker { Own{response:u32}, Other{session:u32,id:u32}, Adding{id:u64} }
struct Session { id:u64, ask:Ask, asker:Asker, screen:Option<(String,String)> }
#[derive(Default)]
struct Sessions {
    consents:Vec<consent::Consent>,
    adding:Vec<adding::Adding>,
    live:Vec<Session>,
    issued:u64,
}
impl Sessions { fn handed_over(&mut self,_:u64){} }
struct ActivityAuthority<'a,A:App>{
    app:&'a A,accounts:Sessions,facades:Option<Facades>,services:Services,start:Start,
    heard:Vec<(u32,Outcome)>,chosen:Vec<Option<Key>>,failed:usize,opened:usize,
}
fn owner()->ActivityAuthority<'static,()> {
    ActivityAuthority{app:&(),accounts:Sessions::default(),facades:Some(Facades::default()),
        services:Services::default(),start:Start{bind:Bind{package_name:"app".into()},uid:1234},
        heard:Vec::new(),chosen:Vec::new(),failed:0,opened:0}
}
fn ask()->Ask {
    Ask{account_type:"T".into(),name:Some("A".into()),kind:Some("K".into()),
        code:ADD_ACCOUNT,launch:true,..Default::default()}
}
impl<A:App> ActivityAuthority<'_,A>{
    fn find_authenticators(&mut self,_:u32){}
    fn account_response(&mut self,id:u32,outcome:&Outcome){self.heard.push((id,outcome.clone()));}
    fn ask_other_authenticator(&mut self,_:&str,_:Ask,_:Asker){panic!()}
    fn open_account_session(&mut self,_:Registered,ask:Ask,asker:Asker,_:bool,_:&str){
        self.accounts.live.push(Session{id:5,ask,asker,screen:None});
    }
    fn forget_adding(&mut self,_:u64){}
    fn conclude_choice(&mut self,_:Token,key:Option<Key>,_:Hears){self.chosen.push(key);}
    fn choose_again(&mut self,_:Token,_:Vec<Offer>,_:Hears){panic!()}
    fn lives(&self,_:Token)->bool{true}
    fn deliver_result(&mut self,_:Token,_:ActivityResult)->Result<(),Refusal>{self.failed+=1;Ok(())}
    fn arriving(&self)->Option<u64>{None}
    fn takes_another(&self)->bool{false}
    fn visit(&mut self,_:Box<Intent>,_:Option<i32>)->Result<i32,Refusal>{panic!()}
    fn open_for_adding(&mut self,_:Intent,_:u64)->Result<i32,Refusal>{self.opened+=1;Ok(0)}
    fn keep_extras(&mut self,_:&mut Intent)->Result<(),Refusal>{Ok(())}
    fn own_screen_launch(&mut self,intent:Intent)->Result<Box<Intent>,Refusal>{self.opened+=1;Ok(Box::new(intent))}
    fn searched(&mut self,_:u64,_:&PrivateExtras){panic!()}
    fn account_outcome(&mut self,_:usize,result:PrivateExtras)->io::Result<(Outcome,bool)>{
        Ok((Outcome::Result(result),true))
    }
    fn end_account(&mut self,_:u64,_:Option<Outcome>){panic!()}
    fn answer_other_account(&mut self,_:u32,_:u32,_:&Outcome){panic!()}
"""


BEGIN = r"""
fn begin(before:io::Result<Vec<(String,i32)>>)->ActivityAuthority<'static,()> {
    let mut app=owner();
    let f=app.facades.as_mut().unwrap();
    f.register("T");
    f.snapshots.push_back(before);
    app.add_chosen(Token::Node(1),ask(),Some(9),vec![]);
    assert_eq!(app.accounts.adding.len(),1);
    app
}
"""


class AccountChoice(unittest.TestCase):
    def test_ask_readers(self):
        android = ROOT / "src/subsystems/android"
        authority = android / "activity/authority"
        accounts = authority / "accounts"
        facade = android / "facades/accounts"
        front = (accounts / "mod.rs").read_text()
        protocol = (accounts / "protocol.rs").read_text()
        requests = (authority / "requests.rs").read_text()
        codec = (facade / "vault/codec.rs").read_text().replace("pub(in super::super) ", "")
        limit = next(line for line in (facade / "vault/mod.rs").read_text().splitlines()
                     if line.startswith("const MAX_FIELD_LEN:"))
        constants = "\n".join(line.removeprefix("pub(super) ") for line in front.splitlines()
                              if line.startswith(("const ", "pub(super) const ")))
        methods = part(protocol, "pub(crate) fn answers(", "    pub(super) fn account(")
        pilot(HARNESS.split("const VALUES:")[0]
              + f'#[path="{android}/binder/wire.rs"] mod wire;\n'
              + "mod facades { pub mod accounts { use super::super::*;\n"
              + limit + "\n" + function(codec, "valid_id") + "\n"
              + function((facade / "protocol.rs").read_text(), "nullable_account") + "\n}}\n"
              + constants + "\n#[derive(Default)]\n" + part(front, "struct Ask {", "\n}") + "\n}\n"
              + methods.replace("pub(in super::super) ", "").replace("pub(super) ", "") + "\n}\n"
              + function(requests, "malformed").removeprefix("pub(super) ") + "\n"
              + function(requests, "finish").removeprefix("pub(super) ") + r"""
use std::io;
const EX_BAD_PARCELABLE:i32=-2;
const EX_ILLEGAL_ARGUMENT:i32=-3;
const EX_SECURITY:i32=-1;
#[derive(Debug)]
enum Refusal { Exception(i32,String) }
struct PrivateExtras;
impl PrivateExtras {
    fn read(_: &mut Reader)->io::Result<Option<Self>>{unreachable!()}
    fn write(&self,_:&mut Writer){unreachable!()}
}
fn read(code:u32,words:&[i32])->Result<Ask,Refusal>{
    let bytes=words.iter().flat_map(|x|x.to_le_bytes()).collect::<Vec<_>>();
    Ask::read(code,&mut Reader::new(&bytes))
}
fn reject(code:u32,words:&[i32],reason:i32,msg:&str){
    let Err(Refusal::Exception(actual,text))=read(code,words) else{panic!("accepted {words:?}")};
    assert_eq!((actual,text.as_str()),(reason,msg));
}
fn receive(words:&[i32])->io::Result<Ask>{
    let bytes=words.iter().flat_map(|x|x.to_le_bytes()).collect::<Vec<_>>();
    Ask::receive(&mut Reader::new(&bytes))
}
fn main(){
    reject(ADD_ACCOUNT,&[-1],EX_ILLEGAL_ARGUMENT,"accountType is null");
    reject(ADD_ACCOUNT,&[-2],EX_BAD_PARCELABLE,"malformed request");
    reject(GET_AUTH_TOKEN,&[0],EX_ILLEGAL_ARGUMENT,"account is null");
    reject(GET_AUTH_TOKEN,&[1,0,0,1,65,-1],EX_BAD_PARCELABLE,"malformed request");
    // Account N of type A, no access ID, absent feature list, user 0, no caller name.
    reject(HAS_FEATURES,&[1,1,78,1,65,-1,-1,0,-1],EX_ILLEGAL_ARGUMENT,"features is null");
    reject(HAS_FEATURES,&[1,1,78,1,65,-1,0,1,-1],EX_SECURITY,"invalid user");
    reject(HAS_FEATURES,&[1,1,78,1,65,-1,0,0,-2],EX_BAD_PARCELABLE,"malformed request");
    let features=read(HAS_FEATURES,&[1,1,78,1,65,-1,0,0,-1]).unwrap();
    assert_eq!(features.features,Some(vec![]));
    let by=read(GET_ACCOUNT_BY_FEATURES,&[1,65,1,1,70,-1]).unwrap();
    assert_eq!(by.features,Some(vec!["F".into()]));
    reject(GET_ACCOUNT_BY_FEATURES,&[1,65,0,1],EX_BAD_PARCELABLE,"malformed request");
    reject(GET_ACCOUNT_BY_FEATURES,&[1,65,0,-1,0],EX_BAD_PARCELABLE,"malformed request");
    let rename=read(RENAME_ACCOUNT,&[1,1,78,1,65,-1,1,82]).unwrap();
    assert_eq!(rename.kind.as_deref(),Some("R"));
    let add=read(ADD_ACCOUNT,&[1,65,0,0,-1,1,0]).unwrap();
    assert_eq!(add.kind.as_deref(),Some(""));
    assert!(add.launch && add.features.is_none());
    let add=receive(&[22,1,65,-1,0,0,-1,1,0,0]).unwrap();
    assert!(add.name.is_none() && add.launch);
    assert_eq!(add.kind.as_deref(),Some(""));
    let token=receive(&[21,1,65,1,78,-1,-1,0,1,0]).unwrap();
    assert_eq!(token.name.as_deref(),Some("N"));
    assert!(token.notify && token.kind.is_none());
    for words in [
        &[22,1,65,1,78,-1,-1,0,0,0][..], // type only
        &[21,1,65,-1,-1,-1,0,0,0][..], // missing account
        &[30,1,65,1,78,1,82,-1,0,0,0][..], // rename stays local
        &[999,1,65,1,78,-1,-1,0,0,0][..], // unsupported code
        &[22,1,65,-1,-1,-1,0,0,0,0][..], // trailing data
        &[22,1,65,-1,-2,-1,0,0,0][..],
    ] {
        assert_eq!(receive(words).err().unwrap().kind(),InvalidData);
    }
}
""")

    def test_optional_text(self):
        android = ROOT / "src/subsystems/android"
        authority = android / "activity/authority"
        protocol = (authority / "accounts/protocol.rs").read_text()
        delivery = (authority / "broadcasts/delivery.rs").read_text()
        ask = part((authority / "accounts/mod.rs").read_text(), "struct Ask {", "\n}")
        results = part((authority / "broadcasts/mod.rs").read_text(), "struct Results {", "\n}")
        wire = counter((android / "binder/wire.rs").read_text(),
                       "pub(crate) fn nullable_string(&mut self, value: Option<&str>) -> &mut Self {",
                       "CALLS")
        helpers = function(protocol, "put_strings").removeprefix("pub(super) ")
        self.assertNotIn("fn put_text(", protocol)
        pilot(HARNESS.split("const VALUES:")[0]
              + "static CALLS:AtomicUsize=AtomicUsize::new(0);\nmod wire{\n" + wire + "\n}\n"
              + helpers + "\n" + ask + "\n}\n" + results + "\n}\n"
              + "impl Ask {" + part(protocol, "fn write(&self", "\n    }") + "\n}}\n"
              + "impl Results {" + part(delivery, "fn write(&self", "\n    }") + "\n}}\n"
              + r"""
struct PrivateExtras;
impl PrivateExtras { fn write(&self,w:&mut Writer){ w.i32(99); } }
fn main(){
    let mut w=Writer::default();
    w.i32(71);
    Ask{code:4,account_type:"A".into(),name:None,kind:Some("".into()),
        features:None,launch:true,notify:false,options:Some(PrivateExtras)}.write(&mut w);
    Results{code:5,data:None,extras:None}.write(&mut w);
    Results{code:6,data:Some("💫".into()),extras:Some(PrivateExtras)}.write(&mut w);
    let words=[71_i32,4,1,65,-1,0,0,-1,1,0,1,99,5,-1,0,6,2,0xdcabd83du32 as i32,0,1,99];
    assert_eq!(w.bytes,words.into_iter().flat_map(i32::to_le_bytes).collect::<Vec<_>>());
    assert_eq!(CALLS.load(Relaxed),4);
}
""")

    def test_account_kind(self):
        android = ROOT / "src/subsystems/android"
        accounts = android / "activity/authority/accounts"
        front = (accounts / "mod.rs").read_text()
        protocol = (accounts / "protocol.rs").read_text()
        session = (accounts / "session.rs").read_text()
        constants = "\n".join(line.removeprefix("pub(super) ") for line in front.splitlines()
                              if line.startswith(("const ", "pub(super) const ")))
        pilot(HARNESS.split("const VALUES:")[0]
              + f'#[path="{android}/binder/wire.rs"] mod wire;\n'
              + constants + "\n" + part(front, "struct Ask {", "\n}") + "\n}\n"
              + function(protocol, "put_strings").removeprefix("pub(super) ") + "\n"
              + function(protocol, "searches").removeprefix("pub(super) ") + "\n"
              + "impl Owner {\n" + part(session, "    fn run_account(", "\n    }") + "\n    }\n}\n"
              + r"""
use std::{io,collections::VecDeque};
struct PrivateExtras;
impl PrivateExtras { fn write(&self,w:&mut Writer){ w.i32(99); } }
struct Session { id:u64, ask:Ask, search:Search }
#[derive(Default)]
struct Search { left:VecDeque<(String,())>, found:() }
struct Accounts { live:Vec<Session> }
struct Owner { accounts:Accounts, app:Sink }
impl Owner { fn end_account(&mut self,_:u64,_:Option<()>) { unreachable!() } }
fn search_outcome(_:&Ask,_:&()) { unreachable!() }
struct Parcel(Vec<u8>,Vec<u64>);
impl Parcel { fn new(b:Vec<u8>,o:Vec<u64>)->Self { Self(b,o) } }
fn push_binder(w:&mut Writer,o:&mut Vec<u64>,node:u64){
    assert_eq!(node,FIRST_ACCOUNT_NODE+7);
    o.push(w.bytes.len() as u64);
    w.i32(29);
}
struct Sink(Option<(u32,Parcel)>);
impl Sink {
    fn send(&mut self,to:u32,code:u32,p:Parcel)->io::Result<()> {
        assert_eq!(to,71);
        assert!(self.0.replace((code,p)).is_none());
        Ok(())
    }
}
fn main(){
    for (code,action,kind,tail) in [
        (ADD_ACCOUNT,1,None,&[-1,-1,1,99][..]),
        (GET_AUTH_TOKEN,3,Some(""),&[0,0,1,99][..]),
        (UPDATE_CREDENTIALS,5,Some("💫"),&[2,0xdcabd83du32 as i32,0,1,99][..]),
        (CONFIRM_CREDENTIALS,2,Some("ignored"),&[1,99][..]),
    ] {
        let ask=Ask{code,account_type:"A".into(),name:(code!=ADD_ACCOUNT).then(||"N".into()),kind:kind.map(str::to_owned),
            features:None,launch:true,notify:false,options:Some(PrivateExtras)};
        let live=vec![Session{id:7,ask,search:Search::default()}];
        let mut owner=Owner{accounts:Accounts{live},app:Sink(None)};
        owner.run_account(8,71).unwrap();
        assert!(owner.app.0.is_none());
        owner.run_account(7,71).unwrap();
        let (actual,p)=owner.app.0.take().unwrap();
        assert_eq!(actual,action);
        let mut expected=Writer::default();
        expected.interface("android.accounts.IAccountAuthenticator");
        assert_eq!(p.1,[expected.bytes.len() as u64]);
        expected.i32(29);
        if code==ADD_ACCOUNT {
            expected.string("A");
        } else {
            expected.i32(1).string("N").string("A").i32(-1);
        }
        for word in tail { expected.i32(*word); }
        assert_eq!(p.0,expected.bytes,"code {code}");
    }
}
""")

    def test_retry(self):
        exercise(r"""
pub fn run() {
    let mut discarded=0;
    for (allow,save) in [(false,Some(true)),(true,None),(true,Some(false)),(true,Some(true))] {
        let mut app=owner();
        app.facades.as_mut().unwrap().save=save;
        app.ask_consent(&ask(),77);
        assert!(app.services.0.is_empty());
        assert_eq!(app.heard.len(),1);
        BUILDS.store(0,Relaxed);
        let permitted=app.end_consent(1,allow);
        assert_eq!(permitted,allow && save==Some(true));
        assert_eq!(app.facades.as_ref().unwrap().grants,allow as usize);
        assert!(!app.end_consent(1,true));
        assert!(app.accounts.consents.is_empty());
        assert_eq!(app.services.0,[77]);
        assert_eq!(app.heard.len(),2);
        assert_eq!(app.heard[1].0,77);
        let result=app.consent_result(15,permitted);
        assert_eq!(result.request,15);
        if permitted {
            let Outcome::Result(value)=&app.heard[1].1 else { panic!() };
            assert_eq!(value.whole_entries().unwrap(),[("retry".into(),Extra::Boolean(true))]);
            assert_eq!(result.code,-1);
            assert_eq!(result.data.unwrap().extras.as_ref(),Some(value));
        } else {
            assert!(matches!(app.heard[1].1,Outcome::Error(4,_)));
            assert_eq!(result.code,0);
            assert!(result.data.is_none());
            discarded+=BUILDS.load(Relaxed);
        }
    }
    let mut app=owner();
    let mut only=ask();
    only.launch=false;
    app.ask_consent(&only,34);
    assert_eq!(app.services.0,[34]);
    assert!(!app.end_consent(1,false));
    assert_eq!(app.heard.len(),1);
    app.ask_consent(&ask(),55);
    app.drop_consents(55);
    assert!(!app.end_consent(2,true));
    assert_eq!(app.services.0,[34,55]);
    assert_eq!(app.heard.len(),2);
    println!("negative retry builds {discarded}");
    assert_eq!(discarded,0);
}
""")

    def test_add_snapshot(self):
        exercise(BEGIN+r"""
pub fn run() {
    LOOKUPS.store(0,Relaxed);
    let mut app=begin(rows(&["older","other"]));
    let lookups=LOOKUPS.load(Relaxed);
    let explicit=Intent{extras:Some(PrivateExtras::default().with(&[],&[
        (ACCOUNT_NAME,Extra::Text("added".into())),(ACCOUNT_TYPE,Extra::Text("T".into()))
    ]).unwrap()),..Default::default()};
    let (_,cost)=measured(||app.adding_left(1,true,Some(&explicit)));
    assert_eq!(app.chosen,[Some(("T".into(),"added".into()))]);
    assert_eq!(app.facades.as_ref().unwrap().read,1);
    assert!(app.accounts.adding.is_empty());
    app.adding_left(1,true,None);
    assert_eq!(app.chosen.len(),1);
    let mut canceled=begin(rows(&["older"]));
    canceled.adding_left(1,false,Some(&explicit));
    assert_eq!(canceled.chosen,[None]);
    assert_eq!(canceled.facades.as_ref().unwrap().read,1);
    let mut changed=begin(rows(&["older"]));
    let other=Intent{extras:Some(PrivateExtras::default().with(&[],&[
        (ACCOUNT_NAME,Extra::Text("other".into())),(ACCOUNT_TYPE,Extra::Text("Y".into()))
    ]).unwrap()),..Default::default()};
    changed.facades.as_mut().unwrap().snapshots.push_back(rows(&["older","later"]));
    changed.adding_left(1,true,Some(&other));
    assert_eq!(changed.chosen,[Some(("T".into(),"later".into()))]);
    assert_eq!(changed.facades.as_ref().unwrap().read,2);
    let mut many=begin(rows(&["older";64]));
    let (_,many_cost)=measured(||many.adding_left(1,true,Some(&explicit)));
    assert_eq!(many.chosen,app.chosen);
    println!("initial lookups {lookups}, explicit response calls 2={cost:?} 64={many_cost:?}");
    assert_eq!(lookups,1);
    assert_eq!(cost,many_cost);
}
""")

    def test_snapshot_diagnostic(self):
        exercise(BEGIN+r"""
pub fn run() {
    // Observe the existing behavior only. No real visibility grant or file.
    for (mode,before,after) in [
        ("empty", rows(&[]), rows(&["A"])),
        ("unchanged",rows(&["A"]),rows(&["A"])),
        ("initial-error",Err(io::ErrorKind::Other.into()),rows(&["A"])),
        ("return-error",rows(&[]),Err(io::ErrorKind::Other.into())),
    ] {
        let mut app=begin(before);
        app.facades.as_mut().unwrap().snapshots.push_back(after);
        app.adding_left(1,true,None);
        assert_eq!(app.chosen.len(),1);
        let inferred=app.chosen[0].is_some();
        let reads=app.facades.as_ref().unwrap().read;
        println!("snapshot {mode} reads {reads} inferred {inferred}");
        if mode=="empty" { assert!(inferred); }
        if mode=="unchanged" || mode=="return-error" { assert!(!inferred); }
    }
}
""")

    def test_offers(self):
        exercise(r"""
pub fn run() {
    let mut app=owner();
    let facade=app.facades.as_mut().unwrap();
    for index in 0..66 {
        facade.register(&format!("type-{index}"));
        facade.snapshots.push_back(if index==65 {rows(&["one"])} else {rows(&[])});
    }
    let mut body=Writer::default();
    body.i32(2).string("authTokenType").i32(0).string("kind")
        .string("addAccountOptions").i32(3);
    let options=PrivateExtras::default().with(&[],&[("x",Extra::Text("a".repeat(4096))) ]).unwrap();
    options.write(&mut body);
    let input=Intent{extras:Some(PrivateExtras::of(body.bytes)),..Default::default()};
    let (result,cost)=measured(||app.account_choices(&input));
    let list=result.unwrap();
    assert_eq!(app.facades.as_ref().unwrap().read,66);
    assert_eq!(list.len(),65);
    assert!(matches!(&list[0],Offer::Account(k) if k.0=="type-65"));
    for (at,offer) in list.iter().skip(1).enumerate() {
        let Offer::Add(q)=offer else {panic!()};
        assert_eq!(q.kind.as_deref(),Some("kind"));
        assert_eq!(q.account_type,format!("type-{at}"));
        assert_eq!(q.options.as_ref(),Some(&options));
    }
    let mut filtered=owner();
    let f=filtered.facades.as_mut().unwrap();
    for index in 0..66 { f.register(&format!("type-{index}")); }
    f.snapshots.push_back(rows(&["one","two"]));
    let mut body=Writer::default();
    body.i32(2).string("allowableAccountTypes").i32(14).i32(1).string("type-65");
    let mut value=Writer::default();
    value.string("android.accounts.Account").string("two").string("type-65").i32(-1);
    body.string("selectedAccount").i32(4).i32(value.bytes.len() as i32).bytes.extend(value.bytes);
    let filter=Intent{extras:Some(PrivateExtras::of(body.bytes)),..Default::default()};
    let (result,small)=measured(||filtered.account_choices(&filter));
    let choices=result.unwrap();
    assert_eq!(filtered.facades.as_ref().unwrap().read,1);
    assert_eq!(choices.len(),3);
    assert!(matches!(&choices[0],Offer::Account(k) if k.1=="two"));
    assert!(matches!(&choices[1],Offer::Account(k) if k.1=="one"));
    println!("66 eligible calls {cost:?}, 1 eligible calls {small:?}");
    // Reject one allocation per excluded type. No limit on the stored options.
    assert!(small.0<65);
}
""")

    def test_bounded_choices(self):
        exercise(r"""
pub fn run() {
    let mut value=Writer::default();
    value.string("android.accounts.Account").string("last").string("b").i32(-1);
    let mut body=Writer::default();
    body.i32(1).string("selectedAccount").i32(4).i32(value.bytes.len() as i32).bytes.extend(value.bytes);
    let input=Intent{extras:Some(PrivateExtras::of(body.bytes)),..Default::default()};
    let choose=|size:usize,fail:bool|{
        let mut app=owner();
        let f=app.facades.as_mut().unwrap();
        for name in ["a","b","c"] { f.register(name); }
        f.snapshots.push_back(Ok((0..size).map(|i|(i.to_string(),1)).collect()));
        f.snapshots.push_back(rows(&["other","last","last"]));
        f.snapshots.push_back(if fail { Err(io::ErrorKind::Interrupted.into()) } else { rows(&[]) });
        let (result,cost)=measured(||app.account_choices(&input));
        assert_eq!(app.facades.as_ref().unwrap().read,3);
        if fail {
            assert!(matches!(result,Err(e) if e.kind()==io::ErrorKind::Interrupted));
        } else {
            let list=result.unwrap();
            assert_eq!(list.len(),67);
            for (i,offer) in list.iter().take(64).enumerate() {
                let Offer::Account(key)=offer else {panic!()};
                if i<2 { assert!(key.0=="b" && key.1=="last"); }
                else { assert!(key.0=="a" && key.1==(i-2).to_string()); }
            }
            assert!(list[64..].iter().all(|o| matches!(o,Offer::Add(_))));
        }
        cost
    };
    choose(64,true);
    let short=choose(64,false);
    let long=choose(4096,false);
    println!("choice calls 64={short:?} 4096={long:?}");
    assert_eq!(short,long);
}
""")

    def test_consent_wire(self):
        exercise(r"""
pub fn run() {
    let mut app=owner();
    COPIES.store(0,Relaxed);
    app.ask_consent(&ask(),81);
    let copies=COPIES.load(Relaxed);
    let Outcome::Result(bundle)=&app.heard[0].1 else {panic!()};
    assert_eq!(bundle.nodes(),[FIRST_ACCOUNT_NODE+1]);
    let original=adding::screen_in(bundle).unwrap().unwrap();
    assert_eq!(original.flags,handoff::NEW_TASK);
    assert_eq!(app.accounts.consent_of(&original),Some(1));
    let extras=original.extras.as_ref().unwrap();
    assert_eq!(extras.nodes(),[FIRST_ACCOUNT_NODE+1]);
    let entries=extras.whole_entries().unwrap();
    assert_eq!(entries.len(),4);
    assert!(entries.iter().any(|(k,v)|k=="uid" && *v==Extra::Integer(1234)));
    assert_eq!(text(&entries,"authTokenType"),Some("K"));
    let mut wire=Writer::default();
    let mut positions=Vec::new();
    bundle.write_with_objects(&mut wire,&mut positions,|_|true);
    assert_eq!(positions.len(),1);
    // Independent expected order (signed Java hashes), lengths and nested
    // object position. No PrivateExtras builder or Intent writer in the oracle.
    fn sized(dst:&mut Writer,data:&Writer) {
        dst.i32(data.bytes.len() as i32).bytes.extend_from_slice(&data.bytes);
    }
    fn envelope(dst:&mut Writer,data:&Writer) {
        dst.i32(data.bytes.len() as i32).i32(0x4c444e42).bytes.extend_from_slice(&data.bytes);
    }
    let mut account=Writer::default();
    account.string("android.accounts.Account").string("A").string("T").i32(-1);
    let mut response=Writer::default();
    response.string("android.accounts.AccountAuthenticatorResponse");
    let node=(FIRST_ACCOUNT_NODE+1) as i64;
    let local=response.bytes.len();
    response.i32(0x73622a85).i32(0x1000).i64(node).i64(node).i32(12);
    let mut inner=Writer::default();
    inner.i32(4).string("account").i32(4);
    sized(&mut inner,&account);
    inner.string("response").i32(4);
    let inside=inner.bytes.len()+4+local;
    sized(&mut inner,&response);
    inner.string("uid").i32(1).i32(1234).string("authTokenType").i32(0).string("K");
    let mut screen=Writer::default();
    screen.string("android.content.Intent").i32(-1).i32(0).i32(-1).i32(-1)
        .i32(handoff::NEW_TASK).i32(0).i32(-1).string("android")
        .string("android.accounts.GrantCredentialsPermissionActivity")
        .i32(0).i32(0).i32(0).i32(0).i32(-2);
    let at=screen.bytes.len()+8+inside;
    envelope(&mut screen,&inner);
    screen.i32(0);
    let mut outer=Writer::default();
    outer.i32(1).string("intent").i32(4);
    assert_eq!(positions,[8+outer.bytes.len() as u64+4+at as u64]);
    sized(&mut outer,&screen);
    let mut expected=Writer::default();
    envelope(&mut expected,&outer);
    assert_eq!(wire.bytes,expected.bytes);
    let offset=positions[0] as usize;
    let mut listed=Reader::with_objects(&wire.bytes[offset..],&[0]);
    assert_eq!(listed.nullable_local_binder().unwrap(),Some(FIRST_ACCOUNT_NODE+1));
    let plain=PrivateExtras::read(&mut Reader::new(&wire.bytes)).unwrap().unwrap();
    let no_object=adding::screen_in(&plain).unwrap().unwrap();
    assert_eq!(app.accounts.consent_of(&no_object),None);
    let mut wrong=original.clone();
    wrong.component=None;
    assert_eq!(app.accounts.consent_of(&wrong),None);
    let mut altered=original.clone();
    altered.extras=Some(extras.with(&[],&[("authTokenType",Extra::Text("other".into()))]).unwrap());
    assert_eq!(app.accounts.consent_of(&altered),Some(1));
    app.facades.as_mut().unwrap().save=Some(true);
    assert!(app.end_consent(1,true));
    assert_eq!(app.accounts.consent_of(&original),None);
    let mut too_big=ask();
    too_big.kind=Some("x".repeat(MAX_PARCEL));
    app.ask_consent(&too_big,82);
    assert!(matches!(app.heard.last(),Some((82,Outcome::Error(1,_)))));
    assert_eq!(app.services.0,[81,82]);
    assert!(app.accounts.consents.is_empty());
    println!("temporary outer PrivateExtras writes {copies}");
    assert_eq!(copies,0);
}
""")

    def test_screen_decode(self):
        exercise(BEGIN+r"""
pub fn run() {
    assert!(adding::screen_in(&PrivateExtras::default()).is_none());
    let bad=PrivateExtras::default().with(&[],&[(KEY_INTENT,Extra::Integer(8))]).unwrap();
    assert!(adding::screen_in(&bad).unwrap().is_err());
    for value in [PrivateExtras::default(),bad] {
        let mut app=begin(rows(&[]));
        app.account_result(5,value);
        assert!(app.accounts.live[0].screen.is_none());
        assert_eq!(app.opened,0);
        assert_eq!(app.failed,1);
        assert!(app.accounts.adding.is_empty());
    }
    let mut observed=Vec::new();
    for pkg in ["app","other"] {
        let mut app=begin(rows(&[]));
        let mut w=Writer::default();
        w.string("android.content.Intent");
        Intent{component:Some((pkg.into(),"Screen".into())),flags:handoff::NEW_TASK,
            content_user_hint:-2,..Default::default()}.write(&mut w);
        let mut body=Writer::default();
        body.i32(1).string(KEY_INTENT).i32(4).i32(w.bytes.len() as i32).bytes.extend(w.bytes);
        let result=PrivateExtras::of(body.bytes);
        SCREENS.store(0,Relaxed);
        app.account_result(5,result);
        let reads=SCREENS.load(Relaxed);
        assert_eq!(app.accounts.live[0].screen,Some((pkg.into(),"Screen".into())));
        assert_eq!(app.opened,1);
        app.adding_told(1,&Outcome::Error(4,String::new()));
        assert_eq!(app.opened,1);
        assert_eq!(app.accounts.adding.len(),1);
        println!("own={} screen decodes {reads}",pkg=="app");
        observed.push(reads);
    }
    assert_eq!(observed,[1,1]);
}
""")

    def test_missing_snapshot(self):
        exercise(BEGIN+r"""
pub fn run() {
    let returned=|kind:&str| Intent{extras:Some(PrivateExtras::default().with(&[],&[
        (ACCOUNT_NAME,Extra::Text("explicit".into())),(ACCOUNT_TYPE,Extra::Text(kind.into()))
    ]).unwrap()),..Default::default()};
    for (before,after,data,expected,reads) in [
        (rows(&[]),rows(&["new"]),None,Some("new"),2),
        (rows(&["old"]),rows(&["old"]),None,None,2),
        (rows(&[]),Err(io::ErrorKind::Other.into()),None,None,2),
        (Err(io::ErrorKind::Other.into()),rows(&["old"]),Some(returned("T")),Some("explicit"),1),
        (Err(io::ErrorKind::Other.into()),rows(&["old"]),None,None,1),
        (Err(io::ErrorKind::Other.into()),rows(&["old"]),Some(returned("Y")),None,1),
    ] {
        let mut app=begin(before);
        app.facades.as_mut().unwrap().snapshots.push_back(after);
        app.adding_left(1,true,data.as_ref());
        let calls=app.facades.as_ref().unwrap().read;
        println!("snapshot reads {calls} inferred {} explicit {}",app.chosen[0].is_some(),data.is_some());
        assert_eq!(app.chosen,[expected.map(|name|("T".into(),name.to_owned()))]);
        assert_eq!(calls,reads);
        assert_eq!(app.failed,0);
        assert!(app.accounts.adding.is_empty());
    }
}
""")
