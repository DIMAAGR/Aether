"""R252-TXT. Observe fresh allocations before dispatch and in the text renderer."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function
from .constant_modules import pilot


def check(case):
    source = (ROOT / "src/interfaces/cli/permissions.rs").read_text()
    constants = source[source.index("const DECIDE:"):source.index("fn optional")]
    body = "\n".join(function(source, name) for name in ("text", "list", "decide"))
    pilot(FRESH_COUNTER + r'''
extern crate self as aether;
use std::{io, cell::RefCell, fmt::Write};
use activity::*;
mod exit { pub const OK:i32=0; pub const REJECTED:i32=1; }
static COST: AtomicUsize = AtomicUsize::new(usize::MAX);
thread_local! {static TRACE: RefCell<String> = RefCell::new(String::new());}
fn trace(line:std::fmt::Arguments) {TRACE.with(|t| t.borrow_mut().write_fmt(line).unwrap());}
fn usage_error(message:&str)->i32 {
    COST.store(FRESH.load(Relaxed),Relaxed);
    trace(format_args!("usage {message}"));
    2
}
mod activity {
    pub use crate::core::constants::android::permission::POST_NOTIFICATIONS;
    use super::*;
    #[derive(Debug,Clone,Copy)]
    pub enum Decision { Allow, Deny, DenyOnce }
    pub struct AppPermissions {
        pub notices_blocked:bool,
        pub requests:io::Result<Vec<(String,Option<Decision>)>>,
    }
    pub fn list_permissions_for(icons:bool, pkg:Option<&str>)
            ->io::Result<Vec<(String,io::Result<AppPermissions>)>> {
        COST.store(FRESH.load(Relaxed),Relaxed);
        trace(format_args!("{icons} {pkg:?}|"));
        match pkg {
            Some("missing") => Ok(vec![]),
            Some("bad") => Err(io::Error::other("unreadable")),
            _=>Ok(vec![("p".into(),app(false,vec![]))])
        }
    }
    pub fn decide_permissions(name:&str, permissions:&[&str], decision:Option<Decision>)
            ->io::Result<()> {
        COST.store(FRESH.load(Relaxed),Relaxed);
        trace(format_args!("{name} {permissions:?} {decision:?}|"));
        if name=="bad" {Err(io::Error::other("locked"))} else {Ok(())}
    }
}
fn app(blocked:bool,rows:Vec<(String,Option<Decision>)>)->io::Result<AppPermissions>{
    Ok(AppPermissions{notices_blocked:blocked,requests:Ok(rows)})
}
mod cli {
    use super::*;
    macro_rules! print { ($($a:tt)*) => {trace(format_args!($($a)*))} }
    macro_rules! println { ($($a:tt)*) => {trace(format_args!("{}\n",format_args!($($a)*)))} }
    macro_rules! eprintln { ($($a:tt)*) => {trace(format_args!("err {}\n",format_args!($($a)*)))} }
    fn json(_: &str,_:&io::Result<AppPermissions>)->String {"JSON".into()}
    pub(super) fn render(name:&str,app:&io::Result<AppPermissions>)->String {text(name,app)}
''' + constants + body + r'''
}
fn command(run:fn(&[String])->i32,args:&[&str],code:i32,expected:&str)->usize {
    let input:Vec<String>=args.iter().map(|s|s.to_string()).collect();
    COST.store(usize::MAX,Relaxed);
    FRESH.store(0,Relaxed);
    assert_eq!(run(&input),code,"{args:?}");
    TRACE.with(|t|assert_eq!(t.take(),expected,"{args:?}"));
    COST.load(Relaxed)
}
fn main(){
''' + case + "\n}")


class PermissionsText(unittest.TestCase):
    def test_rows(self):
        check(r'''
    let rows=vec![("a".into(),None),("android.permission.POST_NOTIFICATIONS".into(),Some(Decision::Allow)),
        ("ç".into(),Some(Decision::Deny)),("d".into(),Some(Decision::DenyOnce))];
    let line="  sem escolha  a\n  permitir     android.permission.POST_NOTIFICATIONS  (bloqueado nos Ajustes do macOS)\n  negar        ç\n  negar 1×     d\n";
    assert_eq!(cli::render("p",&app(false,rows.clone())),format!("p\n{}",line.replace("  (bloqueado nos Ajustes do macOS)","")));
    assert_eq!(cli::render("p",&app(false,vec![])),"p  nenhuma permissão de runtime\n");
    for bad in [Err(io::Error::other("x")),Ok(AppPermissions{notices_blocked:true,requests:Err(io::Error::other("x"))})] {
        assert_eq!(cli::render("p",&bad),"p  indisponível (x)\n");
    }
    let mut costs=vec![];
    for n in [1,16] {
        let input=app(true,rows.iter().cycle().take(4*n).cloned().collect());
        FRESH.store(0,Relaxed);
        let actual=cli::render("p",&input);
        let cost=FRESH.load(Relaxed);
        assert_eq!(actual,format!("p\n{}",line.repeat(n)));
        costs.push(cost);
    }
    eprintln!("fresh 4/64 rows {costs:?}");
    assert_eq!(costs,[1,1]);
''')

    def test_listing(self):
        check(r'''
    let mut costs=vec![];
    let mut list=|args:&[&str],code,expected:&str|costs.push(command(cli::list,args,code,expected));
    list(&[],0,"false None|p  nenhuma permissão de runtime\n");
    list(&["--json"],0,"false None|JSON\n");
    list(&["--json","--icons"],0,"true None|JSON\n");
    list(&["--package","P"],0,"false Some(\"P\")|p  nenhuma permissão de runtime\n");
    list(&["--package","--json","--json"],0,"false Some(\"--json\")|JSON\n");
    list(&["--package","P","--json","--icons"],0,"true Some(\"P\")|JSON\n");
    list(&["--package","missing"],1,"false Some(\"missing\")|err list permissions: pacote não encontrado: missing\n");
    list(&["--package","bad"],1,"false Some(\"bad\")|err list permissions: unreadable\n");
    for args in [&["--package"][..],&["--icons"],&["--package","p","--icons"],&["--json","--package","p"],
                 &["--json","--icons","--icons"],&["--package","p","--package","q"]] {
        list(args,2,"usage aether list permissions [--package <pacote>] [--json [--icons]]");
    }
    eprintln!("list {costs:?}");
    assert!(costs.iter().all(|&n|n==0));
''')

    def test_decisions(self):
        check(r'''
    let mut costs=vec![];
    let ok="p · escolha gravada. Um app aberto recebe o que foi permitido quando pedir de novo, e perde o que foi negado ao reabrir\n";
    for args in [&[][..],&["deny"],&["allow","p"],&["reset","p"],&["deny-once","p","camera"]] {
        costs.push(command(cli::decide,args,2,"usage aether permission <allow|deny|reset> <pacote> <permissão...>"));
    }
    for (action,decision) in [("allow","Some(Allow)"),("deny","Some(Deny)"),("reset","None")] {
        costs.push(command(cli::decide,&[action,"p","a"],0,&format!("p [\"a\"] {decision}|{ok}")));
    }
    costs.push(command(cli::decide,&["deny","bad","a"],1,"bad [\"a\"] Some(Deny)|err permission: locked\n"));
    let many=command(cli::decide,&["reset","p","ç","a","ç"],0,&format!("p [\"ç\", \"a\", \"ç\"] None|{ok}"));
    eprintln!("usage/single {costs:?} multiple {many}");
    assert!(costs.iter().all(|&n|n==0));
    assert!(many<=1);
''')
