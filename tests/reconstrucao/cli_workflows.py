"""CLI decisions under synthetic process, catalog and terminal boundaries."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot

CLI = ROOT / "src/interfaces/cli"


class CliWorkflows(unittest.TestCase):
    def test_catalog(self):
        source = (CLI / "apps.rs").read_text()
        methods = "\n".join(function(source, f) for f in ("state", "supersede", "run"))
        pilot(CATALOG + methods + "\n}\n")

    def test_bench(self):
        source = (CLI / "bench.rs").read_text()
        start = source.index("\n}", source.index("fn host_record(")) + 2
        parsers = source[start:source.index("#[derive(Default)]\nstruct HostSeries")]
        body = parsers + "\n" + function(source, "repeat")
        body = (body.replace("#[cfg(test)]", "")
                .replace("std::str::from_utf8(", "decode(")
                .replace(".lines()", ".measured_lines()")
                .replace('env!("CARGO_PKG_VERSION")', '"synthetic"')
                .replace("io::stdout()", "Sink"))
        pilot(BENCH + body + "\n}\n")

    def test_confirmation(self):
        source = (CLI / "installer.rs").read_text()
        methods = "\n".join(function(source, f) for f in ("confirm", "install"))
        methods = methods.replace("io::stdin()", "Input").replace("io::stdout()", "Sink")
        pilot(TERMINAL + methods.replace("pub(super) fn", "fn"))

    def test_dispatch(self):
        source = (CLI / "commands.rs").read_text()
        commands = ("display_command", "microg_command", "accounts_command")
        methods = "\n".join(function(source, f) for f in commands)
        pilot(FRESH_COUNTER + DISPATCH + methods.replace("pub(super) fn", "fn").replace("std::env::home_dir()", "home()"))


CATALOG = r"""
extern crate self as aether;
use std::sync::{Mutex,atomic::{AtomicUsize,Ordering::SeqCst}};
static CALLS:AtomicUsize=AtomicUsize::new(0);
static STEP:AtomicUsize=AtomicUsize::new(0);
static FAIL:AtomicUsize=AtomicUsize::new(0);
static OUT:Mutex<String>=Mutex::new(String::new());
#[derive(Clone,Copy,Debug,PartialEq)]
enum Installation {Container,Installed,Incomplete,Absent}
use Installation::*;
#[derive(Clone,Copy)]
struct AdmittedApp(&'static str);
impl AdmittedApp {
    fn package(self)->&'static str{CALLS.fetch_add(1,SeqCst);self.0}
}
struct PendingApp{package:String}
mod exit{pub const OK:i32=0;pub const REJECTED:i32=3;}
fn usage_error(_: &str)->i32{2}
mod activity {
    use super::*;
    fn step(n:usize)->Result<(),String>{
        assert_eq!(STEP.fetch_add(1,SeqCst)+1,n);
        if FAIL.load(SeqCst)==n {Err("failure".into())}else{Ok(())}
    }
    pub(super) fn list_apps()->Result<Vec<(AdmittedApp,Installation)>,String>{
        step(1)?;
        Ok(vec![(AdmittedApp("c"),Absent),(AdmittedApp("a"),Installed),
                (AdmittedApp("b"),Incomplete),(AdmittedApp("x"),Absent),
                (AdmittedApp("c"),Absent)])
    }
    pub(super) fn list_pending_apps()->Result<Vec<PendingApp>,String>{
        step(2)?;
        Ok(["d","p","c","q"].map(|package|PendingApp{package:package.into()}).into())
    }
    pub(super) fn container_states()->Result<Vec<(String,Installation)>,String>{
        step(3)?;
        Ok(vec![("a".into(),Incomplete),("b".into(),Container),("c".into(),Incomplete),
                ("c".into(),Container),("d".into(),Container),("d".into(),Incomplete)])
    }
}
fn main(){
    let args=["--json".into()];
    assert_eq!(apps::run(&["--invalid".into()]),2);
    assert_eq!(STEP.load(SeqCst),0);
    for n in 1..=3{
        FAIL.store(n,SeqCst);
        assert_eq!(apps::run(&args),3);
        assert_eq!(STEP.swap(0,SeqCst),n);
        assert!(OUT.lock().unwrap().is_empty());
    }
    FAIL.store(0,SeqCst);
    for (args,expected) in [(&args[..],"json\n{\"name\":\"d\",\"package\":\"d\",\"state\":\"container-only\"}\n{\"name\":\"d\",\"package\":\"d\",\"state\":\"incomplete\"}\n"),
                           (&[][..],"table\nd  instalado em .aet\nd  instalação incompleta\n")]{
        CALLS.store(0,SeqCst);
        assert_eq!(apps::run(args),0);
        assert_eq!(STEP.swap(0,SeqCst),3);
        assert_eq!(std::mem::take(&mut *OUT.lock().unwrap()),expected);
        assert!(CALLS.load(SeqCst)<=5,"package resolutions {}",CALLS.load(SeqCst));
    }
}
mod apps{
    use super::*;
    macro_rules! print {($($a:tt)*)=>{OUT.lock().unwrap().push_str(&format!($($a)*))}}
    macro_rules! println {($($a:tt)*)=>{{print!($($a)*);print!("\n");}}}
    macro_rules! eprintln {($($a:tt)*)=>{assert_eq!(format!($($a)*),"list apps: failure")}}
    fn quoted(v:&str)->String{format!("\"{v}\"")}
    fn json(a:&[(AdmittedApp,Installation)],p:&[PendingApp])->String{
        assert_eq!(a.iter().map(|(x,y)|(x.0,*y)).collect::<Vec<_>>(),
            [("c",Incomplete),("a",Installed),("b",Incomplete),("x",Absent),("c",Incomplete)]);
        assert_eq!(p.iter().map(|x|x.package.as_str()).collect::<Vec<_>>(),["p","q"]);
        "json\n".into()
    }
    fn table(a:&[(AdmittedApp,Installation)],p:&[PendingApp])->String{
        json(a,p);"table\n".into()
    }
"""

BENCH = r"""
use std::{io::{self,Write},process::{Stdio,ExitStatus,Output},os::unix::process::ExitStatusExt,
          sync::{Mutex,atomic::{AtomicUsize,Ordering::SeqCst}},collections::VecDeque};
static QUEUE:Mutex<VecDeque<Output>>=Mutex::new(VecDeque::new());
static RAW:Mutex<Vec<u8>>=Mutex::new(Vec::new());
static LOG:Mutex<Vec<String>>=Mutex::new(Vec::new());
static UTF:AtomicUsize=AtomicUsize::new(0);
static LINES:AtomicUsize=AtomicUsize::new(0);
struct Sink;
impl Write for Sink{
    fn write(&mut self,b:&[u8])->io::Result<usize>{RAW.lock().unwrap().extend(b);Ok(b.len())}
    fn flush(&mut self)->io::Result<()>{Ok(())}
}
struct Command(Vec<String>);
impl Command{
    fn new(_:std::path::PathBuf)->Self{Self(Vec::new())}
    fn arg(&mut self,v:&str)->&mut Self{self.0.push(v.into());self}
    fn args(&mut self,v:&[String])->&mut Self{self.0.extend_from_slice(v);self}
    fn stderr(&mut self,_:Stdio)->&mut Self{self}
    fn stdin(&mut self,_:Stdio)->&mut Self{self}
    fn output(&self)->io::Result<Output>{
        assert_eq!(self.0,["run","app","--bench"]);
        Ok(QUEUE.lock().unwrap().pop_front().unwrap())
    }
}
fn decode(bytes:&[u8])->Result<&str,std::str::Utf8Error>{
    UTF.fetch_add(1,SeqCst);
    std::str::from_utf8(bytes)
}
trait Measured{fn measured_lines(&self)->std::str::Lines<'_>;}
impl Measured for str{
    fn measured_lines(&self)->std::str::Lines<'_>{
        LINES.fetch_add(1,SeqCst);self.lines()
    }
}
fn exercise(rows:&[(&[u8],i32)],valid:usize,ran:usize)->(usize,usize){
    let count=rows.len();
    let raw=rows[..ran].iter().flat_map(|(b,_)|b.iter().copied()).collect::<Vec<_>>();
    *QUEUE.lock().unwrap()=rows.iter().map(|&(b,status)|Output{
        status:ExitStatus::from_raw(status),stdout:b.to_vec(),stderr:vec![]
    }).collect();
    LOG.lock().unwrap().clear();
    UTF.store(0,SeqCst); LINES.store(0,SeqCst);
    let args=["app".into(),"--repeat".into(),count.to_string(),"--bench".into()];
    assert_eq!(bench::repeat(&args,count as u16).unwrap(),valid==count);
    assert_eq!(std::mem::take(&mut *RAW.lock().unwrap()),raw);
    assert!(LOG.lock().unwrap().contains(&format!("amostras válidas {valid}/{count}")));
    assert_eq!(QUEUE.lock().unwrap().len(),count-ran);
    (UTF.load(SeqCst),LINES.load(SeqCst))
}
fn main(){
    let suffix="bench phases_ns 1 1 1 1 1 1 1 1 1\nbench maxima 3 5\nbench memory 300 100 na 2 3 1 1\nbench startup_ns=9 shutdown_ns=0\n";
    let host="bench host before 8192 200 120 260 98 12 8 0 2\nbench host after 8192 180 100 180 112 15 11 0 3\n";
    let fds="bench fds 12 6 na 7 8\n";
    let full=format!("log ç\n{host}{fds}{suffix}");
    let b=full.as_bytes();
    bench::legacy(b);
    let cost=exercise(&[(b,0),(suffix.as_bytes(),0)],2,2);
    for prefix in [host,fds,"bench hostx\n","bench fdsx\n"]{
        let text=format!("{prefix}{}{full}","log\n".repeat(500));
        exercise(&[(text.as_bytes(),0)],0,1);
    }
    for (from,to) in [("startup_ns=9","startup_ns=8"),(" 3 5\n"," 1 2\n"),
        ("na 7 8","na 8 8"),("15 11","11 11"),("shutdown_ns=0","shutdown_ns=-1"),
        ("before","after"),("1 1 1 1","9223372036854775807 1 1 1")] {
        exercise(&[(full.replace(from,to).as_bytes(),0)],0,1);
    }
    exercise(&[(format!("{host}{suffix}").as_bytes(),0),(format!("{fds}{suffix}").as_bytes(),0)],2,2);
    exercise(&[(full.replace('\n',"\r\n").as_bytes(),0)],1,1);
    let bad=[&b"\xff"[..],b].concat();
    exercise(&[(&bad,0),(b,0)],1,2);
    assert_eq!(exercise(&[(b,256),(b,9),(b,0)],0,2),(0,0));
    assert_eq!(cost,(2,2),"UTF-8 and line passes");
}
mod bench {
    use super::*;
    macro_rules! println{($($arg:tt)*)=>{LOG.lock().unwrap().push(format!($($arg)*))}}
    macro_rules! eprintln{($($arg:tt)*)=>{assert!(format!($($arg)*).contains("inválida"))}}
    const PHASES:[&str;9]=["phase";9];
    const MIB:f64=1048576.;
    #[derive(Default)]
    struct HostSeries;
    impl HostSeries{
        fn add(&mut self,_:[Option<[i64;9]>;2]){}
        fn print(self,_:u16){}
    }
    fn summary(_:Vec<i64>,_:f64)->Option<[f64;5]>{None}
    fn stats(_:Vec<i64>)->Option<[f64;5]>{None}
    pub fn legacy(b:&[u8]){
        assert_eq!(result(b),Some((9,0)));
        assert_eq!(phase_result(b,9),Some([1;9]));
        assert_eq!(memory_result(b).unwrap()[2],None);
        assert_eq!(fd_result(b).unwrap()[2],None);
        assert_eq!(host_result(b).unwrap()[1].unwrap()[5],15);
    }
"""

TERMINAL = r"""
extern crate self as aether;
use std::{io::{self,Write,ErrorKind::*},path::Path,sync::{Mutex,atomic::{AtomicUsize,Ordering::SeqCst}}};
static MODE:AtomicUsize=AtomicUsize::new(0);
static INPUT:Mutex<&str>=Mutex::new("");
static OUTPUT:Mutex<Vec<u8>>=Mutex::new(Vec::new());
static READS:AtomicUsize=AtomicUsize::new(0);
static FLUSH:AtomicUsize=AtomicUsize::new(0);
static INSTALL:AtomicUsize=AtomicUsize::new(0);
static DIGEST:AtomicUsize=AtomicUsize::new(0);
struct Sink;
impl Write for Sink{
    fn write(&mut self,b:&[u8])->io::Result<usize>{
        if MODE.load(SeqCst)==1 {return Err(BrokenPipe.into());}
        OUTPUT.lock().unwrap().extend(b);Ok(b.len())
    }
    fn flush(&mut self)->io::Result<()>{
        FLUSH.fetch_add(1,SeqCst);
        if MODE.load(SeqCst)==2 {return Err(WriteZero.into());}Ok(())
    }
}
struct Input;
impl Input {
    fn is_terminal(&self)->bool{MODE.load(SeqCst)!=3}
    fn read_line(&self,text:&mut String)->io::Result<usize>{
        assert_eq!(FLUSH.load(SeqCst),1);
        READS.fetch_add(1,SeqCst);
        text.push_str(*INPUT.lock().unwrap());Ok(text.len())
    }
}
#[allow(unused_macros)]
macro_rules! print{($($arg:tt)*)=>{write!(Sink,$($arg)*).unwrap()}}
macro_rules! println{($($arg:tt)*)=>{drop(format!($($arg)*))}}
struct Manifest{package:String,version_name:Option<String>,version_code:Option<u64>}
struct Inventory{manifest:Manifest}
impl Inventory{fn abis(&self)->Vec<String>{vec![]}}
struct Signature{scheme:String,signers:Vec<String>}
struct Existing{version_name:Option<String>,version_code:u64,same_signer:bool,downgrade:bool}
struct Preview{
    inventory:Inventory,label:Option<String>,signature:Option<Signature>,registered:bool,
    splits:Vec<String>,incompatibilities:Vec<String>,existing:Option<Existing>,digest:String,
}
mod activity{
    use super::*;
    pub struct InstallOptions{pub confirmed:Option<String>,pub allow_update:bool,pub install_source:Option<()>}
    pub fn preview_install(_:&Path)->io::Result<Preview>{
        let mode=MODE.load(SeqCst);
        let digest="a".repeat(64);
        DIGEST.store(digest.as_ptr() as usize,SeqCst);
        Ok(Preview{inventory:Inventory{manifest:Manifest{
            package:"dev.synthetic".into(),version_name:None,version_code:None}},
            label:None,signature:None,registered:false,splits:vec![],incompatibilities:vec![],
            existing:(mode>=4).then_some(Existing{version_name:None,version_code:1,
                       same_signer:mode!=4,downgrade:mode<=5}),digest})
    }
    pub fn install_with_options(_:&Path,o:InstallOptions)->io::Result<bool>{
        assert_eq!(o.allow_update,MODE.load(SeqCst)==6);
        assert!(o.install_source.is_none());
        let digest=o.confirmed.unwrap();
        assert_eq!(digest,"a".repeat(64));
        INSTALL.store(digest.as_ptr() as usize,SeqCst);
        Ok(true)
    }
}
fn reset(n:usize){
    MODE.store(n,SeqCst);
    OUTPUT.lock().unwrap().clear();
    for x in [&READS,&FLUSH,&INSTALL]{x.store(0,SeqCst);}
}
fn main(){
    let path=Path::new("synthetic");
    for (mode,kind) in [(3,PermissionDenied),(4,PermissionDenied),(5,InvalidInput),(2,WriteZero)]{
        reset(mode);
        let err=install(path).unwrap_err();
        assert_eq!(err.kind(),kind);
        assert_eq!(READS.load(SeqCst),0);
        assert_eq!(INSTALL.load(SeqCst),0);
        if mode!=2 {assert!(OUTPUT.lock().unwrap().is_empty());}
    }
    let mut copied=false;
    for (mode,v) in [(0,""),(0,"não"),(0,"ſ"),(0,"\u{2003}S"),(0,"SiM\n"),(6,"y"),(6,"YES ")]{
        reset(mode);
        *INPUT.lock().unwrap()=v;
        assert!(install(path).unwrap());
        let expected=if mode==6 {"Atualizar preservando dados? [s/N] "}else{"Instalar? [s/N] "};
        assert_eq!(&*OUTPUT.lock().unwrap(),expected.as_bytes());
        assert_eq!(READS.load(SeqCst),1);
        let id=INSTALL.load(SeqCst);
        if matches!(v,""|"não"|"ſ"){assert_eq!(id,0);}
        else {assert_ne!(id,0);copied|=id!=DIGEST.load(SeqCst);}
    }
    reset(1);
    let attempted=std::panic::catch_unwind(||install(path));
    assert_eq!(READS.load(SeqCst),0);assert_eq!(INSTALL.load(SeqCst),0);
    assert!(attempted.is_ok() && !copied,"panic={} digest clone={copied}",attempted.is_err());
    assert_eq!(attempted.unwrap().unwrap_err().kind(),BrokenPipe);
}
"""

DISPATCH = r"""
extern crate self as aether;
use std::{io,path::{Path,PathBuf},sync::atomic::AtomicBool};
static HOME:AtomicBool=AtomicBool::new(true);
static EFFECTS:AtomicUsize=AtomicUsize::new(0);
fn home()->Option<&'static Path>{HOME.load(Relaxed).then(||Path::new("/synthetic"))}
fn usage_error(_: &str)->i32{2}
macro_rules! println{($($a:tt)*)=>{{let _=format_args!($($a)*);}}}
macro_rules! eprintln{($($a:tt)*)=>{{let _=format_args!($($a)*);}}}
mod apps {pub fn quoted(v:&str)->&str{v}}
mod display{
    use super::*;
    pub const ZOOM_LEVELS:[u32;2]=[100,125];
    pub fn zoom()->io::Result<u32>{Ok(100)}
    pub fn set_zoom(v:u32)->io::Result<()>{assert_eq!(v,125);effect()}
    #[derive(Clone, Copy)]
    pub struct GraphicsEngine;
    pub type WindowShape=GraphicsEngine;
    impl GraphicsEngine{
        pub fn parse(v:&str)->Option<Self>{matches!(v,"legacy"|"16:9").then_some(Self)}
        pub fn as_str(&self)->&str{"name"}
    }
    pub fn graphics_engine()->io::Result<GraphicsEngine>{Ok(GraphicsEngine)}
    pub fn window_shape()->io::Result<WindowShape>{Ok(GraphicsEngine)}
    pub fn set_graphics_engine(_:GraphicsEngine)->io::Result<()>{effect()}
    pub fn set_window_shape(_:WindowShape)->io::Result<()>{effect()}
}
mod activity{
    use super::*;
    pub fn window_size(name:&str)->io::Result<Option<[u32;2]>>{assert_eq!(name,"p");Ok(None)}
    pub fn reset_window_size(name:&str)->io::Result<()>{assert_eq!(name,"p");effect()}
}
fn effect()->io::Result<()>{EFFECTS.fetch_add(1,Relaxed);Ok(())}
mod android{
    pub mod package{pub mod microg{
        use super::super::super::*;
        pub const GMS_PACKAGE:&str="a";pub const COMPANION_PACKAGE:&str="b";
        pub const MICROG_SIGNER_SHA256:&str="c";pub const GOOGLE_SIGNER_SHA256:&str="d";
        pub const WARNING_PT_BR:&str="warning";
        pub fn load_enabled(_:&Path)->bool{false}
        pub fn save_enabled(_:&Path,_:bool)->io::Result<()>{effect()}
    }}
    pub mod accounts{
        use super::*;
        use crate::{io,Path,effect};
        pub struct Item{pub account_type:String,pub name:String,pub owner_package:String,
                        pub package:String,pub token_type:String}
        pub fn list_public(_:&Path)->io::Result<Vec<Item>>{Ok(vec![])}
        pub fn list_token_grants(_:&Path)->io::Result<Vec<Item>>{Ok(vec![])}
        pub fn remove_account(_:&Path,t:&str,n:&str)->io::Result<bool>{
            assert_eq!((t,n),("t","n"));effect()?;Ok(false)
        }
        pub fn set_shown(_:&Path,t:&str,n:&str,p:&str,shown:bool)->io::Result<Option<()>>{
            assert_eq!((t,n),("t","n"));assert_eq!(shown,p=="v");effect()?;Ok(Some(()))
        }
        pub fn revoke_tokens(_:&Path,t:&str,n:&str,p:&str)->io::Result<usize>{
            assert_eq!((t,n,p),("t","n","p"));effect()?;Ok(1)
        }
    }
}
fn main(){
    type Cmd=fn(&[String])->i32;
    let d=display_command as Cmd;let a=accounts_command as Cmd;let m=microg_command as Cmd;
    let mut allocs=0;
    for (cmd,text,status,effects) in [
        (d,"",2,0),(d,"zoom",0,0),(d,"zoom 125",0,1),(d,"zoom 432",2,0),
        (d,"graphics",0,0),(d,"graphics legacy",0,1),(d,"window",0,0),
        (d,"window 16:9",0,1),(d,"window size p",0,0),(d,"window reset p",0,1),
        (d,"window reset p extra",2,0),(m,"",0,0),(m,"status",0,0),(m,"enable",2,0),
        (m,"enable --accept-warning",0,1),(m,"disable",0,1),(m,"enable --accept-warning x",2,0),
        (a,"",0,0),(a,"list",0,0),(a,"list --json",0,0),(a,"allowed",0,0),
        (a,"allowed --json",0,0),(a,"allowed bad",2,0),(a,"remove t n",3,1),
        (a,"show t n v",0,1),(a,"hide t n p",0,1),(a,"revoke t n p",0,1),
        (a,"revoke t n p extra",2,0),(a,"show t n",2,0)
    ]{
        let words=text.split_whitespace().map(String::from).collect::<Vec<_>>();
        FRESH.store(0,Relaxed);
        let code=cmd(&words);
        allocs+=FRESH.load(Relaxed);
        assert_eq!(code,status,"{text}");
        assert_eq!(EFFECTS.swap(0,Relaxed),effects,"{text}");
    }
    HOME.store(false,Relaxed);
    for cmd in [a,m]{assert_eq!(cmd(&["bad".into()]),4);}
    assert_eq!(allocs,0,"argv vectors");
}
"""
