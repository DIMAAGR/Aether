"""AET-252. Repeated work in the Settings window and in the admin reader."""
import re
import unittest

from .account_choice import part
from .selecao import ROOT, pilot


SETTINGS = ROOT / "interfaces/settings/src"


class Settings(unittest.TestCase):
    def test_queued_readings(self):
        """Activations that wait together cost one reading. The rest keeps its order."""
        source = (SETTINGS / "window/mod.rs").read_text()
        jobs = part(source, "enum Job {", "enum Answer {")
        answers = part(source, "enum Answer {", "enum Content {")
        pilot(r"""
use std::{cell::RefCell,rc::Rc,sync::{Arc,mpsc}};
struct Snapshot; struct ProfileState; struct AccountIdentity; struct Preview;
struct ProfileRequest{package:String,action:u8}
#[derive(Clone,Copy)] struct Decision;
#[derive(Clone,Copy)] enum Loss{Uninstall,ClearData}
struct WindowShape; struct GraphicsEngine;
type Done=Result<(),String>;
#[derive(Default)] struct Cli{log:RefCell<Vec<String>>,later:RefCell<Option<mpsc::Sender<Job>>>}
impl Cli{
    fn note(&self,what:&str)->Done{self.log.borrow_mut().push(what.into());Ok(())}
    fn load(&self)->Result<Snapshot,String>{
        let _=self.note("load");
        // An activation during the reading must be read again.
        if let Some(sender)=self.later.borrow_mut().take(){sender.send(Job::Load).unwrap();}
        Ok(Snapshot)
    }
    fn profile_next(&self,package:&str,_:u8)->Result<ProfileState,()>{let _=self.note(package);Ok(ProfileState)}
    fn decide(&self,_:&str,_:&[String],_:Option<Decision>)->Done{self.note("decide")}
    fn preview(&self,_:Loss,_:&str)->Result<Preview,String>{let _=self.note("preview");Ok(Preview)}
    fn lose(&self,_:Loss,_:&str)->Done{self.note("lose")}
    fn stop(&self,package:&str)->Done{let _=self.note("stop");Err(package.into())}
    fn reset_environment(&self,_:&str)->Done{Ok(())}
    fn remove_account(&self,_:&str,_:&str)->Done{Ok(())}
    fn revoke_account(&self,_:&AccountIdentity,_:&str)->Done{Ok(())}
    fn set_zoom(&self,value:u32)->Done{self.note(&format!("zoom {value}"))}
    fn set_shape(&self,_:WindowShape)->Done{Ok(())}
    fn reset_window(&self,_:&str)->Done{Ok(())}
    fn set_graphics(&self,_:GraphicsEngine)->Done{Ok(())}
    fn set_microg(&self,_:bool)->Done{Ok(())}
}
thread_local!{static SEEN:RefCell<Vec<&'static str>>=const{RefCell::new(Vec::new())};}
fn deliver(answer:Answer){
    let name=match answer{
        Answer::Loaded(_)=>"loaded",Answer::Profile(..)=>"profile",Answer::Preview{..}=>"preview",
        Answer::Revoked(_)=>"revoked",Answer::Refused{..}=>"refused",
    };
    SEEN.with(|seen|seen.borrow_mut().push(name));
}
""" + jobs + answers + part(source, "fn work(", "\nfn deliver(") + r"""
fn ran(jobs:Vec<Job>,again:bool)->(Vec<String>,Vec<&'static str>){
    let (sender,receiver)=mpsc::channel();
    for job in jobs{sender.send(job).unwrap();}
    let cli=Cli::default();
    if again{*cli.later.borrow_mut()=Some(sender);}else{drop(sender);}
    work(&cli,&receiver);
    (cli.log.into_inner(),SEEN.with(|seen|std::mem::take(&mut *seen.borrow_mut())))
}
fn main(){
    let _=Rc::new(());
    assert_eq!(ran(vec![Job::Load],false),(vec!["load".into()],vec!["loaded"]));
    // A change is never overtaken, and a refusal still follows its reading.
    let (log,seen)=ran(vec![Job::SetZoom(125),Job::Load,Job::Stop("a.b".into())],false);
    assert_eq!(log,["zoom 125","load","load","stop","load"]);
    assert_eq!(seen,["loaded","loaded","loaded","refused"]);
    let profile=||Job::Profile(ProfileRequest{package:"p".into(),action:0});
    assert_eq!(ran(vec![Job::Load,profile(),Job::Load],false).0,["load","p","load"]);
    assert_eq!(ran(vec![Job::Load],true).0,["load","load"]);
    let (log,seen)=ran(vec![Job::Load,Job::Load,Job::Load,Job::SetZoom(150),Job::Load,Job::Load],false);
    assert_eq!(log,["load","zoom 150","load","load"],"queued readings are repeated");
    assert_eq!(seen,["loaded","loaded","loaded"]);
}
""")

    def test_categories(self):
        """One classification for each permission, in the display order."""
        source = (SETTINGS / "model/mod.rs").read_text()
        category = part(source, "#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]\npub enum Category {",
                        "    pub fn of(")
        of = part(source, "    pub fn of(", "\n    }\n") + "\n    }\n"
        of = of.replace("-> Self {", "-> Self {\n        crate::CLASSIFIED.fetch_add(1,crate::Relaxed);", 1)
        methods = part(source, "    fn requested(", "    /// `None` when the app does not ask")
        pilot(r"""
use std::{collections::BTreeMap,sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static CLASSIFIED:AtomicUsize=AtomicUsize::new(0);
#[derive(Clone,Copy)] pub enum Decision{Allow}
pub struct App{pub permissions:Result<BTreeMap<String,Option<Decision>>,String>}
""" + category + of + "}\nimpl App {\n" + methods + r"""}
fn app(names:&[&str])->App{
    App{permissions:Ok(names.iter().map(|n|(n.to_string(),None)).collect())}
}
fn main(){
    let names=["android.permission.CAMERA","android.permission.READ_CONTACTS",
        "android.permission.WRITE_CONTACTS","dev.own.PERMISSION","android.permission.ACCESS_FINE_LOCATION"];
    let one=app(&names);
    let expected:Vec<_>=Category::ALL.into_iter().filter(|c|one.requested(*c).next().is_some()).collect();
    assert_eq!(expected,[Category::Location,Category::Contacts,Category::Camera,Category::Other]);
    CLASSIFIED.store(0,Relaxed);
    assert_eq!(one.categories(),expected);
    let cost=CLASSIFIED.load(Relaxed);
    assert!(app(&[]).categories().is_empty());
    let broken=App{permissions:Err("no".into())};
    assert!(broken.categories().is_empty());
    let counts=Category::app_counts(&[one,broken,app(&names[..1])]);
    assert_eq!(counts[Category::Camera as usize],2);
    assert_eq!(counts[Category::Contacts as usize],1);
    assert_eq!(counts.iter().sum::<usize>(),5);
    assert_eq!(cost,names.len(),"classifications for {} permissions",names.len());
}
""")

    def test_zoom_levels(self):
        """The control shows and sends the levels that the product accepts."""
        display = (SETTINGS / "window/display.rs").read_text()
        levels, = re.findall(r"^pub const ZOOM_LEVELS: \[u32; 4\] = (\[.*\]);$",
                             (ROOT / "src/core/app/display.rs").read_text(), re.M)
        written = [re.sub(r"u32\b", "", text) for text in re.findall(r"\[100(?:u32)?, 125, 150, 200\]", display)]
        self.assertEqual(written, [levels])


