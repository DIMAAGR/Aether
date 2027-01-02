"""AET-249. Activity ownership pilots. Never launch a guest or an installed app."""
from hashlib import sha256
import re
import unittest

from .selecao import ROOT
from .constant_modules import pilot

ACT = ROOT / "src/subsystems/android/activity"


def unit(folder, part="mod"):
    path = ACT / folder / (part + ".rs")
    if not path.is_file():
        raise AssertionError(str(path.relative_to(ROOT)))
    return path.read_text()


def method(source, name):
    match = re.search(r"(?ms)^( *)(?:pub(?:\([^)]+\))? )?(fn " + name + r"\b.*?^\1\})", source)
    if not match:
        raise AssertionError(name)
    return match[2]


def leaf(folder, child):
    """Recreate a pilot's original single-module visibility at the extraction boundary."""
    return unit("authority/" + folder, child).removeprefix("use super::*;\n\n").replace(
        "pub(super) fn ", "fn ").replace("pub(in super::super) fn ", "pub(super) fn ")


class ActivityOwners(unittest.TestCase):
    def owners(self, folder, groups, *, files=(), frozen=()):
        front = unit(folder)
        self.assertFalse((ACT / folder).with_suffix(".rs").exists())
        for name, digest in files:
            path = ACT / folder / name
            self.assertEqual(sha256(path.read_bytes()).hexdigest(), digest, name)
        for marker, size, digest in frozen:
            data = front.encode()
            start = data.index(marker.encode())
            self.assertEqual(sha256(data[start:start+size]).hexdigest(), digest, marker)
        for child, methods in groups.items():
            self.assertIn(f"mod {child};", front)
            text = unit(folder, child)
            self.assertNotIn("#[test]", text)
            for name in methods.split():
                self.assertRegex(text, r"\bfn " + name + r"\b")
                self.assertNotRegex(front, r"\bfn " + name + r"\b")

    def test_bind(self):
        self.owners("bind", {
            "encode": "long_array common_services parcel write",
        }, files=(
            ("tests.rs", "603bd08d51d6e4bdd1942a4ee4aa48b6a2d69623311e77435a54c08541a09cec"),
        ), frozen=(
            ('#[cfg(test)]\npub(super) mod tests;\n', 35,
             "f5e5016b101f2541b592fb555fb7934d7149fed5a6e6c9573c90d2f12a8a9ca6"),
        ))

    def test_shared_files(self):
        self.owners("authority/shared_files", {
            "staging": "create add_buffered add_apk drop",
            "acquisition": "open_request receive_files_in open_shared",
        }, files=(
            ("tests.rs", "7073a2d0761819035783ae106bd3a1bc3b4418fdb29fd55b516e0867eaaf2ebb"),
        ), frozen=(
            ('#[cfg(test)]\nmod tests;\n', 24,
             "ed6a6ed2629a5e28fec619c5e7f030309b98af77d33e77afa1fd47782e131c5f"),
        ))

    def test_transaction(self):
        self.owners("transaction", {
            "encode": "class flag write",
            "delivery": "schedule",
        }, files=(
            ("tests.rs", "3789772bcb759c4cf06c429f32a3dd3d3b4301c94da93fac91ed1546cd4a4aa8"),
        ), frozen=(
            ('/// Reads back what [`schedule`] writes, for the comparison with the\n/// reference. Binder objects are skipped and come back as `Node(0)`.\n', 8014,
             "1bd6f8afe1d507c1ed11b8a2f5a2e92cbe82b6b4b6004186be4d2b70bf98bddc"),
        ))

        encode = unit("transaction", "encode")
        self.assertIn("pub(super) fn class(", encode)
        self.assertNotIn("fn write_rect(", encode)
        self.assertIn("writer.null_binder()", method(encode[encode.index("impl Token {"):], "write"))
        window = method(encode[encode.index("impl ActivityWindowInfo {"):], "write")
        self.assertIn("self.task_bounds.write(writer)", window)
        self.assertIn("self.task_fragment_bounds.write(writer)", window)

    def test_companions(self):
        self.owners("authority/companions", {
            "providers": "sibling_holder local_holder sibling_provider forget_waiting",
            "members": "ensure_process companion_call companion_died",
        })

    def test_media(self):
        self.owners("authority/media", {
            "inventory": "sees visit scan open delete",
            "query": "select target sql",
            "cursor": "row serve answer",
        }, files=(
            ("tests.rs", "2b24f26b50b7900bbb531ccb684f08d840d7ca4feefee5465375dbad69efe340"),
        ), frozen=(
            ('#[cfg(test)]\nmod tests;\n', 24,
             "ed6a6ed2629a5e28fec619c5e7f030309b98af77d33e77afa1fd47782e131c5f"),
        ))

        self.assertIn("pub(super) use super::super::cursor::FIRST_OPEN_NODE;",
                      unit("authority/media", "cursor"))

    def test_documents(self):
        self.owners("authority/documents", {
            "permissions": "persist grant granted grants",
            "protocol": "row serve answer",
            "picker": "ask_host document_chosen deliver",
        }, files=(
            ("tests.rs", "2bdc22a17912f3b775a30ec31f423d3fbdb8aacc21c7ebe2d84ca2147e1c7b21"),
        ), frozen=(
            ('#[cfg(test)]\nmod tests;\n', 24,
             "ed6a6ed2629a5e28fec619c5e7f030309b98af77d33e77afa1fd47782e131c5f"),
        ))

        picker = method(unit("authority/documents", "picker"), "install_apk")
        call = "super::super::package_installer::write_source_metadata(folder.path(), &caller, 1)"
        self.assertEqual(picker.count(call), 1)
        self.assertLess(picker.index("self.receive_apk(uri)?"), picker.index(call))
        self.assertLess(picker.index(call), picker.index("folder.read_only()?"))
        self.assertLess(picker.index("folder.read_only()?"), picker.index("actions.open_installer("))
        self.assertIn("mod package_installer;", unit("authority"))
        facade = unit("authority", "package_installer")
        self.assertRegex(facade, r"pub\(super\) use staging::[^;]*\bwrite_source_metadata\b")
        staging = unit("authority/package_installer", "staging")
        self.assertIn("pub(in super::super) fn write_source_metadata(", staging)

    def test_grants(self):
        self.owners("authority/grants", {
            "prompt": "known request_permissions permission_manager",
            "choices": "advance_requests record permission_answered",
        }, frozen=(
            ('#[cfg(test)]\nimpl Requests {\n', 269,
             "d8657b0003d7f2e76825f2543a2be6e751394cb569889209b7828a2a2d76cda1"),
        ))

    def test_broadcasts(self):
        self.owners("authority/broadcasts", {
            "filters": "accepts broadcast_call",
            "delivery": "receiver_finished advance_broadcasts deliver_broadcast",
        }, frozen=(
            ('    #[cfg(test)]\n    pub(super) fn expire(&mut self) {\n', 218,
             "3749b5886c9d5184aa75a69de3990c9897284d450edaba8e291bd8e5f3cf97ca"),
        ))

    def test_jobs(self):
        self.owners("authority/jobs", {
            "constraints": "retry reasons expired",
            "protocol": "parameters job_request schedule_job",
            "execution": "cancel_jobs attend_jobs job_callback",
        })

    def test_services(self):
        self.owners("authority/services", {
            "registry": "hold release retrieve",
            "dispatch": "service_call",
            "start": "bring_up stop_token process_ended",
            "binding": "request_binding publish_service unbind",
            "foreground": "set_foreground service_done",
        }, frozen=(
            ('    #[cfg(test)]\n    pub(super) fn last(&self) -> u64 {\n', 86,
             "a665b58c9b68d0744e30067f0a2bb411567a02971450fb3c45946042625cdab3"),
        ))

    def test_accounts(self):
        self.owners("authority/accounts", {
            "protocol": "answers handle",
            "discovery": "find_authenticators account_call",
            "session": "open_account_session account_response end_account",
        }, frozen=(
            ('    #[cfg(test)]\n    pub(super) fn offer(&mut self, uid: u32, screen: &Intent) {\n', 391,
             "06e29819eea4731fdf0859ae03b89255e71de7fd1e77ee5b1da504674702d625"),
        ))

    def test_providers(self):
        self.owners("authority/neighbors/providers", {
            "paths": "covers may_open lets_in",
            "acquisition": "other_provider leave_provider settle_provider",
            "dispatch": "provider_call nullable_uri",
        })

    def test_neighbors(self):
        self.owners("authority/neighbors", {
            "catalog": "installed visible_packages",
            "links": "bind_other unbind_other neighbor_died",
            "accounts": "ask_other_authenticator account_done",
        }, files=(
            ("tests/accounts.rs", "97d40dc54e394178df6a3436203179e7216c2ae43f94938855de7bd734c50fdd"),
            ("tests/screens.rs", "2b92228108d3841c34ba099501204300537809aefee6aded46070ff9abf27022"),
            ("tests/web.rs", "d4a3c79afcc8661d0f8b74c9dbd58f753380ddda3231369d335121a80b1741c5"),
            ("tests.rs", "8041ba518fa008c206884e4f6e2434ae3ca69977783fff51ee2e7e77454ff211"),
        ), frozen=(
            ('    #[cfg(test)]\n    pub(super) fn leave_when_unused_at(\n', 244,
             "2eb244d28fc1905276d1121afef9a38a716d62c683848894849f344387a941fd"),
            ('#[cfg(test)]\nmod tests;\n', 24,
             "ed6a6ed2629a5e28fec619c5e7f030309b98af77d33e77afa1fd47782e131c5f"),
        ))

    def test_handoff(self):
        self.owners("authority/handoff", {
            "task": "task_member live",
            "request": "start_activity destination keep_bundle",
            "finish": "finish_activity pop_activity destroyed",
            "transfer": "replace_without_window next_takes_over",
        }, frozen=(
            ('    #[cfg(test)]\n    pub(super) fn private_launch(\n', 247,
             "254f24714206a3e60214e1d84a5e72999d7e2dfb6dee7659a695db92812f6d23"),
            ('    #[cfg(test)]\n    pub(super) fn private_start(\n', 358,
             "5184adff961c272c4374ca89127b22b2e7ec2b6e5247211519e679bbfd4b5834"),
            ('#[test]\nfn a_start_may_bring_options_that_stay_on_this_display() {\n', 574,
             "3a0d1cf3aadd717d93309b5e07d3a9a1cb0c86848a8d344dceb05d1ec6a80506"),
        ))

    def test_authority(self):
        self.owners("authority", {
            "session": "own_process drained",
            "opening": "serve_visual valid_target",
            "requests": "dispatch unanswered",
            "providers": "published_providers publish_providers",
            "attach": "attach launch_items initial_launch",
            "transport": "event_source answer_with_file reply_flags",
        }, files=(
            ("tests.rs", "0b512e4d3b681f30602a0ceb2df07f93d1c29e89a1d83bb312c69197b9897904"),
        ), frozen=(
            ('    #[cfg(test)]\n    pub(crate) fn prepare_windows(\n', 442,
             "a811a4d3ef952a4c95737161e4e93144ab6f0725591bd5c441b18a0b5bae5515"),
            ('#[cfg(test)]\nmod tests;\n', 174,
             "1964f4bbad1edfab7f59d842f86d32cc3b9169c97c473e0617d6cf2e381c26c3"),
        ))

        self.assertIn("type SaveLanguage = ", unit("authority"))
        self.assertNotIn("type SaveLanguage = ", unit("authority", "opening"))

    def test_services_order(self):
        source = unit("bind")
        common = source[source.index("const COMMON:"):]
        select = method(unit("bind", "encode"), "common_services")
        pilot(common[:common.index("];")+2] + r'''
use std::io;
#[derive(Copy,Clone,Debug,PartialEq)] enum Binder{Null,Local(u64),Handle(u32)}
struct Bind{services:Vec<(String,Binder)>}
impl Bind {
''' + select + r'''
}
fn main() {
    let items:Vec<_>=COMMON.iter().enumerate().map(|(i,name)| (*name,Binder::Handle((i+1) as u32))).collect();
    let mut bind=Bind{services:items.iter().rev().map(|(n,h)|(n.to_string(),*h)).collect()};
    bind.services.push(("unlisted".into(),Binder::Null));
    assert_eq!(bind.common_services().unwrap(), items);
    bind.services.push((COMMON[0].into(),Binder::Local(4)));
    assert_eq!(bind.common_services().unwrap_err().kind(),io::ErrorKind::InvalidData);
    for value in [Binder::Null,Binder::Local(0),Binder::Handle(0)] {
        bind.services=vec![(COMMON[0].into(),value)];
        assert_eq!(bind.common_services().unwrap_err().kind(),io::ErrorKind::InvalidData);
    }
}
''')

    def test_attach(self):
        attach = method(unit("authority", "attach"), "attach")
        publish = method(unit("authority", "providers"), "publish_providers")
        pilot(r'''
use std::{io, cell::RefCell};
#[derive(Debug,PartialEq,Copy,Clone)]enum State{Starting,Attached}
#[derive(Debug)]enum Refusal{Exception(i32,String)}
const EX_SECURITY:i32=-1;
const EX_ILLEGAL_STATE:i32=-5;
fn malformed(_:io::Error)->Refusal{Refusal::Exception(-3,"malformed".into())}
fn unanswered(s:String)->Refusal{Refusal::Exception(-4,s)}
fn out_of_order(_:State)->Refusal{unanswered("order".into())}
struct Reader<'a>(&'a [i64]);
impl Reader<'_>{
    fn i64(&mut self)->io::Result<i64>{
        let (x,rest)=self.0.split_first().ok_or(io::ErrorKind::InvalidData)?;
        self.0=rest;Ok(*x)
    }
    fn handle(&mut self)->io::Result<u32>{self.i64().map(|x|x as u32)}
}
fn finish(r:&Reader)->Result<(),Refusal>{
    if r.0.is_empty(){Ok(())}else{Err(unanswered("tail".into()))}
}
struct Bind{services:Vec<(String,u32)>}
impl Bind{fn parcel(&self,font:Option<&u8>)->io::Result<()> {assert_eq!(font,Some(&8));Ok(())}}
struct Start{bind:Bind,start_seq:i64,font_map:Option<u8>,spawn:Option<()>,valid:bool}
impl Start{fn valid_target(&self)->bool{self.valid}}
mod bind{pub const BIND_APPLICATION:u32=5;}
const PROCESS_STATE_CACHED_EMPTY:u32=20;
struct App(RefCell<Vec<u32>>);
impl App{fn watch(&self,h:u32)->io::Result<()>{
    self.0.borrow_mut().push(h);if h==22{Err(io::ErrorKind::BrokenPipe.into())}else{Ok(())}
}}
struct Call<'a>(&'a [u32]);
fn published_providers(_: &Bind,t:u32,call:&Call,_:&mut Reader)->Result<Vec<u32>,Refusal>{
    assert_eq!(t,11); Ok(call.0.to_vec())
}
struct Authority{app:App,start:Start,state:State,thread:Option<u32>,window:Option<()>,rest:Option<()>,
                 providers:Vec<(usize,u32)>,providers_published:bool}
impl Authority{
    fn send(&mut self,c:u32,_:())->Result<(),Refusal>{self.app.0.borrow_mut().push(c);Ok(())}
    fn set_process_state(&mut self,s:u32)->Result<(),Refusal>{self.send(s,())}
''' + attach + "\n" + publish + r'''
}
fn main(){
    let mut a=Authority{app:App(RefCell::default()),state:State::Starting,thread:None,
        start:Start{bind:Bind{services:vec![("window".into(),7)]},start_seq:99,font_map:Some(8),
        spawn:None,valid:true},window:Some(()),rest:Some(()),providers:vec![],providers_published:false};
    for values in [&[11,98][..],&[0,99],&[11,99,0]]{
        assert!(a.attach(&mut Reader(values)).is_err());
        assert_eq!(a.state,State::Starting);assert!(a.app.0.borrow().is_empty());
    }
    a.attach(&mut Reader(&[11,99])).unwrap();
    assert_eq!(*a.app.0.borrow(),[11,5,20]);assert_eq!(a.thread,Some(11));
    assert!(a.start.font_map.is_none() && a.rest.is_some() && a.start.bind.services.is_empty());
    assert!(a.publish_providers(&Call(&[21,22,23]),&mut Reader(&[])).is_err());
    assert_eq!(*a.app.0.borrow(),[11,5,20,21,22]);assert_eq!(a.providers,[(0,21)]);
    assert!(!a.providers_published);
}
''')

    def test_drain(self):
        src = unit("authority", "session")
        pilot(r'''
use std::{io,cell::RefCell};
#[derive(PartialEq,Eq)]enum State{Attached,Destroyed,Lost}
struct App(RefCell<Vec<u32>>);
impl App{
    fn forget(&self,n:u32,d:bool)->io::Result<()>{
        assert!(!d);self.0.borrow_mut().push(n);
        if n==21 || n==11 {Err(io::Error::from_raw_os_error(n as i32))}else{Ok(())}
    }
}
struct Child;
impl Child{fn close(&mut self,_:&App){}}
struct DisplayManager;
impl DisplayManager{fn release(&mut self)->io::Result<()>{Err(io::Error::from_raw_os_error(61))}}
struct Facades;
impl Facades{fn release(&mut self)->io::Result<()>{Err(io::Error::from_raw_os_error(62))}}
const CHANGED:&str="changed";
struct Start{pid:u32,start_seq:i64}
#[derive(Debug)]struct DrainedActivity{pid:u32,sequence:i64}
struct A<'a>{app:&'a App,start:Start,providers:Vec<(usize,u32)>,thread:Option<u32>,
 state:State,display:Option<DisplayManager>,facades:Option<Facades>,
 neighbors:Child,services:Child,companions:Child}
impl A<'_>{
 fn ends_app(&self)->bool{false}
''' + method(src, "release_thread") + "\n" + method(src, "drained") + r'''
}
fn main(){
    let app=App(RefCell::default());
    let base=||A{app:&app,start:Start{pid:10,start_seq:20},providers:vec![],thread:None,
        state:State::Destroyed,display:None,facades:None,neighbors:Child,services:Child,companions:Child};
    let a=A{providers:vec![(0,21),(1,22)],thread:Some(11),display:Some(DisplayManager),
            facades:Some(Facades),..base()};
    assert_eq!(a.drained().unwrap_err().raw_os_error(),Some(21));
    assert_eq!(*app.0.borrow(),[21,22,11]);
    assert_eq!(A{state:State::Attached,..base()}.drained().unwrap_err().kind(),io::ErrorKind::ConnectionAborted);
    let done=base().drained().unwrap();assert_eq!((done.pid,done.sequence),(10,20));
}
''')

    def test_delivery(self):
        encode = unit("transaction", "encode")
        token = method(encode[encode.index("impl Token {"):], "write")
        schedule = method(unit("transaction", "delivery"), "schedule")
        wire = ACT.parent / "binder/wire.rs"
        pilot(f'#[path="{wire}"] mod wire;\n' + r'''
const TYPE_FD:u32=0x6664_2a85;
const TYPE_BINDER:i32=0x7362_2a85;
use wire::Writer;
mod bind{pub const DESCRIPTOR:&str="app";}
fn push_binder(w:&mut Writer,offsets:&mut Vec<u64>,node:u64) {
    offsets.push(w.bytes.len() as u64);
    w.i32(TYPE_BINDER).i32(0x1000).i64(node as i64).i64(node as i64).i32(12);
}
mod transaction {
    use super::*;
    #[derive(Copy,Clone)]enum Token{Node(u64),Null}
    struct Item(Token);
    impl Item{
        fn write(&self,w:&mut Writer,o:&mut Vec<u64>){self.0.write(w,o)}
    }
    impl Token{
''' + token + "\n}\nmod delivery{use super::*;\npub(super) " + schedule + r'''
}
pub fn run(){
    let (bytes,offsets)=delivery::schedule(&[Item(Token::Node(4)),Item(Token::Null),Item(Token::Node(6))]);
    let mut expected=Writer::default(); expected.interface("app").i32(1).i32(1).i32(3);
    let start=expected.bytes.len() as u64;
    assert_eq!(offsets,[start,start+56]);
    assert_eq!(bytes.len(),start as usize+84);
    assert_eq!(&bytes[..start as usize],expected.bytes.as_slice());
    for (&position,id) in offsets.iter().zip([4u64,6]){
        let i=position as usize;
        assert_eq!(&bytes[i+8..i+16],&id.to_le_bytes());
    }
}
}
fn main(){transaction::run()}
''')

    def test_shared_failure(self):
        folder = "authority/shared_files"
        owner = unit(folder)
        code = unit(folder, "staging")
        acquisition = unit(folder, "acquisition")
        decl = "use crate::core::constants::units::GIB;\n" + owner[owner.index("use std::{"):owner.index("struct Folder {")]
        decl = decl[:decl.rfind("pub(super)")]
        methods = "\n".join(method(code, name) for name in ("create", "add_buffered", "path"))
        pilot(r'''
use std::{io,fs::File,sync::Arc};
mod platforms{pub mod process{
    pub fn entropy(buf:&mut[u8])->std::io::Result<()>{buf.fill(7);Ok(())}
}}
''' + decl + "\nstruct Folder{path:PathBuf,taken:bool}\nimpl Folder{\n" + methods
              + "\n}\nimpl Drop for Folder{\n" + method(code, "drop") + "\n}\n"
              + method(acquisition, "visible") + "\n" + method(acquisition, "last_segment") + r'''
struct Docs;
impl Docs {fn name(&self,_:&str)->Option<String>{None}}
struct Owner {documents:Docs,calls:usize,source:Arc<File>}
impl Owner {
    fn media(&self)->Docs{Docs}
    fn open_shared(&mut self,uri:&str)->io::Result<(Arc<File>,Option<String>)>{
        self.calls+=1;
        if uri=="lost"{
            let path=std::fs::read_dir("stage")?.next().unwrap()?.path();
            assert_eq!(std::fs::read_dir(path)?.count(),2);
            return Err(io::ErrorKind::PermissionDenied.into())
        }
        Ok((self.source.clone(),None))
    }
''' + method(acquisition, "receive_files_in") + r'''
}
fn main(){
    let root=Path::new("stage");std::fs::create_dir(root).unwrap();
    std::fs::write("source",[42u8]).unwrap();
    let mut owner=Owner{documents:Docs,calls:0,source:Arc::new(File::open("source").unwrap())};
    let result=owner.receive_files_in(&["one/name","two/name","lost","later"].map(String::from),root);
    assert_eq!(result.err().unwrap().kind(),io::ErrorKind::PermissionDenied);
    assert_eq!(owner.calls,3);assert_eq!(Arc::strong_count(&owner.source),1);
    assert_eq!(std::fs::read_dir(root).unwrap().count(),0);
}
''')
