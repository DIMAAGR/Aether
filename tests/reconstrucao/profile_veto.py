"""CLI dispatch through the Core selector and the real one-shot store, in a private HOME."""
import re
import sys
import unittest

from .profile_next import probe
from .selecao import ROOT, function


def check(body):
    cli = (ROOT / "src/interfaces/cli/launch.rs").read_text()
    visual = ROOT / "src/core/app/activity/visual"
    control = (visual / "control.rs").read_text()
    source = (visual / "launch.rs").read_text()
    front = (visual / "mod.rs").read_text()
    modes = front[front.index("pub enum LaunchLogs {"):].split("\n}", 1)[0] + "\n}"
    launch = cli[cli.index("struct Launch<'a>"):].split("\n}", 1)[0] + "\n}"
    arms = cli[cli.index('        ("open", args)'):cli.index('        _ => return usage_error(HELP),\n    };')]
    parser = "\n".join(function(cli, n) for n in ("parse_launch", "strip_bench_export"))
    rules = (ROOT / "src/interfaces/cli/natural/validation.rs").read_text()
    hold = "use std::ops::RangeInclusive;\n" + re.findall(
        r"^pub\(crate\) (const HOLD_SECONDS: .*;)$", rules, re.M)[0] + "\n"
    run = source[source.index("pub fn launch_in("):source.index("pub(super) fn launch_request(")]
    show = control[control.index("pub fn open_or_show("):control.index("/// Asks the open session")]
    selector = function(source, "profile_request")
    probe(BRIDGE.replace("@MODES@", modes).replace("@PARSER@", hold + launch + parser)
          .replace("@ARMS@", arms).replace("@SHOW@", show.replace('#[cfg(feature = "telemetry")]', '')).replace("@RUN@", run.replace('#[cfg(feature = "telemetry")]', ''))
          .replace("@SELECT@", selector) + body)


BRIDGE = r'''
mod bridge {
    use super::*;
    use std::time::Duration;
    pub use activity::Regime;
    pub mod activity {
        use super::*;
        mod private_files { pub(super) use super::Held; }
        #[derive(Clone,Copy,Debug,PartialEq)]
        @MODES@
        #[derive(Clone,Copy,PartialEq)]
        pub enum Environment<'a>{Installed,Named(&'a str),Disposable}
        impl Environment<'_>{
            fn mode(self,auto:bool){assert!(!auto);}
            pub fn implied(_: &str)->io::Result<Self>{Ok(Self::Installed)}
        }
        #[derive(Clone,Copy,Debug,PartialEq)]
        pub enum Regime { System }
        impl Regime{pub fn parse(_: &str)->Option<Self>{Some(Self::System)}}
        enum Window<'a>{Interactive(u16),Measure(&'a ())}
        type Mode=();
        enum Request{Show}
        fn installed(_:App)->io::Result<()>{Ok(())}
        mod package_cache {pub fn directory(_: &())->std::io::Result<()>{Ok(())}}
        mod session_control {
            use super::*;
            pub fn ask(_: &(),_:Request)->io::Result<bool>{Ok(FAULT.get()=="show")}
        }
        fn end_background(_: &())->io::Result<bool>{Ok(true)}
        @SHOW@
        @RUN@
        struct Opening<'a>{hold:Window<'a>,logs:LaunchLogs,container:bool}
        @SELECT@
        fn selection_with_data(target: &str)->io::Result<Option<(App,())>>{
            Ok(selection(target)?.map(|app|(app,())))
        }
        fn launch_request(_: &str,_:Option<(App,())>,env:Environment,_:Mode,hold:Window,logs:LaunchLogs,
                          _:Regime,profile:Option<&profiling::Ticket>)->io::Result<bool>{
            if FAULT.get()=="race" {
                FAULT.set("");
                return Err(io::ErrorKind::WouldBlock.into());
            }
            let opening=Opening{hold,logs,container:env==Environment::Installed};
            let room=Room::open(Path::new("."))?;
            let shared=Held(File::open(".")?);
            let request=profile_request(&opening,Some(&shared),profile)?;
            let dispatch=|id:Option<[u8;16]>|{
                CALLS.set(CALLS.get()+1);
                event(if id.is_some(){"dispatch"}else{"plain"});
                Ok(true)
            };
            match request {
                Some(next_profile::Request::Next(f)) =>
                    next_profile::open(&room,catalog::Entry{app:App},f,dispatch),
                None => dispatch(None),
                _=>panic!(),
            }
        }
    }
    mod aether { pub use super::activity; }
    @PARSER@
    fn default_launch_regime()->Regime{Regime::System}
    fn usage_error(_: &str)->i32{2}
    mod profile {
        pub struct ProfileOptions;
        impl ProfileOptions {
            pub fn parse_run_args(_: &[String])->Result<Option<()>,String>{panic!()}
            pub fn parse_without_extensions(_: &[String])->Result<Option<()>,String>{Ok(None)}
        }
    }
    fn run_profile_request(_:&())->i32{panic!()}
    mod bench{
        use super::*;
        use activity::LaunchLogs;
        pub fn repeat(_: &[String],n:u16)->io::Result<bool>{assert_eq!(n,2);Ok(true)}
        pub fn single(_:i64,_:&str,l:LaunchLogs,_:Regime)->io::Result<bool>{
            assert_eq!(l,LaunchLogs::Off);Ok(true)
        }
        pub fn single_json(t:i64,s:&str,l:LaunchLogs,r:Regime,_:Option<&str>)->io::Result<bool>{
            single(t,s,l,r)
        }
    }
    pub fn invoke(action:&str,raw:&str)->i32{
        let translated=false;
        let argv=raw.split_whitespace().map(String::from).collect::<Vec<_>>();
        let args=&argv[..];
        const HELP:&str="";
        let entry=Ok(0);
        let result=match(action,args){
            @ARMS@
            _=>panic!(),
        };
        assert!(result.unwrap());0
    }
}
use bridge::invoke;
profile_next("pkg",Arm(Detailed))?;
let bytes=fs::read("profile.once")?;
EVENTS.take();
'''


