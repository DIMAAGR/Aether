"""AET-252. Distinguish raw command dispatch from the translated argument list."""
import unittest

from .selecao import ROOT, function, pilot

CLI = ROOT / "src/interfaces/cli"


class Dispatch(unittest.TestCase):
    def test_raw_verb(self):
        source = (CLI / "mod.rs").read_text()
        before, translated = source.split("let args: Vec<String> = match natural::translate(&raw_args)", 1)
        fast = before[before.index("// Fast paths"):]
        # Controlled handlers record which path ran and what tail it got.
        pilot(r'''
use std::process::ExitCode;
use natural::explain;
const RUNNER_MODE:&str="__runner";
const USAGE:&str="";
mod exit {pub const OK:i32=0;}
mod call {pub fn run_as_runner(args:&[String])->i32 {assert_eq!(args,["item"]); 1}}
mod completion {
    pub fn complete_command(args:&[String])->i32 {assert_eq!(args,["item"]); 2}
    pub fn run(args:&[String])->i32 {assert_eq!(args,["item"]); 3}
}
mod natural {
    pub fn explain(args:&[String])->Result<String,String> {
        assert_eq!(args,["item"]); Err("bad explanation".into())
    }
    pub mod examples {
        pub const NATURAL_OVERVIEW:&str="";
        pub fn topic(_:Option<&str>)->Option<&'static str>{ None }
    }
}
mod profile {
    pub fn parse_profile_command(args:&[String])->Result<i32,String> {assert_eq!(args,["item"]); Ok(5)}
    pub fn parse_run_command(args:&[String])->Result<Option<i32>,String>{
        Ok((args==["item"]).then_some(6))
    }
}
fn run_profile_request(opts:&i32)->i32{*opts}
fn usage_error(msg:&str)->i32 {assert_eq!(msg,"bad explanation"); 4}
fn invoke(raw_args:&[String])->ExitCode {
''' + fast.replace('#[cfg(feature = "keystore")]', '') + r'''
    ExitCode::from(7)
}
fn main(){
    assert_eq!(invoke(&[]),ExitCode::from(7));
    assert_eq!(invoke(&["run".into()]),ExitCode::from(7));
    for (expected,command) in ["help","__runner","__complete","completion","explain","profile","run","list"].iter().enumerate(){
        assert_eq!(invoke(&[command.to_string(),"item".into()]),ExitCode::from(expected as u8));
    }
}
''')
        self.assertIn("args.first().map(String::as_str)", translated)
        self.assertEqual(fast.count("raw_args.first()"), 1)
        self.assertNotIn("raw_args[0]", fast)

    def test_list_grammar(self):
        method = function((CLI / "natural/grammar.rs").read_text(), "is_natural")
        pilot(method + r'''
fn main() {
    for first in ["list","reset"] {
        for second in ["","installed","environments","env","accounts","environment","permissions","other"] {
            for third in ["","apps","as","for","with","permissions","bad"] {
                let args=[first,second,third].map(String::from);
                let expected=if first=="list" {
                    matches!(second,"environments"|"accounts")
                    || matches!(third,"as"|"for"|"with")
                    || (matches!(second,"installed"|"env") && third=="apps")
                } else {
                    second=="environment" || matches!(third,"for"|"with"|"permissions")
                };
                assert_eq!(is_natural(&args),expected,"{args:?}");
            }
        }
    }
    assert!(!is_natural(&[]));
    assert!(!is_natural(&["list".into()]));
    assert!(is_natural(&["list".into(),"x".into(),"y".into(),"with".into()]));
}
''')
        branch = method.split('if first == "list"', 1)[1].split('if first == "reset"', 1)[0]
        self.assertLessEqual(branch.count("args.get(1)"), 1)
        self.assertLessEqual(branch.count("args.iter()"), 1)
