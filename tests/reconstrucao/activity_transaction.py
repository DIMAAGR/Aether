"""AET-241. Work repeated inside one Binder transaction of the activity authority.

Production bodies run over synthetic owners. No storage, guest or live service."""
import re
import unittest

from .account_choice import counter, part
from .activity_media import MODEL
from .activity_owners import leaf, method, unit
from .allocations import FRESH_COUNTER
from .audio_alarm import example as media_session
from .jobs_broadcasts import BROADCASTS, base
from .properties_area import METER
from .selecao import ROOT, function
from .constant_modules import pilot
from .strict_bool import strict_reader

ANDROID = ROOT / "src/subsystems/android"
AUTHORITY = ANDROID / "activity/authority"


def media(case):
    front = unit("authority/media")
    inventory, query, cursor = (leaf("media", name) for name in ("inventory", "query", "cursor"))
    provider = (AUTHORITY / "provider.rs").read_text()
    arm = part(cursor, "            OPEN_FILE | OPEN_ASSET_FILE | OPEN_TYPED_ASSET_FILE => {",
               "            CHECK_URI_PERMISSION =>")
    real = (part(front, "use crate::core::constants::android::storage::EMULATED_ROOT as ROOT;", "/// `MediaProvider.sMutableColumns`")
            + inventory[:inventory.index("/// `ModernMediaScanner")]
            + part(query, "impl Collection {", "impl Selection {")
            + part(inventory, "fn downloaded(", "impl Media {")
            + part(front, "fn failed(", "#[cfg(test)]"))
    real = real.replace("use super::*;", "")
    real = counter(real, "fn target(uri: &str) -> Result<Target, Refusal> {", "PARSES")
    # Every item method of the production impl, up to the deletion of rows.
    methods = part(inventory, "impl Media {", "    /// `MediaProvider.delete`")
    ends = inventory[inventory.index("impl Media {"):]
    methods += "\n" + "\n".join(method(ends, name) for name in ("name", "kind"))
    pilot(METER + MODEL.split("fn mime(")[0] + OPENING
          + "\n".join(function(provider, name) for name in ("open_mode", "typed")).replace("pub(super) ", "") + "\n"
          + real.replace("pub(super)", "pub(crate)") + methods.replace("pub(super)", "pub(crate)")
          + "\nfn serve(&self,call:&Call,request:&mut Request,uri:String,reply:())"
          + "->Result<Parcel,Refusal>{match call.code{\n" + arm + "\n_=>unreachable!()}}}\n"
          + "fn main(){\n" + case + "\n}")


OPENING = r"""
const READ:i32=1;const WRITE:i32=2;
const OPEN_FILE:u32=14;const OPEN_ASSET_FILE:u32=15;const OPEN_TYPED_ASSET_FILE:u32=23;
static PARSES:AtomicUsize=AtomicUsize::new(0);
mod libc{pub const O_RDONLY:i32=0;pub const O_WRONLY:i32=1;pub const O_RDWR:i32=2;
    pub const O_APPEND:i32=8;pub const O_TRUNC:i32=0x400;}
struct Call{code:u32}
struct Request(String);
impl Request{fn string(&mut self)->io::Result<String>{Ok(std::mem::take(&mut self.0))}}
fn malformed(_:io::Error)->Refusal{Refusal::Exception(-2,"parcel".into())}
struct Parcel{file:File,mode:String,code:u32}
fn opened(file:File,mode:&str,code:u32,_:())->Parcel{Parcel{file,mode:mode.into(),code}}
fn mime(_:&std::path::Path)->&'static str{"image/png"}
fn inode(name:&str)->i64{std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(name).unwrap()) as i64}
// MODE 1 lists a file number that no longer matches the name.
fn scan(_:&File)->io::Result<Vec<Item>>{
    SCANS.fetch_add(1,Relaxed);
    let id=inode("a.png");
    let listed=|id,path:&str,media|Item{id,parent:5,path:path.into(),size:1,modified:7,added:3,media};
    if MODE.load(Relaxed)==1{return Ok(vec![listed(id,"b.png",Some(TYPE_IMAGE))])}
    Ok(vec![listed(1,"Folder",None),listed(id,"a.png",Some(TYPE_IMAGE))])
}
mod private_files{
    use super::*;
    pub fn open_directory(_:&File,_:&[u8])->io::Result<File>{unreachable!()}
    pub fn open_for_append(d:&File,n:&[u8],s:bool)->io::Result<File>{open(d,n,s,true,false)}
    pub fn open(_:&File,n:&[u8],_:bool,write:bool,_:bool)->io::Result<File>{
        std::fs::OpenOptions::new().read(true).write(write).open(std::str::from_utf8(n).unwrap())
    }
}
fn provider(all:bool,images:bool)->Media{
    Media{root:Some(File::open(".").unwrap()),access:Access{all,images,..Access::default()}}
}
fn setup()->String{
    std::fs::write("a.png",b"old").unwrap();std::fs::write("b.png",b"other").unwrap();
    format!("content://media/external/images/media/{}",inode("a.png"))
}
fn code<T>(r:Result<T,Refusal>)->i32{match r{Err(Refusal::Exception(c,_))=>c,Ok(_)=>0}}
"""


