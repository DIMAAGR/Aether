"""Isolated natural language and completion probes. No command is dispatched."""
import json
import re
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot

CLI = ROOT / "src/interfaces/cli"


def module(name, filename):
    return f"#[path={json.dumps(str(CLI / filename))}] mod {name};\n"


def display():
    """The zoom levels of the product, which the language and the completion read."""
    source = (ROOT / "src/core/app/display.rs").read_text()
    levels = re.search(r"^pub const ZOOM_LEVELS.*$", source, re.M).group()
    return "pub mod display {" + levels + "}\n"


def language():
    return "extern crate self as aether;\n" + display() + module("natural", "natural/mod.rs") + r"""
fn words(input:&[&str])->Vec<String>{input.iter().map(|s|s.to_string()).collect()}
fn translate(input:&[&str])->Result<natural::Translation,String>{
    natural::translate(&words(input))?.ok_or_else(||"traditional".to_owned())
}
"""


class CliLanguage(unittest.TestCase):
    def test_prefix(self):
        # Keep both keystore sources enabled only in this synthetic executable.
        context = (CLI / "completion/context.rs").read_text()
        context = context.replace('#[cfg(feature = "keystore")]', "")
        pilot(FRESH_COUNTER + PREFIX + display() + "mod interfaces { pub mod cli { pub mod natural {\n"
              + module("vocabulary", "natural/vocabulary.rs").replace("] mod", "] pub mod")
              + "}}}\nmod context {\n" + context + "\n}")

    def test_show_task(self):
        pilot(FRESH_COUNTER + language() + SHOW)

    def test_timeout_arguments(self):
        pilot(language() + module("args", "args.rs") + TIMEOUT)

    def test_activity_duration(self):
        pilot(language() + ACTIVITY)

    def test_startup_file(self):
        pilot(startup_module() + CHECK + "\n}")

    def test_startup_replacement(self):
        source = startup_module()
        marker = "fn replace_block(existing: &str, block: &str) -> String {"
        self.assertEqual(source.count(marker), 1)
        pilot(source.replace(marker, marker + SWAP) + REPLACEMENT + "\n}")


def startup_module():
    # Copy the production module into the private pilot, keeping the real
    # shell scripts. Only replace HOME and the unused completion engine.
    source = (CLI / "completion/mod.rs").read_text().split("#[cfg(test)]")[0]
    if "std::env::home_dir()" not in source:
        raise AssertionError("HOME substitution unavailable")
    source = source.replace("std::env::home_dir()", "Some(std::env::current_dir().unwrap())")
    source = source.replace("pub(crate) mod context;", "mod context {\n" + EMPTY + "\n}")
    for shell in ("bash", "zsh", "fish"):
        source = source.replace(f"mod {shell};", module(shell, f"completion/{shell}.rs"))
    return PROFILE + source + "\npub fn check(){exercise();}\n"


