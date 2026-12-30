"""Static placement and isolated behavior probes for the Core session."""
import hashlib
import subprocess
import tempfile
import unittest

from .selecao import ROOT, pilot


CORE = ROOT / "src/core"
ACT = CORE / "app/activity"
QUICK = ACT / "quickcore"
PROCESSES = ACT / "processes"


class SessionSplit(unittest.TestCase):
    def suite(self, name, module, size, expected):
        data = (ACT / name).read_bytes()
        start = data.index(b"#[cfg(test)]\nmod " + module.encode() + b" {")
        self.assertEqual(hashlib.sha256(data[start:start+size]).hexdigest(), expected)

    def test_startup(self):
        self.assertFalse((ACT / "startup.rs").exists())
        self.suite("startup/mod.rs", "tests", 2239,
                   "16887c6d023c2bf1a1fb4a51524bb2f286711ff5eca961105068cdd3f92c9cfa")
        facade = (ACT / "startup/mod.rs").read_text()
        self.assertIn("mod receipt;", facade)
        self.assertIn("use receipt::parse;", facade)
        self.assertNotIn("fn parse(", facade)
        self.assertIn("mod memory;", facade)
        self.assertIn("pub(super) fn parse(", (ACT / "startup/receipt.rs").read_text())

    def test_regime(self):
        path = CORE / "domain/regime.rs"
        self.assertTrue(path.is_file(), "no pure regime")
        self.suite("regime.rs", "tests", 5924,
                   "3394a3ae9c367efffa62d67620fc467b77db50dbe2b3a07baf8c58a50cc9aaa9")
        self.assertIn("pub use crate::core::domain::regime::Regime;", (ACT / "regime.rs").read_text())
        self.assertIn("mod quickcore;", (ACT / "mod.rs").read_text())
        self.assertNotIn("::app::", path.read_text())
        pilot(r'''
mod core {
    #[path="''' + str(path) + r'''"] pub mod regime;
    pub fn check() {
        use regime::Regime::*;
        assert_eq!(regime::Regime::default(), SystemServer);
        for (r, name, managed) in [(SystemServer,"systemserver",true),
                                   (Hybrid,"hybrid",true), (QuickCore,"quickcore",false)] {
            assert_eq!(r.uses_system_server(),managed);
            assert_eq!(r.name(),name);
            assert_eq!(regime::Regime::parse(name),Some(r));
        }
        for bad in ["QuickCore","hybrid ","", "system"] {
            assert_eq!(regime::Regime::parse(bad),None);
        }
    }
}
fn main(){core::check()}
''')

    def test_binding(self):
        source = QUICK / "binding.rs"
        self.assertTrue(source.is_file(), "no isolated binding")
        text = source.read_text()
        self.assertNotIn("code_path.clone()", text)
        self.assertNotIn("inherited_locales.clone()", text)
        body = text[text.index("    let inherited ="):text.index("    let initial =")]
        self.assertNotIn(".clone()", body)
        pilot(BINDING + body + BINDING_CASES)

    def test_processes(self):
        self.assertTrue((PROCESSES / "mod.rs").is_file(), "no worker lifecycle owner")
        # The synthetic child predates per-worker limit reporting. Check its
        # added field at the exact insertion point and retain the original digest.
        data = (ACT / "app_worker.rs").read_bytes()
        offset = data.index(b"#[cfg(test)]\nmod reconstrucao_stop {")
        field = b"                    limit_mb: None,\n"
        suite = data[offset:offset + 33378 + len(field)]
        self.assertEqual(suite[289:289 + len(field)], field)
        original = suite[:289] + suite[289 + len(field):]
        self.assertEqual(hashlib.sha256(original).hexdigest(),
                         "69ca7b0aae27354f16d1bbe8c106cda7077775549d8a040660fb848e2e500a71")
        facade = (ACT / "app_worker.rs").read_text()
        self.assertIn('#[path = "processes/mod.rs"]\nmod processes;', facade)
        self.assertNotIn("mod processes;", (ACT / "mod.rs").read_text())
        children = (PROCESSES / "mod.rs").read_text()
        for module, symbol in [("profile", "fn command<T>"), ("initial", "impl InitialActivity"),
                               ("companions", "impl Companions"), ("direct", "impl ReservedLaunch"),
                               ("managed", "impl ManagedWorker")]:
            self.assertIn(f"mod {module};", children)
            code = (PROCESSES / (module + ".rs")).read_text()
            self.assertIn(symbol, code)
            self.assertNotIn(symbol, facade)
            self.assertNotIn("pub(crate) fn", code)
        self.assertIn("fn require_live(", children)
        self.assertIn("fn stop_after_drain(", children)
        first = children.index("pub(super) struct Worker {")
        worker = children[first:children.index("\n}", first) + 2]
        probe = """
mod activity {
    mod app_worker {
        pub(super) struct Running;
        mod processes {
            use super::*;
            @WORKER@
        }
        pub(super) fn sample() -> processes::Worker {
            processes::Worker { sequence: 1, limit_mb: None, child: Running }
        }
    }
    fn sibling() { let _ = app_worker::sample().child; }
}
fn main() {}
""".replace("@WORKER@", worker)
        with tempfile.TemporaryDirectory() as directory:
            result = subprocess.run(["rustc", "--edition=2024", "--emit=metadata", "-"],
                                    cwd=directory, input=probe, text=True, capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("error[E0616]", result.stderr)
            self.assertIn("field `child`", result.stderr)

    def test_splits(self):
        source = PROCESSES / "profile.rs"
        self.assertTrue(source.is_file(), "no launch profile")
        text = source.read_text()
        body = text[text.index("        let splits = app.splits();"):text.index("        if app.external()")]
        self.assertNotIn(".collect", body)
        from .allocations import FRESH_COUNTER
        pilot(FRESH_COUNTER + SPLITS + body + SPLIT_CASES)

BINDING = r'''
use std::io;
struct Settings { system_locales: Option<String>, force_rtl:bool }
struct Session {binding:Settings}
struct Profile {inherited_locales:String}
struct State {code_path:String}
struct Installed {state:State}
struct Code {ptr:*const u8,valid:bool}
impl Code {
 fn check_path(&self,_:&(),p:&str)->io::Result<()>{
  assert_eq!(self.ptr,p.as_ptr());
  if self.valid {Ok(())}else{Err(io::ErrorKind::InvalidData.into())}
 }
}
struct Lease {root:()}
struct Info {locale_config_res:i32}
struct Languages {selected:Option<String>}
mod app_languages{
 use super::*;
 pub fn prepare(_:&Lease,ptr:*const u8,sel:bool,fail:bool,n:i32,(s,rtl):(&str,bool))->io::Result<Languages>{
  assert_eq!(ptr,s.as_ptr());assert!(rtl);assert_eq!(n,99);
  if fail{return Err(io::ErrorKind::PermissionDenied.into())}
  Ok(Languages{selected:sel.then(||"en".to_owned())})
 }
}
mod configuration{pub fn locale_overlay(a:&str,b:&str)->String{format!("{a}:{b}")}}
fn timed_result<T,E>(stage:&'static str,bytes:u64,f:impl FnOnce()->Result<T,E>)->Result<T,E>{
 assert_eq!((stage,bytes),("quickcore.languages",0));
 f()
}
fn run(present:bool,owner:bool,app:bool,valid:bool)->io::Result<Option<String>> {
 let lease=&Lease{root:()};
 let info=Info{locale_config_res:99};
 let mut session=Session{binding:Settings{system_locales:present.then(||"pt-BR".into()),force_rtl:true}};
 let profile=Profile{inherited_locales:"fr".into()};
 let store=session.binding.system_locales.as_deref().unwrap_or("unused").as_ptr();
 let store=if present{store}else{profile.inherited_locales.as_ptr()};
 let installed=Installed{state:State{code_path:"original".into()}};
 let code=Code{ptr:installed.state.code_path.as_ptr(),valid};
'''
BINDING_CASES = r'''
 assert_eq!(profile.inherited_locales,"fr");
 Ok(session.binding.system_locales)
}
fn main(){
 for present in [false,true] {
  assert_eq!(run(present,false,false,true).unwrap().as_deref(),present.then_some("pt-BR"));
  assert_eq!(run(present,true,false,true).unwrap().as_deref(),Some(if present{"en:pt-BR"}else{"en:fr"}));
  assert_eq!(run(present,true,false,false).unwrap_err().kind(),io::ErrorKind::InvalidData);
  assert_eq!(run(present,false,true,false).unwrap_err().kind(),io::ErrorKind::PermissionDenied);
 }
}
'''
SPLITS = r'''
struct Split<'a>{name:&'a str,digest:&'a str}
struct App<'a>(&'a [Split<'a>],std::cell::Cell<usize>);
impl App<'_>{
 fn splits(&self)->&[Split<'_>]{self.1.set(self.1.get()+1);self.0}
}
#[derive(Default)] struct Cmd(Option<String>);
impl Cmd{
 fn env(&mut self,key:&str,value:String){
  assert_eq!(key,"AETHER_TEST_INSTALLED_SPLITS");assert!(self.0.replace(value).is_none())
 }
}
fn set(app:&App<'_>)->Option<String>{
 let mut command=Cmd::default();
'''
SPLIT_CASES = r'''
 command.0
}
fn main(){
 for n in [0,1,2,127]{
  let long="á".repeat(300);
  let entries:Vec<_>=(0..n).map(|i| Split{name:if i%2==0{"a"}else{&long},digest:"1234"}).collect();
  let app=App(&entries,0.into());
  FRESH.store(0,Relaxed);
  let result=set(&app);
  let allocations=FRESH.load(Relaxed);
  assert_eq!(app.1.get(),1);
  assert_eq!(allocations,usize::from(n!=0));
  FRESH.store(0,Relaxed);
  let expected=(n!=0).then(|| entries.iter().map(|s|format!("{}={}",s.name,s.digest))
         .collect::<Vec<_>>().join(","));
  let old=FRESH.load(Relaxed);
  assert_eq!(result,expected);
  if n>0 {assert!(allocations<old)}
  eprintln!("splits={n} fresh={allocations} old={old}");
 }
}
'''
