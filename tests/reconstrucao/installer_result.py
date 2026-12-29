"""Installer result boundaries in a private directory with no real APK or caller."""
import os
import unittest
from unittest.mock import patch

from .installer_snapshots import ANDROID, SRC, method, region
from .profile_presence import native_pilot
from .refusal_clients import run
from .selecao import function, pilot


def methods(*names):
    return "\n".join(method(SRC, name) for name in names if "fn "+name+"(" in SRC)


def program(body):
    root = ANDROID / "activity/authority/package_installer"
    eligible = function((root/"eligibility.rs").read_text().replace(
        "pub(in super::super) ", ""), "silent_update_eligible")
    outcome = region(SRC, "enum CommitOutcome", "#[derive(Default)]")
    commit = region(SRC, "let outcome = self.commit_session(id)?;", "\n            }")
    return (SETUP + eligible + "\n#[derive(Debug)]\n" + outcome
            + "\nimpl Session {\n" + methods("delivery") + r"""
fn staged_path(&self,single:Option<&str>)->Result<PathBuf,Refusal>{
    // Archive validation and delivery pilots always supply one ready APK.
    assert_eq!(single,Some("one.apk"));Ok(self.staging.join("one.apk"))
}
""" + "\n}\nimpl Owner {\n"
            + methods("commit_session","install_staged","reject_commit","deliver_status",
                      "send_status","hand_to_installer","end_session")
            .replace('#[cfg(feature = "counter-audit")]', "")
            + "\nfn commit(&mut self)->Result<(),Refusal>{let id=31;let mut reply=Writer::default();"
            + commit + "assert_eq!(reply.0,[0]);Ok(())}\n}\n" + body)


SETUP = r'''
use std::{cell::{Cell,RefCell},collections::BTreeMap,fs::File,io::{self,Write},path::{Path,PathBuf}};
#[derive(Debug)]enum Refusal{Exception(i32,String)}
fn unanswered(s:impl Into<String>)->Refusal{Refusal::Exception(-2,s.into())}
const EX_SECURITY:i32=-1;
const USER_ACTION_NOT_REQUIRED:i32=2;
const STATUS_SUCCESS:i32=0;
const STATUS_FAILURE_INVALID:i32=4;
const STATUS_FAILURE_ABORTED:i32=3;
const STATUS_FAILURE_INCOMPATIBLE:i32=7;
const ON_SESSION_FINISHED:u32=11;
const UPDATE_PACKAGES_WITHOUT_USER_ACTION:&str="update";
const MAX_SPLIT_BYTES:u64=500;
thread_local! {
 static EVENTS:RefCell<Vec<String>>=RefCell::new(Vec::new());
 static PTR:Cell<usize>=Cell::new(0);
 static GETS:Cell<usize>=Cell::new(0);
}
fn record(s:String){EVENTS.with_borrow_mut(|v|v.push(s))}
fn events()->Vec<String>{EVENTS.take()}
fn owned(s:&str)->String{
 let x=s.to_owned();PTR.set(x.as_ptr() as usize);x
}
fn is_zip_archive(_: &File)->io::Result<bool>{Ok(true)}
fn sha256_stream_hex(_: &File,_:u64)->io::Result<String>{Ok("pin".into())}
fn validate_split_set(_: &Path,_:&[(String,u64)])->Result<String,String>{Err(owned("private split"))}
fn write_source_metadata(_: &Path,_:&str,_:i32){}
#[derive(Default)]struct Params{app_package_name:Option<String>,require_user_action:i32,package_source:i32}
#[derive(Default)]struct Session{
 id:i32,params:Params,installer_package:String,staging:PathBuf,status_receiver:Option<u64>,
 splits:BTreeMap<String,u64>,failed:bool,error_code:i32,error_message:Option<String>,
 asked:bool,kept:bool,committed:bool,digest:Option<String>,
}
impl Session{
 fn seal(&mut self)->Result<(),Refusal>{Ok(())}
 fn read_only(&self)->io::Result<()>{Ok(())}
}
#[derive(Default)]struct Writer(Vec<i32>);
impl Writer{fn i32(&mut self,n:i32)->&mut Self{self.0.push(n);self}}
struct Intent(String);
fn status_fill_intent(id:i32,status:i32,msg:Option<&str>,pkg:Option<&str>,pre:Option<i32>)->Option<Intent>{
 assert_eq!((id,pre),(31,None));
 Some(Intent(format!("{status}/{}:{}",pkg.unwrap_or("-"),msg.unwrap_or("-"))))
}
struct Installer{sessions:BTreeMap<i32,Session>}
impl Installer{
 fn notify(&self,_:(),code:u32,fill:impl Fn(&mut Writer)){
    assert_eq!(code,11);
    let mut w=Writer::default();fill(&mut w);assert_eq!(w.0[0],31);
    record(format!("notify {}",w.0[1]));
 }
}
struct Actions(bool);
impl Actions{fn open_installer(&self,_:&Path)->io::Result<bool>{Ok(self.0)}}
struct Permissions(bool);
impl Permissions{
 fn may_offer_installs(&self,_:i32)->Option<bool>{Some(true)}
 fn declares(&self,_:i32,_:&str)->bool{true}
 fn store(&self,_:i32)->bool{self.0}
}
enum SilentUpdateOutcome{Updated{package:String},Incompatible(String),NeedsUserAction}
struct Others(u8);
impl Others{
 fn silent_update(&self,_:&Path,_:&str,_:i32)->io::Result<SilentUpdateOutcome>{
    match self.0{
        1=>Ok(SilentUpdateOutcome::Updated{package:owned("private.result")}),
        2=>Ok(SilentUpdateOutcome::Incompatible(owned("private cause"))),
        3=>Err(io::Error::other("private path")),
        _=>Ok(SilentUpdateOutcome::NeedsUserAction)
    }
 }
}
struct Info{target_sdk_version:i32}
struct Bind{info:Info}
struct Start{uid:i32,permissions:Permissions,actions:Option<Actions>,others:Option<Others>,bind:Bind}
struct Owner{installer:Installer,app:(),start:Start,reject:bool}
impl Owner{
 fn new(which:u8,files:&[&str])->Self{
    let mut s=Session{id:31,staging:"private-dir".into(),status_receiver:Some(4),..Default::default()};
    s.params.require_user_action=2;s.params.app_package_name=Some("private.request".into());
    std::fs::create_dir_all(&s.staging).unwrap();
    for file in files{
        s.splits.insert(file.to_string(),0);
        std::fs::write(s.staging.join(file),if *file=="private.bad"{"!"}else{"1234"}).unwrap();
    }
    Self{installer:Installer{sessions:[(31,s)].into()},app:(),reject:false,start:Start{
        uid:1,permissions:Permissions(false),actions:None,others:Some(Others(which)),
        bind:Bind{info:Info{target_sdk_version:35}}}}
 }
 fn own_session(&self,id:i32)->Result<&Session,Refusal>{GETS.set(GETS.get()+1);Ok(&self.installer.sessions[&id])}
 fn own_session_mut(&mut self,id:i32)->Result<&mut Session,Refusal>{
   GETS.set(GETS.get()+1);Ok(self.installer.sessions.get_mut(&id).unwrap())
 }
 fn send_pending(&mut self,r:Option<u64>,i:Option<Intent>,_:Option<()>)->Result<(),Refusal>{
   assert_eq!(r,Some(4));record(i.unwrap().0);
   if self.reject{Err(Refusal::Exception(-7,"private refusal".into()))}else{Ok(())}
 }
 fn install_packages_allowed(&self)->bool{true}
 fn deliver_question(&self,id:i32){assert!(self.installer.sessions[&id].asked);record("question".into())}
}
'''