class ActivityTransaction(unittest.TestCase):
    def test_typed_open(self):
        media(r"""
    let uri=setup();let m=provider(false,true);
    let ask=|m:&Media,code,argument:&str,uri:&str|m.serve(&Call{code},&mut Request(argument.into()),uri.into(),());
    let reply=ask(&m,OPEN_TYPED_ASSET_FILE,"image/*",&uri).unwrap_or_else(|_|panic!());
    let scans=SCANS.swap(0,Relaxed);
    assert_eq!((reply.mode.as_str(),reply.code),("r",OPEN_TYPED_ASSET_FILE));
    assert_eq!(std::io::read_to_string(reply.file).unwrap(),"old");
    // The type is refused before anything is opened, and a plain open keeps its order.
    assert_eq!(code(ask(&m,OPEN_TYPED_ASSET_FILE,"video/*",&uri)),DB_FILE_NOT_FOUND);
    SCANS.store(0,Relaxed);
    assert_eq!(code(ask(&m,OPEN_FILE,"bad",&uri)),DB_ILLEGAL_ARGUMENT);
    assert_eq!(SCANS.load(Relaxed),0,"a bad mode is refused before the lookup");
    assert_eq!(code(ask(&m,OPEN_FILE,"w",&uri)),EX_SECURITY);
    assert_eq!(code(ask(&m,OPEN_FILE,"r","content://media/external/images/media/1")),DB_FILE_NOT_FOUND);
    assert_eq!(code(ask(&provider(true,true),OPEN_FILE,"r","content://media/external/file/1")),DB_FILE_NOT_FOUND);
    assert_eq!(code(ask(&provider(false,false),OPEN_TYPED_ASSET_FILE,"image/*",&uri)),DB_FILE_NOT_FOUND);
    // A name that now belongs to another file never opens.
    MODE.store(1,Relaxed);
    assert_eq!(code(ask(&m,OPEN_TYPED_ASSET_FILE,"image/*",&uri)),DB_FILE_NOT_FOUND);
    MODE.store(0,Relaxed);
    let reply=ask(&provider(true,true),OPEN_FILE,"wt",&uri).unwrap_or_else(|_|panic!());
    assert_eq!(reply.file.metadata().unwrap().len(),0);
    println!("scans of one typed open {scans}");assert_eq!(scans,1);
""")

    def test_kind_parse(self):
        media(r"""
    let uri=setup();let m=provider(false,true);
    assert_eq!(m.kind(&uri),Some("image/png"));
    let (parses,scans)=(PARSES.swap(0,Relaxed),SCANS.swap(0,Relaxed));
    assert_eq!(m.kind("content://media/external/images/media"),Some("vnd.android.cursor.dir/image"));
    assert_eq!(m.kind("content://media/external/images/media/2"),None);
    assert_eq!(m.kind("content://org.example/1"),None);
    assert_eq!(m.name(&uri).as_deref(),Some("a.png"));
    println!("URI parses {parses}, scans {scans}");assert_eq!((parses,scans),(1,1));
""")

    def test_shared_name(self):
        acquisition = unit("authority/shared_files", "acquisition")
        opening = method(acquisition, "open_shared")
        opening = opening[:opening.index("        let (provider, handle)")]
        pilot("use crate::core::constants::android::content as content_types;\n" + SHARED + method(acquisition, "last_segment") + "\nimpl Owner{\n" + opening
              + 'if authority=="app"{return Ok(SHARED_APP)}Err(io::ErrorKind::NotFound.into())}\n'
                .replace("SHARED_APP", "app_file()")
              + method(acquisition, "receive_files_in") + r"""
}
fn main(){
    std::fs::write("one",[7]).unwrap();
    let mut o=Owner{documents:Docs};
    let uris=["content://media/1","content://media/2","content://docs/3","content://docs/none","content://app/a%2Fb.txt"]
        .map(String::from);
    let folder=o.receive_files_in(&uris,Path::new(".")).unwrap();
    let names=folder.names.borrow().clone();
    assert_eq!(names,["1.png","2.png","3.pdf","none","b.txt"]);
    assert!(o.receive_files_in(&["content://media/lost".into()],Path::new(".")).is_err());
    assert_eq!(o.receive_files_in(&["file:///x".into()],Path::new(".")).err().unwrap().kind(),io::ErrorKind::InvalidInput);
    println!("media providers {}, item lookups {}",MEDIA.load(Relaxed),ITEMS.load(Relaxed));
    // Two media items and one that is lost.
    assert_eq!((MEDIA.load(Relaxed),ITEMS.load(Relaxed)),(3,3));
}
""")

    def test_broadcast_host(self):
        delivery = (AUTHORITY / "broadcasts/delivery.rs").read_text()
        filters = (AUTHORITY / "broadcasts/filters.rs").read_text()
        front = (AUTHORITY / "broadcasts/mod.rs").read_text()
        source = (front[:front.index("struct Delivery")] + part(delivery, "impl Results", "impl<A: App>")
                  + part(front, "struct Delivery", "impl Broadcasts")
                  + filters[filters.index("/// `Parcel.writeStringArray`"):]
                  ).replace("pub(super) fn ", "fn ").replace("pub(in super::super) fn ", "pub(super) fn ")
        types = (part(source, "const REGISTER:", "use crate::core::constants::android::intent::ACTION_BATTERY_CHANGED as BATTERY_CHANGED;")
                 + part(source, "struct Filter {", "/// `Parcel.writeStringArray`"))
        owner = (BROADCASTS.replace("fn name(&self,_:u32)->Option<&str>{None}",
                                    'fn name(&self,pid:u32)->Option<&str>{(pid==2).then_some("aux")}')
                 .replace('assert_eq!(p,"main");self.sent.push((c,parcel));Ok(())',
                          'if p=="bad"{return Err(Refusal::Exception(EX_ILLEGAL_STATE,"no process".into()))}'
                          'self.sent.push((c,parcel));Ok(())'))
        names = ("schedule_receiver", "receiver_parcel", "host_of", "deliver_broadcast",
                 "receiver_finished", "advance_broadcasts", "next_receiver")
        methods = counter("\n".join(method(delivery, name) for name in names),
                          "fn host_of(&self, target: &Target) -> Option<String> {", "HOSTS")
        pilot(base() + "static HOSTS:AtomicUsize=AtomicUsize::new(0);\n"
              + "mod broadcasts{use super::*;\n" + types + owner + methods + DELIVERY
              + "\n}\nfn main(){broadcasts::run()}\n")

    def test_app_ops_table(self):
        source = (ANDROID / "facades/app_ops.rs").read_text()
        table = ROOT / "tests/fixtures/quickcore/r1-app-ops.tsv"
        source = source.replace("../../../../tests/fixtures/quickcore/r1-app-ops.tsv", str(table))
        marker = "!line.starts_with('#')"
        self.assertEqual(source.count(marker), 1)
        source = source.replace(marker, "{LINES.fetch_add(1,Relaxed);" + marker + "}")
        rows = [line.split("\t") for line in table.read_text().splitlines() if not line.startswith("#")]
        lines = len(table.read_text().splitlines())
        ops = {int(row[0]): row for row in rows}

        def mode(row):
            switched = ops[int(row[1])]
            return 1 if switched[3] != "-" else int(switched[2])

        expected = ",".join(f"({mode(row)},{str(row[4] == '1').lower()})" for row in rows)
        pilot(METER + "use std::sync::LazyLock;const EX_ILLEGAL_ARGUMENT:i32=-3;#[derive(Debug)]enum Refusal{Exception(i32,String)}\n"
              + "static LINES:AtomicUsize=AtomicUsize::new(0);\n"
              + part(source, "const MODE_ALLOWED:", "pub(super) fn known(")
              + f"\nconst EXPECTED:&[(i32,bool)]=&[{expected}];\nconst TOTAL:usize={lines};" + r"""
fn main(){
    for (code,(wanted,collects)) in EXPECTED.iter().enumerate(){
        assert_eq!(mode(code as i32).unwrap(),*wanted,"{code}");
        assert_eq!(op(code as i32).unwrap().collects,*collects,"{code}");
    }
    let visits=LINES.load(Relaxed);
    for bad in [-1,EXPECTED.len() as i32,i32::MIN,i32::MAX]{
        assert!(matches!(mode(bad),Err(Refusal::Exception(EX_ILLEGAL_ARGUMENT,s)) if s==format!("Bad operation #{bad}")));
    }
    println!("table lines read {visits} of {TOTAL}");assert_eq!(LINES.load(Relaxed),TOTAL);
}
""")

    def test_op_choices(self):
        choices = unit("authority/grants", "choices")
        transport = unit("authority", "transport")
        # What the transport asks before an app op, whichever helpers it names.
        before = part(transport, "                if let Some(reply) = self.identity_call(call) {",
                      "                let battery_optimization =").split("                }\n", 1)[1]
        methods = "\n".join(method(choices, name) for name in (
            "refresh_choices", "open_all_files", "refresh_all_files", "revocable", "install_packages_allowed")
            + (("app_op_choices",) if "fn app_op_choices" in choices else ()))
        pilot(METER + CHOICES + "impl Owner{\n" + methods
              + "\nfn asked(&mut self,call:&Call)->bool{\n" + before + "\ninstall_packages}\n}\n" + CHOICE_CASES)

    def test_requested_flags(self):
        permissions = (ANDROID / "permissions/mod.rs").read_text()
        methods = "\n".join(method(permissions, name) for name in ("requested",)
                            + (("refresh_requested",) if "fn refresh_requested" in permissions else ()))
        transport = unit("authority", "transport")
        # Exercise the entire update after the store decision. PackageChoices
        # separately runs the enclosing branch for every transaction code.
        call = part(transport, "// A grant can change in the session.",
                    "\n                        }")
        pilot(METER + r"""
use std::collections::{BTreeMap,BTreeSet};
const REQUESTED_GRANTED:i32=2;
struct App{requested:Vec<(String,i32)>,granted:BTreeSet<String>}
struct Permissions{apps:BTreeMap<u32,App>}
impl Permissions{
""" + methods + r"""
}
struct Start{permissions:Permissions,uid:u32}
struct Packages{requested:Vec<(String,i32)>}
struct Owner{start:Start}
impl Owner{fn step(&self,packages:&mut Packages){
""" + call + r"""
}}
fn main(){
    let requested:Vec<_>=(0..12).map(|i|(format!("permission.{i}"),1)).collect();
    let apps=[(7,App{requested,granted:BTreeSet::from(["permission.3".to_owned()])})].into();
    let mut o=Owner{start:Start{permissions:Permissions{apps},uid:7}};
    let mut p=Packages{requested:vec![("old".into(),9)]};
    o.step(&mut p);assert_eq!(p.requested,o.start.permissions.requested(7));
    assert_eq!((p.requested.len(),p.requested[3].1,p.requested[4].1),(12,3,1));
    let app=o.start.permissions.apps.get_mut(&7).unwrap();
    app.granted.insert("permission.4".into());app.granted.remove("permission.3");
    let (_,cost)=measured(||o.step(&mut p));
    assert_eq!(p.requested,o.start.permissions.requested(7));
    assert_eq!((p.requested[3].1,p.requested[4].1),(1,3));
    // The same length with another name is not the same list.
    o.start.permissions.apps.get_mut(&7).unwrap().requested[5].0="permission.x".into();
    o.step(&mut p);assert_eq!(p.requested,o.start.permissions.requested(7));
    o.start.uid=8;o.step(&mut p);assert!(p.requested.is_empty());
    println!("allocations of a repeated call {cost:?}");assert_eq!(cost.0,0);
}
""")

    def test_sender_extras(self):
        source = unit("authority", "senders")
        body = source[source.index("pub(crate) const FIRST_SENDER_NODE"):source.index("impl Senders {")]
        body += "impl Senders {" + method(source, "get") + "}"
        body = body.replace("pub(super)", "pub(crate)").replace("crate::android::binder::bundle::", "")
        pilot("use crate::core::constants::android::version::UPSIDE_DOWN_CAKE;\n" + FRESH_COUNTER + body + SENDERS)

    def test_controller_frame(self):
        media_session("media_session", r"""
pub(super) fn run(){
    let app=Recorder::default();app.sent.borrow_mut().reserve(16);
    let mut s=Session::default();
    let (_,idle)=measured(||s.tell(&app,ON_EVENT,&[9;600]));
    let mut cost=|handles:Vec<u32>|{
        s.controllers=handles;app.sent.borrow_mut().clear();
        let (_,(fresh,grown))=measured(||s.tell(&app,ON_EVENT,&[9;600]));
        fresh+grown
    };
    let (one,five)=(cost(vec![7]),cost(vec![7,8,9,10,11]));
    let mut expected=Writer::default();
    expected.interface(CONTROLLER_CALLBACK).bytes.extend_from_slice(&[9;600]);
    let sent=app.sent.take();
    assert_eq!(sent.iter().map(|x|x.0).collect::<Vec<_>>(),[7,8,9,10,11]);
    assert!(sent.iter().all(|x|x.1==ON_EVENT&&x.2==expected.bytes));
    println!("allocations idle {idle:?}, one controller {one}, five {five}");
    assert_eq!(idle,(0,0));
    // Each parcel owns its bytes. The frame itself is composed once.
    assert_eq!(five-one,4);
}
""")

    def test_own_permission(self):
        """`Start::holds` is the one answer to whether the app holds a permission."""
        pattern = re.compile(r"\.check\(Some\([^)]*\), uid, 0, uid\)\)?\s*\.is_ok_and\(")
        found = sorted(str(path.relative_to(AUTHORITY)) for path in AUTHORITY.rglob("*.rs")
                       for _ in pattern.finditer(path.read_text()))
        # The neighbours ask it of a borrowed `Permissions`, without a `Start`.
        self.assertEqual(found, ["neighbors/mod.rs", "opening.rs"])
        opening = unit("authority", "opening")
        pilot(r"""
mod android{pub mod permissions{pub const PERMISSION_GRANTED:i32=0;}}
struct Permissions;
impl Permissions{fn check(&self,name:Option<&str>,uid:u32,device:i32,caller:u32)->Result<i32,()>{
    assert_eq!((device,uid),(0,caller));
    match name.unwrap(){"held"=>Ok(0),"denied"=>Ok(-1),_=>Err(())}
}}
struct Start{permissions:Permissions}
impl Start{
""" + method(opening, "holds") + r"""
}
fn main(){let s=Start{permissions:Permissions};
    assert_eq!(["held","denied","unknown"].map(|name|s.holds(name,7)),[true,false,false]);}
""")


