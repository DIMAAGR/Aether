"""AET-241. The collector's real path policy, with a private Darwin workspace."""
import sys
import unittest

from .selecao import ROOT, pilot
from .studio_watch import STUDIO, native


SOURCE = ROOT / "interfaces/studio/src/collect"


def section(text, begin, end):
    start = text.index(begin)
    return text[start:text.index(end, start)]


def exercise(check):
    src = (SOURCE / "mod.rs").read_text()
    feeds = (SOURCE / "feeds.rs").read_text()
    session = (SOURCE / "session.rs").read_text()
    pump = STUDIO.read_text()
    journal = (ROOT / "interfaces/admin/src/journal.rs").read_text()
    plan = section(src, "const RECENT:", "impl Collector")
    if "const FOCUS_FILES:" not in plan:
        admin = ROOT / "interfaces/admin/src"
        sessions = admin / "sessions/mod.rs"
        plan += section(sessions.read_text(), "pub(crate) const BROKER_LOGS:", "\n")
        plan += section((admin / "services.rs").read_text(), "pub const FOCUS_FILES:", "\n];") + "\n];"
    methods = section(src, "    fn logs(", "    /// Bench logs")
    methods += session[session.index("    /// Both the reader"):session.rindex("\n}")]
    # The old path vector reports no omissions and has no recovery timer.
    get = "c.watched(w)"
    timer = "fn watch_timer(period:Option<Duration>,_:bool)->(Option<Duration>,bool){(period,true)}"
    if "pub fn watched(&self, want: &Want) -> Vec<PathBuf>" in methods:
        get = "(c.watched(w),false)"
    if "fn watch_timer(" in pump:
        timer = section(pump, "fn watch_timer(", "\n}") + "\n}"
    return r"""
mod exercise {
use super::*;
use std::{collections::HashSet,path::Path,sync::Arc};
const ROOT:&str="target/differential";
const TASKS:&str="target/dashboard/tasks.jsonl";
mod journal {
""" + section(journal, "pub fn id(", "pub fn safe(") + r"""
}
mod bench {pub const STORE:&str="target/dashboard/store";}
mod sessions {pub fn opening()->Vec<std::path::PathBuf>{vec![]}}
#[derive(Default)]
struct Sessions {items:Vec<Session>, runs:Vec<()>}
impl Sessions {
    fn live(&self)->impl Iterator<Item=&Session>{self.items.iter().filter(|s|s.is_live())}
}
#[derive(Default)]
pub struct Session {id:String,path:PathBuf,package:String,live:bool}
impl Session {fn is_live(&self)->bool{self.live}}
#[derive(Default)]
struct Run {name:String,exit:Option<i32>,clock:Option<()>}
impl Run {fn path(&self)->PathBuf{Path::new(ROOT).join(&self.name)}}
#[derive(Default)]
struct Agents {items:Vec<usize>,cost:usize}
impl Agents {
    fn refresh(&mut self)->bool{self.cost+=1;self.items=vec![self.cost];true}
}
#[derive(Default)]
struct Collector {
    sessions:Sessions,run:Run,names:Vec<String>,agents:Agents,focus:(Option<()>,Arc<Session>)
}
type Change=Box<dyn FnOnce(&mut Data)>;
#[derive(Default)]
struct Data {logs:Arc<Vec<usize>>,agents:Vec<usize>}
mod records {
    pub fn collect(_:&[&super::Session],_:&[&str],items:&[usize])->Vec<usize>{items.to_vec()}
}
#[derive(Clone,Copy,PartialEq)]
""" + section(feeds, "pub enum Page", "impl Page {") + "impl Page {\n" + section(
        feeds, "    fn feeds(self)", "\n}") + "\n}\n#[derive(Clone,Copy,PartialEq)]\n" + section(
        feeds, "pub enum Feed", "    pub fn name(self)") + "\n}\n#[derive(Default)]\n" + section(
        feeds, "pub enum Scope", "impl Scope") + feeds[
        feeds.index("pub struct Want"):] + section(
        session, "pub fn default<'a>", "impl Collector {") + plan + timer + r"""
impl Collector {
    fn measuring(&self)->Option<PathBuf>{None}
    fn first(&self,_:Feed,_:&Want)->bool{true}
""" + methods + section(src, "    pub fn period(", "\n}") + r"""
    fn step(&mut self,feed:Feed,want:&Want,beat:bool)->Option<Change>{
        match feed {
""" + section(src, "            Feed::Agents => {", "            Feed::History =>") + section(
        src, "            Feed::Logs =>", "\n") + r"""
            _=>None,
        }
    }
}
fn plan(c:&Collector,w:&Want)->(Vec<PathBuf>,bool){""" + get + r"""}
fn want(page:Page,scope:Scope)->Want{
    Want{page,scope,session:None,batch:None,threads:vec![],github:false,epoch:0,turn:0,held:vec![]}
}
fn item(name:&str,live:bool)->Session{
    let path=Path::new(ROOT).join(name);
    fs::create_dir_all(&path).unwrap();
    for file in ["activation.jsonl","authority.stderr","preview.stdout","late.stdout","managed.stdout"] {
        fs::write(path.join(file),"original").unwrap();
    }
    Session{id:"id".into(),path,live,package:"app".into()}
}
fn exact(path:&Path)->Want{want(Logs,Scope::Exact{id:"id".into(),path:path.into()})}
pub fn run()->io::Result<()> {
    fs::create_dir("fixture")?;
    std::env::set_current_dir("fixture")?;
    let mut c=Collector::default();
""" + check + "\nOk(())\n}\n}\nexercise::run()?;\n"


