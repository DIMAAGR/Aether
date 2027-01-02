"""AET-249. Isolated AccountManager callback and reference-count observations."""
import unittest

from .account_choice import part, counter, account_source
from .constant_modules import pilot
from .selecao import ROOT, function
from .wire_text import HARNESS


def exercise(main):
    android = ROOT / "src/subsystems/android"
    binder = android / "binder"
    parent = account_source(android / "activity/authority/accounts")
    wire = counter((binder / "wire.rs").read_text(),
                   "pub(crate) fn interface(&mut self, descriptor: &str) -> &mut Self {",
                   "HEADERS")
    limit = next(line for line in (binder / "parcel/mod.rs").read_text().splitlines()
                 if "const MAX_PARCEL:" in line)
    defs = part(parent, "pub(super) const FIRST_ACCOUNT_NODE:", "pub(crate) fn answers")
    defs += function(parent, "searches") + "\n"
    defs += part(parent, "#[derive(Clone, Debug, Default, PartialEq, Eq)]\npub(super) struct Ask", "fn put_strings")
    defs += "impl Ask {\n" + part(parent, "    fn account(&self)", "/// What the app that asked")
    defs += part(parent, "#[derive(Clone, Debug, PartialEq, Eq)]\npub(super) enum Outcome", "impl Outcome")
    defs += part(parent, "#[derive(Clone, Copy, Debug, PartialEq, Eq)]\npub(super) enum Asker",
                 "/// A Bundle with `KEY_ACCOUNTS`")
    defs += part(parent, "fn text<'a>(", "impl<A: App>")
    methods = part(parent, "    fn tell_account_news(", "    fn open_account_session(")
    methods += part(parent, "    fn account_result(", "    /// One account of a search")
    methods += part(parent, "    fn account_outcome(", "    /// Who asked is gone")
    pilot(HARNESS.split("const VALUES:")[0] + "use crate::core::constants::units::KIB;\n"
          + limit + "\nstatic HEADERS:AtomicUsize=AtomicUsize::new(0);\nmod wire {\n" + wire + "\n}\n"
          + f'#[path="{binder}/kept.rs"] mod kept;\n'
          + f'#[allow(unfulfilled_lint_expectations)] #[path="{binder}/bundle/mod.rs"] mod bundle;\n'
          + "mod authority { use super::*;\n" + defs + FIXTURE + methods
          + "\n}\n" + main + "\n}\nfn main(){authority::run()}\n")