SHARED = METER + r"""
use std::{io,fs::File,sync::Arc,path::Path,cell::RefCell};
static MEDIA:AtomicUsize=AtomicUsize::new(0);static ITEMS:AtomicUsize=AtomicUsize::new(0);
const MAX_FILES:usize=8;const MAX_BYTES:u64=100;
mod documents{pub const AUTHORITY:&str="docs";}
mod media{pub const AUTHORITY:&str="media";}
#[derive(Debug)]struct Refused;
struct Media;
impl Media{
    fn item(&self,uri:&str)->Result<String,Refused>{
        ITEMS.fetch_add(1,Relaxed);
        let id=uri.strip_prefix("content://media/").ok_or(Refused)?;
        if id=="lost"{Err(Refused)}else{Ok(format!("{id}.png"))}
    }
    fn open(&self,uri:&str,mode:&str)->Result<File,Refused>{
        assert_eq!(mode,"r");self.item(uri)?;File::open("one").map_err(|_|Refused)
    }
    fn open_named(&self,uri:&str)->Result<(File,String),Refused>{
        let name=self.item(uri)?;Ok((File::open("one").map_err(|_|Refused)?,name))
    }
    fn name(&self,uri:&str)->Option<String>{
        uri.starts_with("content://media/").then(||self.item(uri).ok()).flatten()
    }
}
struct Docs;
impl Docs{
    fn shared(&mut self,_:&str)->io::Result<File>{File::open("one")}
    fn name(&mut self,uri:&str)->Option<String>{
        let id=uri.strip_prefix("content://docs/")?;(id!="none").then(||format!("{id}.pdf"))
    }
}
struct Folder{names:RefCell<Vec<String>>}
impl Folder{
    fn create(_:&Path)->io::Result<Self>{Ok(Self{names:RefCell::default()})}
    fn add_buffered(&self,name:&str,f:&File,_:u64,_:&mut Vec<u8>)->io::Result<u64>{
        self.names.borrow_mut().push(name.into());Ok(f.metadata()?.len())
    }
}
struct Owner{documents:Docs}
impl Owner{fn media(&self)->Media{MEDIA.fetch_add(1,Relaxed);Media}}
trait Opened{fn app()->Self;}
impl Opened for Arc<File>{fn app()->Self{Arc::new(File::open("one").unwrap())}}
impl Opened for (Arc<File>,Option<String>){fn app()->Self{(Opened::app(),None)}}
fn app_file<T:Opened>()->T{T::app()}
"""