class ProfileVeto(unittest.TestCase):
    def test_run(self):
        check(r'''
for raw in ["pkg --no-evidence","--no-evidences pkg --hold 3"]{
    assert_eq!(invoke("run",raw),0);
    assert_eq!(EVENTS.take(),["plain"]);
    assert_eq!(fs::read("profile.once")?,bytes);
    assert!(!Path::new("profile-last.json").exists());
}
assert_eq!(DRAWS.get(),0);
assert_eq!(invoke("run","pkg"),0);
assert_eq!(EVENTS.take(),["probe","lock","auth","read","clock","remove",
                           "start","observe","dispatch","finish","report"]);
assert_eq!(CALLS.get(),3);
assert_eq!(DRAWS.get(),1);
assert_eq!(fs::read("profile-last.json")?,b"{}");
assert!(!Path::new("profile.once").exists());
''')

    def test_open(self):
        check(r'''
FAULT.set("show");
assert_eq!(invoke("open","pkg"),0);
assert!(EVENTS.take().is_empty());
for fault in ["","race"]{
    FAULT.set(fault);
    assert_eq!(invoke("open","--no-evidence pkg"),0);
    assert_eq!(EVENTS.take(),["plain"]);
    assert_eq!(fs::read("profile.once")?,bytes);
}
assert_eq!(DRAWS.get(),0);
assert_eq!(invoke("open","pkg"),0);
assert_eq!(CALLS.get(),3);
assert_eq!(DRAWS.get(),1);
assert_eq!(fs::read("profile-last.json")?,b"{}");
''')

    def test_controls(self):
        check(r'''
for raw in ["pkg --no-evidence --no-evidences","pkg --only err --no-evidence"]{
    assert_eq!(invoke("run",raw),2);
}
for suffix in [""," --json"," --repeat 2"]{
    assert_eq!(invoke("run",&format!("pkg --bench --no-evidence{suffix}")),0);
}
assert!(EVENTS.take().is_empty());
for raw in ["pkg -l --no-evidence","pkg --no-evidences -l -e","pkg -l","pkg -l --only warn"]{
    assert_eq!(invoke("run",raw),0);
    assert_eq!(EVENTS.take(),["plain"]);
}
assert_eq!(fs::read("profile.once")?,bytes);
assert_eq!(CALLS.get(),4);
assert_eq!(DRAWS.get(),0);
''')

    # Test the actual retention owner separately from the opening fixture.
    @unittest.skipUnless(sys.platform == 'darwin', 'Darwin file flags')
    def test_retention(self):
        from .retention import PILOT
        import subprocess
        import tempfile

        activity = ROOT / "src/core/app/activity"
        front = (activity / "visual/mod.rs").read_text()
        start = front.index("pub enum LaunchLogs {")
        modes = "#[derive(PartialEq,Clone,Copy)]\n" + front[start:front.index("\n}", start) + 2]
        code = PILOT[:PILOT.index("    let only =")].replace("/* MODES */", modes).replace(
            "/* MODULE */", str(activity / "diagnostics/mod.rs")) + r'''
    writeln!(host,"stopped")?;
    drop(host);
    fs::create_dir(&scratch.work)?;
    let worker=scratch.work.join("worker.stderr");
    fs::write(&worker,"error: private\n")?;
    let none=LaunchLogs::TerminalOnly {err:false,warn:false,policy:false};
    scratch.finish(dest,none,scenario=="success")?;
    assert!(root.join("host.stderr").is_file());
    assert!(!scratch.work.join("host.stderr").exists());
    assert!(!dest.exists());
    assert_eq!(fs::read_to_string(worker)?,"error: private\n");
    drop(scratch);
    assert!(!root.exists());
    Ok(())
}
'''
        with tempfile.TemporaryDirectory() as work:
            subprocess.run(["rustc", "--edition=2024", "-", "-o", "pilot"], input=code,
                           text=True, check=True, cwd=work)
            for case, reason in [("success", ""), ("failure", "stopped\n")]:
                result = subprocess.run(["./pilot", case], cwd=work, stderr=subprocess.PIPE,
                                        text=True, timeout=5)
                if result.returncode:
                    self.fail(result.stderr)
                self.assertEqual(result.stderr, reason)