def logical(check):
    pilot(r"""
use std::{fs,io,path::PathBuf,time::Duration};
fn main()->io::Result<()>{
""" + exercise(check) + "\nOk(())\n}")


darwin = unittest.skipUnless(sys.platform == "darwin", "Darwin kqueue")


class CollectorPaths(unittest.TestCase):
    def test_scope(self):
        logical(r"""
    let a=item("activity-a",true);
    let b=item("activity-b",false);
    let private=item("activity-secret",true);
    let (p,q)=(a.path.clone(),b.path.clone());
    fs::write(q.join("bad name.stdout"),"")?;
    std::os::unix::fs::symlink(private.path.join("late.stdout"),q.join("alias.stderr"))?;
    c.sessions.items=vec![a,b];
    let (paths,incomplete)=plan(&c,&exact(&q));
    assert!(!incomplete);
    assert!(paths.contains(&q.join("late.stdout")));
    assert!(paths.contains(&p.join("activation.jsonl")));
    assert!(!paths.contains(&p.join("managed.stdout")));
    assert!(!paths.contains(&q.join("bad name.stdout")));
    assert!(!paths.contains(&q.join("alias.stderr")));
    assert!(!paths.iter().any(|f|f.starts_with(&private.path)));
    assert!(!plan(&c,&exact(&private.path)).0.iter().any(|f|f.starts_with(&private.path)));
    for scope in [Scope::Any,Scope::Session("id".into())] {
        let files=plan(&c,&want(Logs,scope)).0;
        assert!(files.contains(&p.join("late.stdout"))&&files.contains(&q.join("late.stdout")));
    }
    let files=plan(&c,&want(Logs,Scope::Batch("../escape".into()))).0;
    assert!(!files.iter().any(|f|f.ends_with("late.stdout")||f.ends_with("escape/events.jsonl")));
    let mut w=want(Qgk,Scope::Any);
    w.session=Some(SessionChoice::from_session(&c.sessions.items[1]));
    let files=plan(&c,&w).0;
    assert!(files.contains(&q.join("authority.stderr")));
    assert!(!files.contains(&q.join("late.stdout")));
    w.session=Some(SessionChoice::Unavailable);
    assert!(!plan(&c,&w).0.iter().any(|f|f.starts_with(&q)));
""")

    @darwin
    def test_late_append(self):
        native(exercise(r"""
    let s=item("activity-ended",false);
    let w=exact(&s.path);
    let p=s.path.join("late.stdout");
    let j=s.path.join("activation.jsonl");
    c.sessions.items.push(s);
    let baseline=descriptors();
    for file in [p,j] {
        let (paths,incomplete)=plan(&c,&w);
        assert!(!incomplete);
        let (tx,rx)=mpsc::channel();
        let watch=Watch::new(&paths,move||{let _=tx.send(());})?;
        for _ in 0..3 {assert!(watch.covers(&plan(&c,&w).0));}
        assert_eq!(rx.recv_timeout(Duration::from_millis(250)),Err(mpsc::RecvTimeoutError::Timeout));
        fs::OpenOptions::new().append(true).open(&file)?.write_all(b"more")?;
        assert_eq!(rx.recv_timeout(TIMEOUT),Ok(()),"missed {file:?}");
        drop(watch);
        settled(&baseline);
    }
"""))

    @darwin
    def test_missing_root(self):
        native(exercise(r"""
    fs::create_dir("tasks")?;
    let w=want(Logs,Scope::Any);
    let before=descriptors();
    for dir in ["target",ROOT] {
        let paths=plan(&c,&w).0;
        assert!(paths.contains(&PathBuf::from("tasks")));
        let (tx,rx)=mpsc::channel();
        let watch=Watch::new(&paths,move||{let _=tx.send(());})?;
        assert!(!Path::new(dir).exists());
        fs::create_dir(dir)?;
        assert_eq!(rx.recv_timeout(TIMEOUT),Ok(()),"missed {dir}");
        drop(watch);
        settled(&before);
    }
    let paths=plan(&c,&w).0;
    assert!(paths.contains(&PathBuf::from(ROOT)));
    assert!(!paths.contains(&PathBuf::from(".")));
"""))

    @darwin
    def test_replacement(self):
        native(exercise(r"""
    let s=item("activity-old",false);
    let w=exact(&s.path);
    let dir=s.path.clone();
    c.sessions.items.push(s);
    let before=descriptors();
    let paths=plan(&c,&w).0;
    let (tx,rx)=mpsc::channel();
    let watch=Watch::new(&paths,move||{let _=tx.send(());})?;
    assert!(watch.covers(&paths));
    fs::rename(&dir,"retired")?;
    c.sessions.items[0]=item("activity-old",false);
    assert_eq!(rx.recv_timeout(TIMEOUT),Ok(()));
    let next=plan(&c,&w).0;
    assert_eq!(paths,next);
    assert!(!watch.covers(&next));
    drop(watch);
    settled(&before);
    let (tx,rx)=mpsc::channel();
    let watch=Watch::new(&next,move||{let _=tx.send(());})?;
    fs::OpenOptions::new().append(true).open(dir.join("late.stdout"))?.write_all(b"new")?;
    assert_eq!(rx.recv_timeout(TIMEOUT),Ok(()));
    drop(watch);
    settled(&before);
"""))

    @darwin
    def test_budget(self):
        native(exercise(r"""
    let live=item("activity-live",true);
    fs::create_dir(Path::new(ROOT).join("suites"))?;
    let priority=live.path.join("activation.jsonl");
    let target=item("activity-ended",false);
    let dir=target.path.clone();
    let w=exact(&dir);
    c.sessions.items=vec![live,target];
    let extra:Vec<_>=(0..130).map(|n|dir.join(format!("worker{n}.stderr"))).collect();
    for p in &extra {File::create(p)?;}
    let (paths,partial)=plan(&c,&w);
    assert!(partial,"overflow reported as complete");
    assert_eq!(paths.len(),96);
    assert!(paths.contains(&priority)&&paths.contains(&dir.join("activation.jsonl")));
    assert_eq!(paths.iter().collect::<HashSet<_>>().len(),96);
    assert_eq!(watch_timer(None,partial),(Some(Duration::from_secs(5)),false));
    let fast=Some(Duration::from_secs(1));
    assert_eq!(watch_timer(fast,partial),(fast,false));
    let mut limit=libc::rlimit{rlim_cur:0,rlim_max:0};
    // A writable, initialized record. No changes to any process limit.
    assert_eq!(unsafe{libc::getrlimit(libc::RLIMIT_NOFILE,&mut limit)},0);
    let count=||(0..256).filter(|fd|unsafe{libc::fcntl(*fd,libc::F_GETFD)}>=0).count();
    let before=count();
    let (tx,rx)=mpsc::channel();
    let first=Watch::new(&paths,move||{let _=tx.send(());})?;
    for _ in 0..3 {
        let next=plan(&c,&w);
        assert_eq!(next,(paths.clone(),true));
        assert!(first.covers(&next.0));
    }
    assert_eq!(rx.recv_timeout(Duration::from_millis(250)),Err(mpsc::RecvTimeoutError::Timeout));
    let second=Watch::new(&paths,||{})?;
    let peak=count();
    println!("soft={} initial={before} watched={} overlap={peak}",limit.rlim_cur,first.files());
    assert_eq!(peak-before,2*(first.files()+1));
    assert_eq!(peak-before,194);
    drop((first,second));
    let until=Instant::now()+TIMEOUT;
    while count()!=before {assert!(Instant::now()<until);std::thread::sleep(Duration::from_millis(5));}
    for p in extra {fs::remove_file(p)?;}
    c.sessions.items.remove(0);
    let (_,partial)=plan(&c,&w);
    assert!(!partial);
    assert_eq!(watch_timer(c.period(&w),partial),(None,true));
"""))
        pump = STUDIO.read_text().split("async fn pump(", 1)[1]
        self.assertIn("watch_timer(period, incomplete)", pump)
        self.assertIn("beat = timed &&", pump)
        self.assertIn("!w.covers(&paths)", pump)

    def test_refresh_cost(self):
        logical(r"""
    for (scope,beat,expected) in [
        (Scope::Any,false,1),(Scope::Any,true,1),
        (Scope::Session("id".into()),false,1),(Scope::Batch("other".into()),true,0)
    ] {
        c.agents=Agents::default();
        let w=want(Logs,scope);
        let mut d=Data::default();
        for feed in w.feeds().into_iter().filter(|f|!beat||f.beats()){
            if let Some(change)=c.step(feed,&w,beat){change(&mut d);}
        }
        println!("beat={beat} refreshes={}",c.agents.cost);
        assert_eq!(c.agents.cost,expected);
        if matches!(w.scope,Scope::Any){assert_eq!(*d.logs,[1]);assert_eq!(d.agents,[1]);}
        else {assert!(d.logs.is_empty());}
    }
""")