DELIVERY = r"""
    fn is_main(&self,p:&str)->bool{p=="main"}
    fn receivers_of(&self,_:&Intent,_:&[String],_:&[String])->Result<Vec<(i32,Target)>,Refusal>{
        Ok(TARGETS.with(|t|t.take()))
    }
}
thread_local!{static TARGETS:std::cell::RefCell<Vec<(i32,Target)>>=Default::default();}
fn declared(process:Option<&str>)->Target{Target::Declared(Box::new(ActivityInfo{component:Component{
    item:Name{name:Some("demo.R".into())},process_name:process.map(str::to_owned)}}))}
fn give(targets:Vec<Target>){TARGETS.with(|t|t.replace(targets.into_iter().map(|t|(0,t)).collect()));}
pub fn run(){
    let mut a=owner();
    a.sent.reserve(8);
    let intent=Intent{action:Some("test".into()),categories:vec!["category".into()],
        component:Some(("demo".into(),"demo.Other".into())),..Intent::default()};
    let gone=||Target::Registered{receiver:13,pid:9};
    give(vec![target(11),Target::Registered{receiver:12,pid:2},gone(),declared(None),declared(Some("aux")),declared(Some("bad"))]);
    a.deliver_broadcast(&intent,&[],&[]).unwrap();
    let hosts=HOSTS.swap(0,Relaxed);
    assert_eq!(a.sent.iter().map(|s|s.0).collect::<Vec<_>>(),
        [SCHEDULE_REGISTERED,SCHEDULE_REGISTERED,SCHEDULE_RECEIVER,SCHEDULE_RECEIVER]);
    // A declared receiver gets its own class, and the shared Intent stays as it was.
    let mut own=intent.clone();own.component=Some(("demo".into(),"demo.R".into()));
    let mut w=Writer::default();own.write(&mut w);
    assert!(a.sent[2].1.bytes.windows(w.bytes.len()).any(|b|b==w.bytes));
    assert_eq!(a.sent[2],a.sent[3]);
    let mut w=Writer::default();intent.write(&mut w);
    assert!(a.sent[0].1.bytes.windows(w.bytes.len()).any(|b|b==w.bytes));
    // A process that cannot start refuses a registered receiver, not a declared one.
    a.start.bind.process_name="bad".into();
    give(vec![target(11),target(12)]);
    assert!(a.deliver_broadcast(&intent,&[],&[]).is_err());assert_eq!(a.sent.len(),4);
    a.start.bind.process_name="main".into();
    // The cost per declared receiver does not follow the fields of the Intent.
    let rich=Intent{mime_type:Some("text/plain".into()),identifier:Some("id".into()),
        package:Some("demo".into()),uri:Some((1,"demo:data".into())),..intent.clone()};
    let delivery=|intent|Delivery{intent,results:&Results{code:0,data:None,extras:None},ordered:false,sticky:false,assumed:true};
    let info=declared(None);
    let (_,plain)=measured(||a.receiver_parcel(&info,&delivery(&intent)));
    let (_,full)=measured(||a.receiver_parcel(&info,&delivery(&rich)));
    println!("host lookups {hosts} for 6 targets, declared {plain:?} {full:?}");
    assert_eq!(hosts,6);assert_eq!(plain.0,full.0,"the Intent was copied for one receiver");
}
"""

