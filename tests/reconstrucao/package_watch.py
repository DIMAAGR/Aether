"""AET-247. At each publication boundary, only signal registered descriptors."""
import unittest

from .allocations import LIVE_COUNTER
from .container_source import container_source
from .selecao import ROOT, function, pilot


def run(case):
    root = ROOT / "src/core/app/activity/visual"
    source = container_source("location", "inventory").replace("pub fn container_states", "pub(super) fn container_states")
    peers = (root / "neighbors/mod.rs").read_text()
    methods = "\n".join(function(source, n) for n in (
        "folder", "candidate_name", "candidates", "candidate_directory",
        "candidate_metadata", "installed_now", "container_states"
    ) if f"fn {n}" in source)
    watch = peers[peers.index("struct Watch {"):peers.index("fn unavailable(")]
    watch += (root / "neighbors/changes.rs").read_text().split("use super::*;", 1)[1].replace("pub(super) ", "")
    notify = peers[peers.index("    fn changed_packages("):peers.index("    fn packages_signal(")]
    pilot(r'''
use std::{cell::{Cell,RefCell},collections::BTreeMap,fs::{self,File},io::{self, ErrorKind},
          os::unix::fs::MetadataExt,path::{Path,PathBuf},os::fd::{AsRawFd,RawFd}};
thread_local!{
    static METRICS: Cell<[usize;4]> = Cell::new([0;4]);
    static OPENS: Cell<usize> = Cell::new(0);
    static ORDERED: Cell<bool> = Cell::new(false);
    static REVERSE: Cell<bool> = Cell::new(false);
    static RACE: Cell<bool> = Cell::new(false);
    static READY: Cell<bool> = Cell::new(false);
    static FAIL: Cell<u64> = Cell::new(0);
    static LIVE: RefCell<Vec<(RawFd,u64)>> = RefCell::new(vec![]);
}
fn count(i:usize){let mut m=METRICS.get();m[i]+=1; METRICS.set(m)}
fn ino(path:&str)->u64{fs::metadata(path).unwrap().ino()}
fn tracked(n:u64)->bool{LIVE.with_borrow(|v|v.iter().any(|&(fd,id)| id==n && valid(fd,n)))}
fn valid(fd:RawFd,n:u64)->bool{
    // SAFETY: fstat through a fresh /dev/fd open would create another FD.
    // The probe below only checks whether the descriptor is still open.
    unsafe extern "C" {fn fcntl(fd:i32,cmd:i32,...)->i32;}
    n!=0 && unsafe{fcntl(fd,1)}>=0
}
fn signal(parent:&str){if tracked(ino(parent)){READY.set(true)}}
struct DirectoryChanges;
impl DirectoryChanges{
    fn new()->io::Result<Self>{Ok(Self)}
    fn next(&self)->Option<i32>{READY.replace(false).then_some(1)}
    fn follow(&self,f:&File)->io::Result<()>{
        let n=f.metadata()?.ino();
        if FAIL.get()==n{return Err(io::Error::from_raw_os_error(24))}
        LIVE.with_borrow_mut(|v|v.push((f.as_raw_fd(),n)));
        count(3);Ok(())
    }
}
fn home()->io::Result<()>{Ok(())}
fn root(_: &(),create:bool)->io::Result<File>{assert!(!create);count(0);File::open("apps")}
fn package_name(n:&str)->bool{n.starts_with("com.")}
fn publish(n:&str,text:&str){
    let dir=format!("apps/{n}.aet");
    if !Path::new(&dir).exists(){fs::create_dir(&dir).unwrap();signal("apps")}
    fs::write(format!("{dir}/receipt"),text).unwrap();signal(&dir)
}
mod files{
    use super::*;
    pub fn entries(_: &File)->io::Result<Vec<(Vec<u8>,bool)>>{
        count(1);
        let mut entries=vec![];
        for e in fs::read_dir("apps")?{let e=e?;entries.push((e.file_name().into_encoded_bytes(),e.file_type()?.is_dir()))}
        if ORDERED.get() {
            entries.sort_unstable();
            if REVERSE.get() { entries.reverse(); }
        }
        if RACE.get(){publish("com.b","new")}
        Ok(entries)
    }
    pub fn open_directory(_: &File,name:&[u8])->io::Result<File>{
        OPENS.set(OPENS.get()+1);
        File::open(Path::new("apps").join(std::str::from_utf8(name).unwrap()))
    }
}
fn locate(parent:&File,name:&str)->io::Result<File>{
    if name=="com.denied" {return Err(ErrorKind::PermissionDenied.into())}
    if name=="com.badindex" {return Err(ErrorKind::InvalidData.into())}
    match files::open_directory(parent,format!("{name}.aet").as_bytes()){
        Err(e) if e.kind()==ErrorKind::NotFound=>File::open(format!("moved/{name}")),
        other=>other,
    }
}
struct Manifest{sha256:String,parts:Vec<(String,String)>}
impl Manifest{fn splits(&self)->&[(String,String)]{&self.parts}}
fn receipt(dir:&File,name:&str)->io::Result<Manifest>{
    count(2);
    let dir_name=if name=="com.m" {format!("moved/{name}")} else {format!("apps/{name}.aet")};
    assert_eq!(ino(&dir_name),dir.metadata()?.ino());
    let text=fs::read_to_string(format!("{dir_name}/receipt"))?;
    if RACE.get()&&name=="com.a"{RACE.set(false); publish("com.a","after")}
    if text=="denied"{return Err(ErrorKind::PermissionDenied.into())}
    if text=="invalid"{return Err(ErrorKind::InvalidData.into())}
    Ok(Manifest{sha256:"base".into(),parts:vec![("config".into(),text)]})
}
fn set_digest<'a>(base:&str,parts:impl IntoIterator<Item=(&'a str,&'a str)>)->String {
    format!("{base}{:?}",parts.into_iter().collect::<Vec<_>>())
}
#[derive(Debug,PartialEq)] enum Installation{Container,Incomplete}
mod container{
    use super::*;
''' + methods + r'''
}
#[derive(Debug,PartialEq,Eq)] enum Change{Added,Removed,Updated}
#[derive(Debug)] struct ChangedPackage{package:String,uid:u32,change:Change}
struct App{uid:u32}
impl App{fn package(&self)->&str{"com.own"}}
#[derive(Default)]struct State{listed:Option<()>,libraries:BTreeMap<(String,String),()>,known:BTreeMap<String,Option<App>>}
struct Shared{own:App,state:RefCell<State>}
impl Shared{
    fn own(&self)->io::Result<Box<App>>{Ok(Box::new(App{uid:0}))}
    fn state(&self)->std::cell::RefMut<'_,State>{self.state.borrow_mut()}
    fn sees(&self,_:&App,other:&App)->io::Result<bool>{Ok(other.uid!=5)}
}
''' + watch + r'''
mod android{pub mod web{pub mod provider{pub const PACKAGE:&str="com.google.android.webview";}}}
struct Peers{watch:Option<Watch>,shared:Shared,web_trusted:Option<()>}
impl Peers{
    fn visible(&self,name:&str)->io::Result<Option<App>>{Ok((name!="com.private").then_some(App{uid:8}))}
''' + notify + r'''
}
fn main()->io::Result<()>{
    fs::create_dir("apps")?;
    let mut p=Peers{web_trusted:None,watch:None,shared:Shared{own:App{uid:0},state:RefCell::default()}};
    publish("com.a","before");
''' + case + r'''
    assert!(p.changed_packages(None)?.is_empty());
    assert!(p.watch.is_none());
    LIVE.with_borrow(|v|assert!(v.iter().all(|&(fd,n)| !valid(fd,n))));
    Ok(())
}''')