FIXTURE = r"""
use std::{cell::RefCell,io};
use crate::core::constants::android::parcel::INTENT_CLASS;
use bundle::{Extra,PrivateExtras};
#[derive(Default)]
struct Intent {
    action:Option<String>,flags:i32,content_user_hint:i32,package:Option<String>,
    component:Option<(String,String)>,
}
impl Intent {fn read_activity(_: &mut Reader<'_>)->io::Result<Self>{panic!("unexpected screen")}}
fn other_package(_: &Intent,_:&str)->Option<String>{panic!()}
mod adding {
    use super::*;
    pub(super) fn screen_in(value:&PrivateExtras)->Option<io::Result<Intent>> {
        assert!(!has(&value.whole_entries().unwrap(),KEY_INTENT));
        None
    }
}
mod choice {
    pub(super) enum Offer { Account((String,String)) }
    pub(super) enum Hears { Response(u32) }
}
enum Refusal { Exception(i32,String) }
enum Holder { Account(u64) }
struct Parcel(Vec<u8>,Vec<u64>);
impl Parcel {fn new(bytes:Vec<u8>,offsets:Vec<u64>)->Self{Self(bytes,offsets)}}
#[derive(Default)]
struct App { replies:RefCell<Vec<(u32,u32,Parcel)>>,fail:bool }
impl App {
    fn send(&self,id:u32,code:u32,value:Parcel)->io::Result<()> {
        self.replies.borrow_mut().push((id,code,value));
        if self.fail {Err(io::ErrorKind::Other.into())} else {Ok(())}
    }
}
#[derive(Default)]
struct Services {held:usize,fail:bool}
impl Services {
    fn hold(&mut self,_:&App,id:u32)->Result<(),Refusal> {
        assert_eq!(id,7);
        if self.fail {return Err(Refusal::Exception(1,"dead".into()))}
        self.held+=1; Ok(())
    }
    fn release(&mut self,_:&App,id:u32) {
        assert_eq!(id,7);assert!(self.held>0);self.held-=1;
    }
}
#[derive(Default)]
struct Sessions {live:Vec<Session>}
impl Sessions {
    fn passes(&self,node:u64)->bool{node==77}
    fn handed_over(&mut self,_:u64){panic!("unexpected screen")}
}
struct Auth { account_type:String,custom_tokens:bool }
struct Known { authenticator:Auth }
#[derive(Default)]
struct Facades { pending:Option<bool>, reads:usize, saved:usize, removed:usize }
impl Facades {
    fn account_news(&mut self,pkg:&str)->Option<bool>{
        assert_eq!(pkg,"app");
        self.reads+=1;self.pending.take()
    }
    fn remove_account(&mut self,_:&(String,String))->io::Result<bool>{self.removed+=1;Ok(true)}
    fn account_types(&self)->&[Known]{&[]}
    fn save_account_token(&mut self,key:&(String,String),kind:&str,_:&str)->io::Result<()>{
        assert_eq!(key,&("type".into(),"name".into()));
        assert_eq!(kind,"kind");self.saved+=1;Ok(())
    }
    fn account_confirmed(&mut self,_:&(String,String),_:i64)->io::Result<bool>{Ok(true)}
    fn account_authenticated(&mut self,_:&(String,String))->io::Result<Option<i64>>{Ok(Some(1))}
}
struct Bind {package_name:String}
struct Start {bind:Bind}
struct Authority<'a>{
    app:&'a App,services:Services,accounts:Sessions,start:Start,facades:Option<Facades>,
    broadcasts:Vec<(String,i32,Option<String>)>,choices:Vec<(String,String)>,unbound:Vec<u64>,
    refuse_first:bool,
}
fn owner(app:&App)->Authority<'_>{
    Authority{app,services:Services{held:1,fail:false},accounts:Sessions::default(),
        start:Start{bind:Bind{package_name:"app".into()}},facades:Some(Facades::default()),
        broadcasts:vec![],choices:vec![],unbound:vec![],refuse_first:false}
}
impl Authority<'_>{
    fn deliver_broadcast(&mut self,intent:&Intent,_:&[u8],_:&[u8])->Result<(),Refusal>{
        self.broadcasts.push((intent.action.clone().unwrap(),intent.flags,intent.package.clone()));
        if self.refuse_first && self.broadcasts.len()==1 {
            return Err(Refusal::Exception(0,"refused".into()))
        }
        Ok(())
    }
    fn request_choice(&mut self,offers:Vec<choice::Offer>,hears:choice::Hears) {
        let choice::Hears::Response(id)=hears;
        assert_eq!(id,7); assert_eq!(self.services.held,2);
        for choice::Offer::Account(key) in offers {self.choices.push(key);}
    }
    fn keep_bundle(&mut self,_:&mut PrivateExtras)->Result<(),Refusal>{Ok(())}
    fn searched(&mut self,_:u64,_:&PrivateExtras){panic!()}
    fn adding_reply(&mut self,_:u64,_:&Outcome,_:impl FnOnce(&PrivateExtras)->Option<io::Result<Intent>>){panic!()}
    fn adding_told(&mut self,_:u64,_:&Outcome){panic!()}
    fn answer_other_account(&mut self,_:u32,_:u32,_:&Outcome){panic!()}
    fn unbind_service(&mut self,holder:Holder)->Result<bool,Refusal>{
        let Holder::Account(id)=holder;
        assert!(!self.accounts.live.iter().any(|s|s.id==id));
        assert_eq!(self.services.held,0);
        self.unbound.push(id);
        Ok(true)
    }
"""