class Admin(unittest.TestCase):
    def test_safe_path(self):
        """The same files are allowed with one lookup of the workspace."""
        source = (ROOT / "interfaces/admin/src/journal.rs").read_text()
        safe = part(source, "pub fn safe(", "\npub fn read(")
        safe = safe.replace("std::env::current_dir()", "current_dir()")
        pilot(r"""
use std::{fs,io,path::{Path,PathBuf},sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
static LOST:AtomicUsize=AtomicUsize::new(0);
fn current_dir()->io::Result<PathBuf>{
    LOOKUPS.fetch_add(1,Relaxed);
    if LOST.load(Relaxed)!=0{return Err(io::ErrorKind::NotFound.into());}
    std::env::current_dir()
}
""" + safe + r"""
fn main(){
    for dir in ["target/differential","tasks","tests-other","tests"]{fs::create_dir_all(dir).unwrap();}
    for file in ["target/differential/a","tasks/b","tests/c","tests-other/d","e"]{fs::write(file,"x").unwrap();}
    std::os::unix::fs::symlink("../e","tests/link").unwrap();
    std::os::unix::fs::symlink("../tests/c","tasks/inside").unwrap();
    for (file,allowed) in [("target/differential/a",true),("tasks/b",true),("tests/c",true),
        ("tasks/inside",true),("tests/link",false),("tests-other/d",false),("e",false),
        ("tests",false),("missing",false),("tests/../e",false)]{
        assert_eq!(safe(Path::new(file)),allowed,"{file}");
    }
    LOOKUPS.store(0,Relaxed);
    assert!(safe(Path::new("tests/c")));
    let cost=LOOKUPS.load(Relaxed);
    LOST.store(1,Relaxed);
    assert!(!safe(Path::new("tests/c")));
    assert_eq!(cost,1,"lookups of the workspace");
}
""")