class PackageWatch(unittest.TestCase):
    def test_candidate_memory(self):
        source = container_source("inventory")
        methods = "\n".join(function(source, n) for n in ("candidate_name", "candidates"))
        pilot(LIVE_COUNTER + methods + r'''
fn package_name(s: &str) -> bool { s.starts_with("com.") }
fn main() {
    let mut peaks = [0; 2];
    for indices in [false, true] {
        let mut entries = Vec::new();
        for i in (0..512).rev() {
            entries.push((format!("com.app{i:03}.aet").into_bytes(), true));
            if indices { entries.push((format!("com.app{i:03}.place").into_bytes(), false)); }
        }
        entries.push((b"bad.aet".to_vec(), true));
        entries.push((b"com.\xff.aet".to_vec(), true));
        entries.push((b"com.wrong.place".to_vec(), true));
        let start = LIVE.load(Relaxed);
        PEAK.store(start, Relaxed);
        let selected = candidates(entries);
        let extra = PEAK.load(Relaxed) - start;
        assert_eq!(selected.len(), 512);
        println!("indices={indices} extra={extra}");
        peaks[indices as usize] = extra;
    }
    assert_eq!(peaks, [0, 0]);
}
''')

    def test_single_resolution(self):
        run(r'''
    for name in ["com.b", "com.a"] {
        fs::write(format!("apps/{name}.place"),"index")?;
        publish(name,"ok");
    }
    fs::write("apps/com.m.place","index")?;
    fs::create_dir_all("moved/com.m")?;
    fs::write("moved/com.m/receipt","invalid")?;
    fs::write("apps/com.badindex.place","bad")?;
    ORDERED.set(true);
    for reverse in [false,true] {
        REVERSE.set(reverse);
        METRICS.set([0;4]);
        OPENS.set(0);
        let states=container::container_states()?;
        assert_eq!(states.iter().map(|(n,_)|n.as_str()).collect::<Vec<_>>(),
                   ["com.a","com.b","com.m"]);
        assert_eq!(states[2].1,Installation::Incomplete);
        assert_eq!(METRICS.get()[2],3);
        println!("reverse={reverse} directory probes {}",OPENS.get());
        assert_eq!(OPENS.get(),3);
    }
    OPENS.set(0);
    assert!(p.changed_packages(Some(&[]))?.is_empty());
    assert_eq!(OPENS.get(),3);
    assert_eq!(p.watch.as_ref().unwrap().apps.len(),2);
''')

    def test_moved_errors(self):
        run(r'''
    fs::write("apps/com.m.place","index")?;
    fs::create_dir_all("moved/com.m")?;
    fs::write("moved/com.m/receipt","denied")?;
    assert!(matches!(container::container_states(),Err(e) if e.kind()==ErrorKind::PermissionDenied));
    assert_eq!(p.changed_packages(Some(&[])).unwrap_err().kind(),ErrorKind::PermissionDenied);
    fs::write("moved/com.m/receipt","fixed")?;
    assert_eq!(container::container_states()?.len(),2);
    fs::write("apps/com.denied.place","index")?;
    assert!(matches!(container::container_states(),Err(e) if e.kind()==ErrorKind::PermissionDenied));
    fs::remove_file("apps/com.denied.place")?;
    assert!(p.changed_packages(Some(&[]))?.is_empty());
    assert_eq!(p.watch.as_ref().unwrap().apps.len(),2);
''')

    def test_first_snapshot(self):
        run(r'''
    RACE.set(true);
    assert!(p.changed_packages(Some(&[]))?.is_empty());
    let delta=p.changed_packages(Some(&[]))?;
    assert_eq!(delta.len(),2);
    assert_eq!((&*delta[0].package,&delta[0].change),("com.a",&Change::Updated));
    assert_eq!((&*delta[1].package,&delta[1].change),("com.b",&Change::Added));
    METRICS.set([0;4]);
    assert!(p.changed_packages(Some(&[]))?.is_empty());
    assert_eq!(METRICS.get(),[0;4]);
''')

    def test_receipts(self):
        run(r'''
    for n in ["com.a","com.m","com.absent","invalid"]{fs::write(format!("apps/{n}.place"),"index")?}
    fs::create_dir_all("moved/com.m")?;fs::write("moved/com.m/receipt","moved")?;
    publish("com.c","invalid");
    fs::create_dir("apps/com.d.aet")?;
    assert!(p.changed_packages(Some(&[]))?.is_empty());
    assert_eq!(p.watch.as_ref().unwrap().apps.len(),2);
    let work=METRICS.get();println!("roots entries receipts subscriptions {work:?}");
    let states=container::container_states()?;
    assert_eq!(states.len(),4);
    assert_eq!(states[1].1,Installation::Incomplete);
    assert_eq!(states[2].1,Installation::Incomplete);
    fs::rename("apps","elsewhere")?;
    assert!(container::container_states()?.is_empty());
    assert_eq!(work,[1,1,4,5]);
''')

    def test_late_and_retry(self):
        run(r'''
    fs::create_dir("apps/com.b.aet")?;
    p.changed_packages(Some(&[]))?;
    publish("com.b","first");
    let n=ino("apps/com.b.aet");
    FAIL.set(n);
    assert!(p.changed_packages(Some(&[])).is_err());
    assert_eq!(p.watch.as_ref().unwrap().apps.len(),1);
    assert!(tracked(n));
    FAIL.set(0);
    let delta=p.changed_packages(Some(&[]))?;
    assert_eq!(delta.len(),1);
    assert_eq!(delta[0].change,Change::Added);
    publish("com.a","denied");
    assert_eq!(p.changed_packages(Some(&[])).unwrap_err().kind(),ErrorKind::PermissionDenied);
    assert_eq!(p.watch.as_ref().unwrap().apps.len(),2);
    publish("com.a","before");
    assert!(p.changed_packages(Some(&[]))?.is_empty());
''')

    def test_staged_failure(self):
        run(r'''
    fs::create_dir("stage")?;
    let staged=[PathBuf::from("stage"),PathBuf::from("stage")];
    publish("com.gone","a");
    p.changed_packages(Some(&[]))?;
    p.shared.state().known.insert("com.gone".into(),Some(App{uid:19}));
    fs::remove_dir_all("apps/com.gone.aet")?;
    for n in ["com.own","com.private","com.a"]{publish(n,"updated")}
    FAIL.set(ino("stage"));
    assert!(p.changed_packages(Some(&staged)).is_err());
    FAIL.set(0);
    let delta=p.changed_packages(Some(&staged))?;
    assert_eq!(p.watch.as_ref().unwrap().staged.len(),1);
    assert_eq!(delta.len(),2);
    assert_eq!((&*delta[0].package,&delta[0].change),("com.a",&Change::Updated));
    assert_eq!((&*delta[1].package,&delta[1].change,delta[1].uid),("com.gone",&Change::Removed,19));
    assert!(p.changed_packages(Some(&[]))?.is_empty());
    assert!(!tracked(ino("stage")));
''')