PREFIX = r"""
extern crate self as aether;
static STEM:AtomicUsize=AtomicUsize::new(0);
static PACKAGE:AtomicUsize=AtomicUsize::new(0);
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
mod android { pub mod admission {
    use super::super::*;
    pub struct AdmittedApp(&'static str);
    impl AdmittedApp {
        pub fn all()->impl Iterator<Item=Self>{
            ["Ação","Other","Ação","x","test"].into_iter().map(Self)
        }
        pub fn stem(&self)->&'static str{STEM.fetch_add(1,Relaxed);self.0}
        pub fn package(&self)->&'static str{PACKAGE.fetch_add(1,Relaxed);"dev.fixture"}
    }
}}
mod activity{
    use super::*;
    pub fn container_states()->Result<Vec<(String,())>,()>{
        LOOKUPS.fetch_add(1,Relaxed);
        Ok(["Ação","ação2","ação2","z"].map(|s|(s.into(),())).into())
    }
    pub fn environments()->Result<Vec<String>,()>{Ok(vec!["Lab".into(),"Ö".into()])}
}
fn query(words:&[&str])->Vec<context::Candidate>{
    context::complete(&words.iter().map(|s|s.to_string()).collect::<Vec<_>>())
}
fn values(words:&[&str])->Vec<String>{query(words).into_iter().map(|c|c.value).collect()}
fn main(){
    let args=["UNMATCHED".to_owned()];
    FRESH.store(0,Relaxed);
    let empty=context::complete(&args);
    let cost=FRESH.load(Relaxed);
    assert!(empty.is_empty());
    assert_eq!(values(&["PRO"]),["profile","probe"]);
    assert_eq!(values(&["run","x","on","Q"]),["quickcore"]);
    assert_eq!(values(&["run","x","on","hybrid","o"]),Vec::<String>::new());
    assert_eq!(values(&["run","x","with","MeM"]),["memory profiling","memory mapping profiling"]);
    assert_eq!(values(&["run","--env","l"]),["Lab"]);
    assert!(values(&["run","--env","ö"]).is_empty());
    assert_eq!(LOOKUPS.load(Relaxed),0);
    let apps=query(&["open","aç"]);
    assert_eq!(apps.iter().map(|c|(c.value.as_str(),c.description.as_str())).collect::<Vec<_>>(),
        [("Ação","dev.fixture"),("ação2","installed .aet container")]);
    let observed=(cost,STEM.load(Relaxed),PACKAGE.load(Relaxed),LOOKUPS.load(Relaxed));
    assert!(values(&["open","AÇ"]).is_empty());
    assert!(values(&["open","ab"]).is_empty());
    assert!(values(&["open","K"]).is_empty());
    assert_eq!(observed,(0,5,1,1),"allocations/stem/package/source");
}
"""

SHOW = r"""
fn main(){
    let input=words(&["show","apps"]);
    FRESH.store(0,Relaxed);
    let simple=natural::translate(&input).unwrap().unwrap();
    let cost=FRESH.load(Relaxed);
    assert_eq!(simple.argv,["list","apps"]);
    let task=["show","TaSk","AET-É 42"];
    let request=translate(&task).unwrap();
    assert_eq!(request.argv,["dashboard","--tab","Tasks"]);
    assert_eq!(request.details,[("Task","AET-É 42".into()),("Dashboard tab","Tasks".into())]);
    let text=natural::explain(&words(&task)).unwrap();
    assert!(text.contains("AET-É 42") && text.contains("direct single-task query is not yet exposed"));
    assert!(text.ends_with("aether dashboard --tab Tasks\n"));
    assert_eq!(translate(&["show","TASK","dashboard"]).unwrap().argv,request.argv);
    assert_eq!(translate(&["show","task"]).unwrap_err(),"Unknown `show` query `task`. Try `aether help examples`.");
    assert_eq!(translate(&["show","PERMISSIONS","for","Mixed.Ü","as","JSON"]).unwrap().argv,
               ["list","permissions","--package","Mixed.Ü","--json"]);
    assert_eq!(translate(&["show","DASHBOARD","for","run","a B","in","LOGS"]).unwrap().argv,
               ["dashboard","--run","a B","--tab","Logs"]);
    assert_eq!(translate(&["show","dashboard","ÉRR"]).unwrap_err(),"Unexpected token `Érr` in `show dashboard`.");
    assert!(translate(&["show","taſk","1"]).is_err());
    assert_eq!(cost,5,"only argv, details and three owned output words");
}
"""