CHOICES = r"""
use std::{io,collections::BTreeMap,cell::RefCell,rc::Rc};
const ALL_FILES:&str="all";const INSTALL:&str="install";
#[derive(Clone,Copy,PartialEq)]enum Decision{Allow,Deny}
type Decisions=BTreeMap<&'static str,Decision>;
trait Get{fn get(&self,n:&str)->Option<Decision>;}
struct Record(Decisions);
impl Record{fn get(&self,n:&str)->Option<Decision>{self.0.get(n).copied()}}
struct Permissions{install:Option<bool>,all:Option<bool>}
impl Permissions{
    fn apply(&mut self,_:u32,c:&Record)->io::Result<usize>{
        if self.install.is_some(){self.install=Some(c.get(INSTALL)==Some(Decision::Allow));}Ok(0)
    }
    fn install_packages(&self,_:u32)->Option<bool>{self.install}
    fn may_open_all_files(&self,_:u32)->bool{self.all==Some(false)}
    fn open_all_files(&mut self,_:u32){self.all=Some(true)}
}
struct Store{load:Box<dyn Fn()->io::Result<Record>>}
struct UserChoices{store:Option<Store>}
struct Start{permissions:Permissions,uid:u32,user_choices:UserChoices,
    open_storage:Option<Box<dyn FnMut()->io::Result<()>>>}
struct Facades{all:bool}
impl Facades{fn allow_all_files(&mut self){self.all=true}}
struct Owner{start:Start,facades:Option<Facades>}
mod facades{pub const APP_OPS_NODE:u64=1;}
struct Call{node:u64}
"""

