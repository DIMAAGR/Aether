"""Explicit next-profile dispatch. Only the synthetic Core observes arguments."""
import contextlib
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from .selecao import ROOT

CLI = ROOT / "src/interfaces/cli"
PACKAGE = "private.synthetic"


def fixture():
    cli = (CLI / "mod.rs").read_text()
    fast = cli[cli.index("// Fast paths"):cli.index("let mut translated = false;")]
    fast = fast[:fast.rindex('#[cfg(feature = "keystore")]')]
    profile = (CLI / "profile/mod.rs").read_text().splitlines()
    # Retain both cfg gates from the actual profile facade. No lab parser or
    # app launcher can be reached by the new command in this instrument.
    exports = "\n".join(
        profile[i - 1] + "\n" + line for i, line in enumerate(profile)
        if line == "mod next;" or " use next::" in line
    )
    return HEADER + exports + r"""
            }
            fn run_profile_request(value:&i32)->i32{*value}
            fn usage_error(_: &str)->i32{2}
            pub fn run()->ExitCode {
                let raw_args:Vec<String>=std::env::args().skip(1).collect();
""" + fast + r"""
                // Reaching translation is observable, even for an unknown verb.
                ExitCode::from(90)
            }
        }
    }
    fn main()->std::process::ExitCode{
        let result=interfaces::cli::run();
        let expected=usize::from(std::env::var("EXPECTED").is_ok());
        if CALLS.load(Ordering::Relaxed)!=expected {return std::process::ExitCode::from(89);}
        result
    }
"""


HEADER = r"""
#![allow(dead_code, unused_imports, unused_variables)]
extern crate self as aether;
use std::sync::atomic::{AtomicUsize,Ordering};
static CALLS:AtomicUsize=AtomicUsize::new(0);
pub mod activity {
    use super::*;
    use std::io::{self,ErrorKind};
    #[derive(Clone, Copy)]
    pub enum ProfileMode {Aggregate,Detailed,Trace}
    #[derive(Clone, Copy)]
    pub enum NextProfile {Arm(ProfileMode),Status,Cancel}
    pub fn profile_next(package:&str, command:NextProfile)->io::Result<Option<ProfileMode>> {
        assert_eq!(CALLS.fetch_add(1,Ordering::Relaxed),0);
        assert_eq!(package,"private.synthetic");
        let actual=match command {
            NextProfile::Arm(ProfileMode::Aggregate)=>"arm",
            NextProfile::Arm(ProfileMode::Detailed)=>"deep",
            NextProfile::Arm(ProfileMode::Trace)=>panic!(),
            NextProfile::Status=>"status",
            NextProfile::Cancel=>"cancel",
        };
        assert_eq!(actual,std::env::var("EXPECTED").unwrap());
        match std::env::var("RESPONSE").unwrap().as_str() {
            "off"=>Ok(None),
            "aggregate"=>Ok(Some(ProfileMode::Aggregate)),
            "detailed"=>Ok(Some(ProfileMode::Detailed)),
            "trace"=>Ok(Some(ProfileMode::Trace)),
            "unsupported"=>Err(io::Error::new(ErrorKind::Unsupported,"hidden-error")),
            "denied"=>Err(io::Error::new(ErrorKind::PermissionDenied,"hidden-error")),
            _=>panic!()
        }
    }
}
mod interfaces {
    pub mod cli {
        use std::process::ExitCode;
        use natural::explain;
        const USAGE:&str="legacy";
        const RUNNER_MODE:&str="__runner";
        mod exit {pub const OK:i32=0;pub const USAGE:i32=2;pub const REJECTED:i32=3;pub const HOST:i32=4;}
        mod call {pub fn run_as_runner(_: &[String])->i32{91}}
        mod completion {
            pub fn complete_command(_: &[String])->i32{92}
            pub fn run(_: &[String])->i32{93}
        }
        mod natural {
            pub fn explain(_: &[String])->Result<String,String>{Ok("ok".into())}
            pub mod examples {
                pub const NATURAL_OVERVIEW:&str="legacy";
                pub fn topic(_:Option<&str>)->Option<&'static str>{None}
            }
        }
        #[cfg(feature="keystore")]
        mod profile {
            pub fn parse_profile_command(_: &[String])->Result<i32,String>{Ok(94)}
            pub fn parse_run_command(_: &[String])->Result<Option<i32>,String>{Ok(Some(95))}
"""