TIMEOUT = r"""
mod execution {pub mod abi {pub const MAX_ARGS:usize=2;}}
fn main(){
    for words in [
        &["call","lib.so","fn","for","5s","1","-2"][..],
        &["call","lib.so","fn","1","with","timeout","5","seconds","-2"],
        &["call","lib.so","fn","1","-2","for","5"],
    ]{
        let tr=translate(words).unwrap();
        assert_eq!(tr.argv,["call","--timeout","5","lib.so","fn","1","-2"]);
        let r=args::parse_call(&tr.argv[1..]).unwrap();
        assert_eq!(r.timeout.as_secs(),5);
        let args::Target::Call{symbol,args}=r.target else{panic!()};
        assert_eq!(symbol,"fn");assert_eq!(args,[1,-2]);
    }
    let tr=translate(&["probe","x.apk","with","timeout","1m"]).unwrap();
    assert_eq!(args::parse_probe(&tr.argv[1..]).unwrap().timeout.as_secs(),60);
    let tr=translate(&["probe","x.apk","for","5","seconds","extra"]).unwrap();
    assert!(args::parse_probe(&tr.argv[1..]).is_err());
    let tr=translate(&["call","lib","sym","for","5s","1","2","3"]).unwrap();
    assert!(args::parse_call(&tr.argv[1..]).is_err());
    assert!(translate(&["probe","x","for","3601s"]).unwrap_err().contains("3600"));
}
"""

ACTIVITY = r"""
fn main(){
    for rest in [&["for","5m"][..],&["for","300","seconds"],&["for","300"]]{
        let mut input=vec!["activity","run","Á p.apk","in","environment","láb"];
        input.extend_from_slice(rest);
        assert_eq!(translate(&input).unwrap().argv,["activity","run","láb","Á p.apk","--hold","300"]);
        for residue in ["unexpected","--yes","for"]{
            input.push(residue);
            assert!(translate(&input).is_err(),"ignored {input:?}");
            input.pop();
        }
    }
    assert_eq!(translate(&["activity","run","x","in","env","a","for","301s","extra"]).unwrap_err(),
               "duration must be between 1 and 300 seconds (got 301)");
}
"""

EMPTY = r"""
pub struct Candidate {pub value:String,pub description:String}
pub fn complete(_:&[String])->Vec<Candidate>{Vec::new()}
"""
SWAP = r"""
    std::fs::rename(".bashrc", "original").unwrap();
    std::fs::write(".bashrc", b"second\n").unwrap();
"""
REPLACEMENT = r"""
fn exercise(){
    let bash=target_path("bash").unwrap().0;
    assert_eq!(bash.parent().unwrap(),std::env::current_dir().unwrap());
    std::fs::write(&bash,b"first!\n").unwrap();
    let result=install("bash");
    assert_eq!(std::fs::read(&bash).unwrap(),b"second\n","replacement overwritten");
    assert!(result.is_err());
    assert_eq!(std::fs::read("original").unwrap(),b"first!\n");
}
"""
PROFILE = r"""
mod interfaces{pub mod cli{pub mod exit {pub const OK:i32=0;pub const USAGE:i32=2;}}}
fn main(){completion::check();}
mod completion{
"""
CHECK = r"""
fn exercise(){
    use std::{fs,os::unix::fs::symlink};
    let bash=target_path("bash").unwrap().0;
    let zsh=target_path("zsh").unwrap().0;
    assert_eq!(bash.parent().unwrap(),std::env::current_dir().unwrap());
    install("bash").unwrap();
    let first=fs::read(&bash).unwrap();
    install("bash").unwrap();
    assert_eq!(fs::read(&bash).unwrap(),first);
    fs::write("local",b"preserve\n").unwrap();
    symlink("local",&zsh).unwrap();
    install("zsh").unwrap();
    assert!(fs::read_to_string("local").unwrap().starts_with("preserve\n"));
    assert!(zsh.is_symlink());
    fs::remove_file(&zsh).unwrap();
    fs::write(&bash,b"preserve\xff").unwrap();
    let invalid=install("bash").is_err() && fs::read(&bash).unwrap()==b"preserve\xff";
    symlink("missing",&zsh).unwrap();
    let dangling=install("zsh").is_err() && !std::path::Path::new("missing").exists();
    fs::remove_file(&zsh).unwrap();
    fs::create_dir(&zsh).unwrap();
    assert!(install("zsh").is_err() && zsh.is_dir());
    assert!(invalid && dangling,"invalid protected={invalid}, dangling protected={dangling}");
}
"""