CHOICE_CASES = r"""
static LOADS:AtomicUsize=AtomicUsize::new(0);
type Shared=Rc<RefCell<Decisions>>;
// `open`: 0 fails, 1 opens, 2 opens while the user takes the installs away.
fn owner(install:Option<bool>,all:Option<bool>,record:&[(&'static str,Decision)],open:u8,lost:bool)->Owner{
    LOADS.store(0,Relaxed);
    let shared:Shared=Rc::new(RefCell::new(record.iter().copied().collect()));
    let read=shared.clone();
    Owner{facades:Some(Facades{all:false}),start:Start{uid:7,permissions:Permissions{install,all},
        user_choices:UserChoices{store:Some(Store{load:Box::new(move||{
            LOADS.fetch_add(1,Relaxed);
            if lost{return Err(io::ErrorKind::InvalidData.into())}
            Ok(Record(read.borrow().clone()))
        })})},
        open_storage:Some(Box::new(move||{
            if open==2{shared.borrow_mut().insert(INSTALL,Decision::Deny);}
            if open==0{Err(io::ErrorKind::Other.into())}else{Ok(())}
        }))}}
}
fn ask(o:&mut Owner)->(bool,usize){LOADS.store(0,Relaxed);let a=o.asked(&Call{node:1});(a,LOADS.load(Relaxed))}
fn main(){
    use Decision::*;
    // Another node reads nothing.
    let mut o=owner(Some(true),Some(false),&[],1,false);
    assert!(!o.asked(&Call{node:2}));assert_eq!(LOADS.load(Relaxed),0);
    // Neither or only one of the two choices.
    assert_eq!(ask(&mut owner(None,None,&[],1,false)),(false,0));
    assert_eq!(ask(&mut owner(Some(false),None,&[(INSTALL,Allow)],1,false)),(true,1));
    assert_eq!(ask(&mut owner(Some(true),None,&[(INSTALL,Deny)],1,false)),(false,1));
    let mut o=owner(None,Some(false),&[(ALL_FILES,Allow)],1,false);
    assert_eq!(ask(&mut o),(false,1));assert_eq!(o.start.permissions.all,Some(true));
    assert!(o.facades.as_ref().unwrap().all);assert_eq!(ask(&mut o),(false,0));
    // Opening the storage runs outside the authority, so the record is read again.
    let mut o=owner(Some(true),Some(false),&[(ALL_FILES,Allow),(INSTALL,Allow)],2,false);
    assert_eq!(ask(&mut o),(false,2));assert_eq!(o.start.permissions.all,Some(true));
    let mut o=owner(Some(true),Some(false),&[(ALL_FILES,Allow),(INSTALL,Allow)],0,false);
    assert_eq!(ask(&mut o),(true,2));assert!(o.start.open_storage.is_none());
    assert_eq!(o.start.permissions.all,Some(false));
    // An unreadable record keeps the answers and is not read again.
    let mut o=owner(Some(true),Some(false),&[],1,true);
    assert_eq!(ask(&mut o),(true,1));assert!(o.start.user_choices.store.is_none());
    assert_eq!(ask(&mut o),(true,0));
    // Both are declared and nothing opened.
    let (answer,loads)=ask(&mut owner(Some(false),Some(false),&[(INSTALL,Allow)],1,false));
    println!("record reads of one app op {loads}");assert_eq!((answer,loads),(true,1));
}
"""

