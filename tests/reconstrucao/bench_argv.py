"""Exercise CLI argument filtering in isolation. No benchmark or subprocess launch by the CLI."""
import re
import unittest

from .selecao import ROOT, function, pilot


def check(cases):
    source = (ROOT / "src/interfaces/cli/launch.rs").read_text()
    start = source.index("struct Launch<'a>")
    launch = source[start:source.index("\n}", start) + 2]
    launch = launch.replace("pub(super) ", "")
    rules = (ROOT / "src/interfaces/cli/natural/validation.rs").read_text()
    hold, = re.findall(r"^pub\(crate\) (const HOLD_SECONDS: .*;)$", rules, re.M)
    pilot(TYPES + "use std::ops::RangeInclusive;\n" + hold + "\n" + launch + "\n" + function(source, "strip_bench_export")
          + "\n" + function(source, "parse_launch").replace("pub(super) ", "") + VERIFY + "\nfn main(){\n" + cases + "\n}")


TYPES = r"""
use std::borrow::Cow;
mod aether { pub mod activity {
    pub enum Environment<'a> {Named(&'a str),Disposable}
    pub enum Regime { Quick }
    impl Regime {
        pub fn parse(name:&str)->Option<Self>{(name=="quickcore").then_some(Self::Quick)}
    }
    pub enum LaunchLogs {
        Full,Off,Terminal,Only{err:bool,warn:bool,policy:bool},
        TerminalOnly{err:bool,warn:bool,policy:bool}
    }
}}
fn default_launch_regime()->aether::activity::Regime{aether::activity::Regime::Quick}
"""


VERIFY = r"""
fn verify(raw:&[&str], positions:&[usize], json:bool, path:Option<usize>,
          expected:Option<(bool,Option<u16>)>){
    let args=raw.iter().map(|v|v.to_string()).collect::<Vec<_>>();
    let (flag,out,filtered)=strip_bench_export(&args);
    assert_eq!(args,raw);
    assert_eq!(flag,json);
    assert_eq!(out.as_deref(),path.map(|i|raw[i]));
    let values:&[String]=&filtered;
    assert_eq!(values.len(),positions.len());
    let mut copies=0;
    for (value,&i) in values.iter().zip(positions) {
        assert_eq!(value,raw[i]);
        if !value.is_empty() && value.as_ptr()!=args[i].as_ptr() {copies+=1;}
    }
    let launch=parse_launch(values);
    assert_eq!(launch.as_ref().map(|v|(v.bench,v.repeat)),expected,"{raw:?}");
    if let Some(v)=launch {assert_eq!(v.target,"app");}
    let path_copies=usize::from(path.is_some_and(|i| !raw[i].is_empty() &&
        out.as_deref().unwrap().as_ptr()!=args[i].as_ptr()));
    println!("args={} kept={} copies={copies} path_copies={path_copies}",raw.len(),values.len());
    assert_eq!(path_copies,0);
    if positions.windows(2).all(|w|w[1]==w[0]+1) {
        assert_eq!(copies,0);
    }
    if values.len()==args.len() {
        assert_eq!(copies,0);
        assert!(std::ptr::eq(values,args.as_slice()));
    }
}
"""


class BenchArgv(unittest.TestCase):
    def test_borrow_when_unchanged(self):
        check(r"""
    verify(&["app","--regime","quickcore","-l"], &[0,1,2,3], false,None,Some((false,None)));
    verify(&["app","--bench","--repeat","3"], &[0,1,2,3], false,None,Some((true,Some(3))));
    verify(&["app","--out","é"], &[0,1,2], false,None,None);
    verify(&["app","--json"], &[0,1], false,None,None);
    verify(&["app","--bench","--out"], &[0,1,2], false,None,None);
    verify(&["app","--repeat","1"], &[0,1,2], false,None,None);
    verify(&["app","--env","idéia"], &[0,1,2], false,None,Some((false,None)));
    verify(&[], &[], false,None,None);
""")

    def test_filter_and_errors(self):
        check(r"""
    verify(&["app","--bench","--json","--out","p á.json"], &[0,1],true,Some(4),Some((true,None)));
    verify(&["--out","é","app","--json","--bench"], &[2,4],true,Some(1),Some((true,None)));
    verify(&["app","--bench","--json","--json"], &[0,1,3],true,None,None);
    verify(&["app","--bench","--out","x","--out","y"], &[0,1,4,5],false,Some(3),None);
    verify(&["app","--bench","--out","--json"], &[0,1],false,Some(3),Some((true,None)));
    verify(&["app","--bench","--json","--out"], &[0,1,3],true,None,None);
    verify(&["app","--bench","--json","--repeat","2"], &[0,1,3,4],true,None,Some((true,Some(2))));
    verify(&["app","--bench","--json","--ephemeral"], &[0,1,3],true,None,None);
    verify(&["app","--out","--bench"], &[0],false,Some(2),Some((false,None)));
    verify(&["app","--bench","--out",""], &[0,1],false,Some(3),Some((true,None)));
""")