@contextlib.contextmanager
def command(telemetry=True):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "pilot.rs").write_text(fixture())
        target = root / "interfaces/cli/profile"
        target.mkdir(parents=True)
        source = CLI / "profile/next.rs"
        if source.exists():
            (target / "next.rs").write_bytes(source.read_bytes())
        flags = ["--cfg", 'feature="keystore"']
        if telemetry:
            flags.extend(["--cfg", 'feature="telemetry"'])
        subprocess.run(["rustc", "--edition", "2024", "pilot.rs", *flags], cwd=root, check=True)

        def invoke(*args, expected=None, response="off", broken=False):
            env = dict(os.environ, RESPONSE=response)
            env.pop("EXPECTED", None)
            if expected is not None:
                env["EXPECTED"] = expected
            # Close the read end before spawn, so a write fails deterministically.
            with contextlib.ExitStack() as stack:
                output = subprocess.PIPE
                if broken:
                    reader, writer = os.pipe()
                    os.close(reader)
                    stack.callback(os.close, writer)
                    output = writer
                return subprocess.run(["./pilot", *args], cwd=root, env=env,
                                      stdout=output,
                                      stderr=subprocess.PIPE, timeout=5)

        yield invoke


class ProfileNextCli(unittest.TestCase):
    def test_dispatch(self):
        with command(False) as run:
            self.assertEqual(run("profile-next", "status", PACKAGE).returncode, 90)
            self.assertNotIn(b"profile-next", run("help").stdout)
        with command() as run:
            for verb, code in (("__runner", 91), ("__complete", 92), ("completion", 93),
                               ("profile", 94), ("run", 95), ("profile-nextx", 90), ("open", 90)):
                self.assertEqual(run(verb, "profile-next").returncode, code)
            self.assertIn(b"profile-next", run("help").stdout)
            self.assertEqual(run("profile-next", "status", PACKAGE, expected="status").returncode, 0)

    def test_grammar(self):
        with command() as run:
            for args in [(), ("arm",), ("arm", ""), ("arm", "--deep"), ("arm", "--deep", PACKAGE),
                         ("arm", PACKAGE, "--deep", "--deep"), ("arm", PACKAGE, "--trace"),
                         ("cancel", PACKAGE, "--deep"), ("status", PACKAGE, "--deep"),
                         ("status", PACKAGE, "extra"), ("show", PACKAGE), ("ARM", PACKAGE),
                         ("cancel",), ("status", "-x"), ("arm", PACKAGE, "--json")]:
                answer = run("profile-next", *args)
                self.assertEqual((answer.returncode, answer.stdout), (2, b""), args)
                self.assertTrue(answer.stderr)
                self.assertNotIn(PACKAGE.encode(), answer.stderr)

    def test_states(self):
        with command() as run:
            for verb, tail, expected, state in [
                ("arm", [], "arm", "aggregate"), ("arm", ["--deep"], "deep", "detailed"),
                ("cancel", [], "cancel", "off"), ("status", [], "status", "off"),
                ("status", [], "status", "aggregate"), ("status", [], "status", "detailed"),
            ]:
                answer = run("profile-next", verb, PACKAGE, *tail, expected=expected, response=state)
                line = ('{"state":"' + state + '"}\n').encode()
                self.assertEqual((answer.returncode, answer.stdout, answer.stderr), (0, line, b""))

    def test_inconsistent(self):
        with command() as run:
            for verb, tail, expected, rejected in [
                ("arm", [], "arm", ["detailed", "off", "trace"]),
                ("arm", ["--deep"], "deep", ["aggregate", "off", "trace"]),
                ("cancel", [], "cancel", ["aggregate", "detailed", "trace"]),
                ("status", [], "status", ["trace"]),
            ]:
                for state in rejected:
                    with self.subTest(command=expected, state=state):
                        answer = run("profile-next", verb, PACKAGE, *tail, expected=expected, response=state)
                        self.assertEqual((answer.returncode, answer.stdout), (4, b""))
                        self.assertTrue(answer.stderr)
                        self.assertNotIn(PACKAGE.encode(), answer.stderr)

    def test_privacy(self):
        with command() as run:
            for response, code in [("denied", 3), ("unsupported", 4), ("trace", 4), ("off", 4)]:
                failed = response == "off"
                answer = run("profile-next", "cancel", PACKAGE, expected="cancel",
                             response=response, broken=failed)
                self.assertEqual(answer.returncode, code)
                self.assertFalse(answer.stdout)
                self.assertTrue(answer.stderr)
                self.assertNotIn(PACKAGE.encode(), answer.stderr)
                self.assertNotIn(b"hidden-error", answer.stderr)