SENDERS = r"""
use std::io;
const EX_SECURITY:i32=9;const EX_ILLEGAL_ARGUMENT:i32=8;
static COPIES:AtomicUsize=AtomicUsize::new(0);
#[derive(Debug,PartialEq)]enum Refusal{Exception(i32,String)}
fn unanswered(s:&str)->Refusal{Refusal::Exception(6,s.into())}
fn malformed(_:io::Error)->Refusal{Refusal::Exception(7,String::new())}
fn envelope(_: &mut Reader)->io::Result<()>{Ok(())}
fn finish(r:&Reader)->Result<(),Refusal>{if r.words.is_empty(){Ok(())}else{Err(unanswered("tail"))}}
struct Reader<'a>{words:&'a [i32],package:Option<String>}
""" + strict_reader() + r"""
impl Reader<'_>{
    fn i32(&mut self)->io::Result<i32>{
        let (a,b)=self.words.split_first().ok_or(io::ErrorKind::UnexpectedEof)?;self.words=b;Ok(*a)
    }
    fn nullable_string(&mut self)->io::Result<Option<String>>{Ok(self.package.take())}
    fn nullable_local_binder(&mut self)->io::Result<Option<u64>>{Ok(None)}
}
#[derive(PartialEq,Debug)]struct Extras(i32);
impl Clone for Extras{fn clone(&self)->Self{COPIES.fetch_add(1,Relaxed);Self(self.0)}}
#[derive(Clone,Default,PartialEq)]
struct Intent{flags:i32,extended_flags:i32,content_user_hint:i32,extras:Option<Extras>,uri:Option<(i32,())>,
    component:Option<(String,String)>,package:Option<String>}
impl Intent{
    fn read_pending(r:&mut Reader)->io::Result<Self>{
        let n=r.i32()?;Ok(Self{flags:n,extras:Some(Extras(n)),package:Some("p".into()),uri:Some((2,())),..Default::default()})
    }
}
fn main(){
    let mut s=Senders::default();
    let mut run=|w:&[i32]|s.get("",34,&mut Reader{words:w,package:Some(String::new())});
    let first=run(&[1,0,1,1,5,-1,0,0,0]).unwrap();
    let copies=COPIES.swap(0,Relaxed);
    // The same key with other extras is the same sender and keeps the first ones.
    assert_eq!(run(&[1,0,1,1,6,-1,0,0,0]).unwrap(),first);
    assert_eq!(run(&[1,0,1,0,-1,0,0,0]).unwrap(),first.map(|n|n+1));
    assert_eq!((s.live[0].intent.extras.as_ref(),s.live[0].intent.flags,s.live[0].intent.uri),(Some(&Extras(5)),5,Some((2,()))));
    let key=s.live[0].key.intent.as_ref().unwrap();
    assert_eq!((key.extras.as_ref(),key.flags,key.uri),(None,0,Some((0,()))));
    assert!(s.live[1].key.intent.is_none()&&s.live[1].intent==Intent::default());
    // FLAG_UPDATE_CURRENT gives the sender the new extras.
    let mut words=vec![1,0,1,1,8,-1];words.extend([FLAG_UPDATE_CURRENT,0,0]);
    let node=s.get("",34,&mut Reader{words:&words,package:Some(String::new())}).unwrap();
    assert_eq!(node,first);assert_eq!(s.live[0].intent.extras,Some(Extras(8)));
    println!("copies of the extras {copies}");assert_eq!(copies,0);
}
"""