class AccountAuthority(unittest.TestCase):
    def test_response(self):
        exercise(r"""
pub fn run(){
    let mut skipped=0;
    for fail in [false,true] {
        let app=App::default();
        let mut a=owner(&app);
        a.services.fail=fail;
        HEADERS.store(0,Relaxed);
        a.tell_asker(Asker::Own{response:7,pid:10},
            &Outcome::Choose("kind".into(),vec!["one".into(),"two".into()]));
        skipped+=HEADERS.load(Relaxed);
        assert!(app.replies.borrow().is_empty());
        if fail { assert_eq!(a.services.held,0); assert!(a.choices.is_empty()); }
        else {
            assert_eq!(a.services.held,1);
            assert_eq!(a.choices,[("kind".into(),"one".into()),("kind".into(),"two".into())]);
        }
    }
    for fail in [false,true] {
        let app=App{fail,..Default::default()};
        let mut a=owner(&app);
        let mut b=Writer::default();
        b.i32(28).i32(0x4c444e42).i32(1).i32(0x73622a85).i32(0).i64(77).i64(77);
        let result=PrivateExtras::read(&mut Reader::with_objects(&b.bytes,&[12])).unwrap().unwrap();
        HEADERS.store(0,Relaxed);
        a.account_response(7,&Outcome::Result(result));
        a.account_response(7,&Outcome::Error(4,"canceled".into()));
        assert_eq!(HEADERS.load(Relaxed),2);
        let sent=app.replies.borrow();
        assert_eq!(sent.len(),2);
        for (i,(handle,code,parcel)) in sent.iter().enumerate() {
            assert_eq!(*handle,7);
            assert_eq!(*code,(i+1) as u32);
            let mut r=Reader::with_objects(&parcel.0,&parcel.1);
            r.interface("android.accounts.IAccountManagerResponse").unwrap();
            if i==0 {
                assert_eq!(r.i32().unwrap(),1);
                assert_eq!(parcel.1,[r.position()+12]);
                assert_eq!(PrivateExtras::read(&mut r).unwrap().unwrap().nodes(),[77]);
            } else {
                assert_eq!(r.i32().unwrap(),4);
                assert_eq!(r.string().unwrap(),"canceled");
                assert!(parcel.1.is_empty());
            }
            assert!(r.is_empty());
        }
    }
    println!("discarded headers {skipped}");
    assert_eq!(skipped,0);
}
""")

    def test_news(self):
        exercise(r"""
pub fn run(){
    let app=App::default();
    let mut a=owner(&app);
    let (_,quiet)=measured(||a.tell_account_news());
    assert_eq!(a.facades.as_ref().unwrap().reads,1);
    a.facades=None;
    let (_,absent)=measured(||a.tell_account_news());
    assert!(a.broadcasts.is_empty());
    for waits in [false,true] {
        let mut b=owner(&app);
        b.facades.as_mut().unwrap().pending=Some(waits);
        b.refuse_first=waits;
        b.tell_account_news();
        b.tell_account_news();
        assert_eq!(b.facades.as_ref().unwrap().reads,2);
        assert_eq!(b.broadcasts.len(),1+waits as usize);
        if waits { assert_eq!(b.broadcasts[0],("android.accounts.action.VISIBLE_ACCOUNTS_CHANGED".into(),0x40000000,Some("app".into()))); }
        assert_eq!(b.broadcasts[waits as usize],("android.accounts.LOGIN_ACCOUNTS_CHANGED".into(),0x05000000,None));
    }
    println!("quiet {quiet:?} absent {absent:?}");
    assert_eq!((quiet,absent),((0,0),(0,0)));
}
""")

    def test_result(self):
        exercise(r"""
fn finish(large:bool,code:u32,error:bool)->(usize,usize){
    let app=App::default();
    let mut a=owner(&app);
    let mut ask=Ask{code,account_type:"type".into(),name:Some("name".into()),kind:Some("kind".into()),..Default::default()};
    if large {
        ask.features=Some(vec!["feature".repeat(64);64]);
        ask.options=Some(PrivateExtras::default().with(&[],&[("x",Extra::Text("a".repeat(4096)))]).unwrap());
    }
    a.accounts.live.push(Session{id:10,ask,asker:Asker::Own{response:7,pid:101},screen:None,search:Search::default()});
    let result=if error {PrivateExtras::of(vec![1,0,0,0])} else {
        PrivateExtras::default().with(&[],&[
            (ACCOUNT_NAME,Extra::Text("name".into())),(ACCOUNT_TYPE,Extra::Text("type".into())),
            (BOOLEAN_RESULT,Extra::Boolean(true)),(AUTH_TOKEN,Extra::Text("placeholder".into()))]).unwrap()
    };
    let (_,cost)=measured(||a.account_result(10,result));
    a.account_result(10,PrivateExtras::default());
    assert!(a.accounts.live.is_empty());
    assert_eq!(a.unbound,[10]);
    let sent=app.replies.borrow();
    assert_eq!(sent.len(),1);
    assert_eq!(sent[0].1,if error {ON_ERROR}else{ON_RESULT});
    let f=a.facades.as_ref().unwrap();
    assert_eq!(f.saved,(!error && code==GET_AUTH_TOKEN) as usize);
    assert_eq!(f.removed,(!error && code==REMOVE_ACCOUNT) as usize);
    if !error {
        let mut r=Reader::new(&sent[0].2.0);
        r.interface(RESPONSE).unwrap();
        assert_eq!(r.i32().unwrap(),1);
        let body=PrivateExtras::read(&mut r).unwrap().unwrap();
        let entries=body.whole_entries().unwrap();
        assert_eq!(has(&entries,AUTH_TOKEN),code==GET_AUTH_TOKEN);
        assert_eq!(has(&entries,LAST_AUTHENTICATED),code==CONFIRM_CREDENTIALS);
    }
    cost
}
pub fn run(){
    // Oversized input is rejected through the real decoder. This also
    // initializes stderr outside the paired malformed-input measurements.
    let app=App::default();
    let mut owner=owner(&app);
    let mut body=Writer::default();
    body.i32(513);
    for i in 0..513 {body.string(&format!("k{i}")).i32(-1);}
    owner.accounts.live.push(Session{id:10,ask:Ask{code:GET_AUTH_TOKEN,..Default::default()},
        asker:Asker::Own{response:7,pid:101},screen:None,search:Search::default()});
    owner.account_result(10,PrivateExtras::of(body.bytes));
    assert_eq!(owner.unbound,[10]);
    assert_eq!(app.replies.borrow()[0].1,ON_ERROR);
    assert_eq!(owner.facades.as_ref().unwrap().saved,0);
    let mut costs=Vec::new();
    for code in [GET_AUTH_TOKEN,REMOVE_ACCOUNT,CONFIRM_CREDENTIALS,HAS_FEATURES] {
        for error in [false,true] {
            let small=finish(false,code,error);
            let large=finish(true,code,error);
            println!("code {code} malformed {error} calls {small:?}/{large:?}");
            costs.push((small,large));
        }
    }
    for (small,large) in costs {assert_eq!(small,large);}
}
""")