class InstallerResult(unittest.TestCase):
    def setUp(self):
        env = patch.dict(os.environ)
        env.start()
        self.addCleanup(env.stop)
        os.environ.pop("AETHER_AUDIT_INSTALL", None)

    def test_outcomes(self):
        code = program(r'''
fn main(){
    let mut a=Owner::new(0,&["private.bad"]);a.commit().unwrap();
    let mut b=Owner::new(1,&["one.apk"]);b.commit().unwrap();
    let mut c=Owner::new(0,&["one.apk"]);c.commit().unwrap();
    let mut d=Owner::new(0,&["one.apk"]);d.start.permissions.0=true;
    d.start.actions=Some(Actions(true));d.commit().unwrap();
    assert!(d.installer.sessions[&31].kept);
}
''')
        self.assertEqual(run(code, closed=True), b"""level=INFO event=installer.commit result=failed status=4
level=INFO event=installer.commit result=updated
level=INFO event=installer.commit result=question
level=INFO event=installer.commit result=installer
""")

    def test_failure(self):
        pilot(program(r'''
fn main(){
 for receiver in [Some(4),None]{
   for (files,status,reason) in [(vec![],4,"No APK files staged"),(vec!["private.bad"],4,"Invalid APK archive: private.bad"),
                (vec!["one.apk","two.apk"],7,"private split")]{
     let mut a=Owner::new(0,&files);a.own_session_mut(31).unwrap().status_receiver=receiver;
     GETS.set(0);let _=a.commit_session(31).unwrap();
     let s=&a.installer.sessions[&31];
     assert!(s.failed && !s.committed && !s.kept);
     assert_eq!(s.error_code,status);assert_eq!(s.error_message.as_deref(),Some(reason));
     let mut expected=vec!["notify 0".to_owned()];
     if receiver.is_some(){expected.push(format!("{status}/private.request:{reason}"))}
     assert_eq!(events(),expected);
     if status==7{
        assert_eq!(s.error_message.as_ref().unwrap().as_ptr() as usize,PTR.get(),"split message was cloned");
     }
     assert!(GETS.get()<=2,"checked session lookups: {}",GETS.get());
   }
 }
}
'''))

    def test_delivery(self):
        code = program(r'''
fn main(){
    let mut a=Owner::new(0,&[]);a.reject=true;
    a.send_status(None,None);
    a.end_session(31,3,Some("private cause"));assert!(a.installer.sessions.is_empty());
    assert_eq!(events(),["3/private.request:private cause","notify 0"]);
    let mut b=Owner::new(0,&[]);b.hand_to_installer(31).unwrap();
    if std::env::var_os("AETHER_AUDIT_INSTALL").is_some(){
        assert!(b.installer.sessions[&31].kept);assert!(events().is_empty());
    }else{
        assert!(b.installer.sessions.is_empty());
        assert_eq!(events(),["3/private.request:Aether Installer handoff aborted","notify 0"]);
    }
}
''')
        prefix = b"""level=WARN event=installer.status_missing
level=INFO event=installer.ended status=3
level=WARN event=installer.delivery_failed exception=-7
"""
        self.assertEqual(run(code, closed=True), prefix + b"level=INFO event=installer.ended status=3\n")
        os.environ["AETHER_AUDIT_INSTALL"] = "1"
        self.assertEqual(run(code, closed=True), prefix + b"level=INFO event=installer.staged session=31\n")

    def test_update(self):
        pilot(program(r'''
fn main(){
 for kind in [1,2,3,0]{
    let mut a=Owner::new(kind,&["one.apk"]);GETS.set(0);
    let _=a.commit_session(31).unwrap();
    let s=&a.installer.sessions[&31];
    match kind{
        1=>{assert!(s.committed && !s.failed);
            assert_eq!(events(),["notify 1","0/private.result:-"]);
            assert_eq!(s.params.app_package_name.as_ref().unwrap().as_ptr() as usize,PTR.get(),"package was cloned");}
        2=>{assert!(s.failed && !s.committed);
            assert_eq!(events(),["notify 0","7/private.request:private cause"]);
            assert_eq!(s.error_message.as_ref().unwrap().as_ptr() as usize,PTR.get(),"cause was cloned");}
        _=>{assert!(s.committed && s.asked);assert_eq!(events(),["question"]);}
    }
    assert!(GETS.get()<=3,"checked session lookups: {}",GETS.get());
 }
}
'''))

    def test_paths(self):
        native_pilot(path_fixture() + r'''
fn main(){
 for n in [1,64]{
    let mut session=Session{staging:PathBuf::from("private-dir"),..Default::default()};
    for i in 0..n{session.splits.insert(format!("b{i}.aPK"),1);}
    let single=(n==1).then_some("b0.aPK");
    FRESH.store(0,Relaxed);
    let path=session.staged_path(single).unwrap();
    let cost=FRESH.load(Relaxed);
    assert_eq!(path,if n==1{session.staging.join("b0.aPK")}else{session.staging.clone()});
    eprintln!("ready names={n}, fresh={cost}");
    assert!(cost<=1);
 }
 let a=Owner::new(0,&["file"]);
 let s=&a.installer.sessions[&31];
 assert_eq!(s.staged_path(Some("file")).unwrap(),s.staging.join("package.apk"));
 assert_eq!(std::fs::read(s.staging.join("package.apk")).unwrap(),b"1234");
 let a=Owner::new(0,&["x","y","a.aPk"]);
 let s=&a.installer.sessions[&31];
 assert_eq!(s.staged_path(None).unwrap(),s.staging);
 for file in ["x.apk","y.apk","a.aPk"]{assert!(s.staging.join(file).is_file());}
}
''')

    def test_collision(self):
        native_pilot(path_fixture() + r'''
fn main(){
 let a=Owner::new(0,&["a","b","b.apk"]);
 let s=&a.installer.sessions[&31];
 std::fs::write(s.staging.join("b.apk"),"stay").unwrap();
 let result=s.staged_path(None);
 let preserved=std::fs::read(s.staging.join("b.apk")).unwrap();
 assert_eq!(preserved,b"stay","renaming b replaced a validated split");
 assert!(result.is_err());
 for name in ["a","b"]{assert!(s.staging.join(name).is_file());}
 assert!(!s.staging.join("a.apk").exists());
 let single=Owner::new(0,&["z"]);
 let s=&single.installer.sessions[&31];
 let target=s.staging.join("package.apk");
 std::os::unix::fs::symlink("missing",&target).unwrap();
 assert!(s.staged_path(Some("z")).is_err());
 assert!(target.is_symlink() && s.staging.join("z").is_file());
 // The pinned native operation itself must also deny replacement.
 let dir=File::open(&s.staging).unwrap();
 let failure=platforms::private_files::rename(&dir,b"z",&dir,b"package.apk",false).unwrap_err();
 assert_eq!(failure.kind(),io::ErrorKind::AlreadyExists);
 assert!(target.is_symlink() && s.staging.join("z").is_file());
}
''')


def path_fixture():
    from .allocations import FRESH_COUNTER
    host = (ANDROID.parents[1] / "platforms/macos/private_files/directory.rs").read_text()
    functions = ("validate_component", "component", "status_of", "status_of_component", "rename")
    native = "\n".join(function(host, name) for name in functions)
    return FRESH_COUNTER + SETUP.replace("io::{self,Write}", "io") + r"""
mod platforms {pub mod private_files {
use std::{fs::File,io,ffi::{CStr,CString},os::fd::AsRawFd};
""" + native + "\n}}\nimpl Session {\n" + method(SRC, "staged_path") + "\n}\n"
