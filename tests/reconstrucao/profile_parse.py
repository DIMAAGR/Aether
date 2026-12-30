"""AET-245. Count extension scans at the CLI boundary, before launch or lab work."""
import json
import unittest

from .cli_language import display
from .selecao import ROOT, pilot

CLI = ROOT / "src/interfaces/cli"


def cut(source, begin, end):
    start = source.index(begin)
    return source[start:source.index(end, start)]


def instrument(cases):
    cli = (CLI / "mod.rs").read_text()
    launch = (CLI / "launch.rs").read_text()
    request = (CLI / "profile/request.rs").read_text()
    # Count calls at the request boundary while using the real shared predicate.
    request = request.replace("use crate::interfaces::cli::natural::{self, vocabulary::is_extension};",
                              "use crate::interfaces::cli::natural;\n"
                              "fn is_extension(s:&str)->bool{natural::vocabulary::is_extension(s)}")
    for name, counter in [("is_extension", "TOKENS"), ("split", "SCANS")]:
        marker = f"fn {name}("
        if request.count(marker) != 1:
            raise AssertionError(marker)
        position = request.index("{", request.index(marker)) + 1
        request = (request[:position] + f"\ncrate::{counter}.fetch_add(1, std::sync::atomic::Ordering::Relaxed);"
                   + request[position:])

    # Preserve both dispatch decisions and the real translation. Only the
    # handlers after classification are replaced. This is the keystore path.
    first = cut(cli, 'if matches!(verb, Some("profile" | "run"))', 'if matches!(verb, Some("-h"')
    translate = cut(cli, 'let args: Vec<String> = match natural::translate', 'let code = match args.')
    dispatch = cut(cli, 'Some("run" | "open"', '#[cfg(feature = "keystore")]')
    header = cut(launch, "fn visual(", "    const HELP:")
    second = cut(launch, '("run", args) => {', '// Strip optional')
    provenance = cut(cli, 'println!("{USAGE}', "let args: Vec<String>").split("return ExitCode::from(exit::OK as u8);", 1)[1]
    provenance = provenance[provenance.index("}") + 1:]
    route = ("""
fn invoke(raw_args:Vec<String>)->ExitCode {
    let entry=Ok(0);
    let verb=raw_args.first().map(String::as_str);
""" + first + provenance + translate + """
    let code=match args.first().map(String::as_str) {
""" + dispatch + """
        _ => panic!("expected run"),
    };
    code as u8
}
""" + header + """
    let _=entry;
    match (action,args) {
""" + second + """
            0
        }
        _ => panic!("unexpected action"),
    }
}
""").replace('#[cfg(feature = "keystore")]', '')
    paths = [json.dumps(str(CLI / path)) for path in ("natural/mod.rs", "profile/options.rs")]
    pilot("extern crate self as aether;\n" + display() + """
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static SCANS:AtomicUsize=AtomicUsize::new(0);
static TOKENS:AtomicUsize=AtomicUsize::new(0);
mod interfaces {pub mod cli {
""" + f"#[path={paths[0]}] pub mod natural;\n" + """
mod profile {
""" + f"#[path={paths[1]}] pub mod options;\n" + """
    pub(crate) use options::ProfileOptions;
    pub(crate) use request::*;
    mod request {
""" + request + """
    }
}
""" + route + HARNESS + "\npub fn run(){\n" + cases + "\n}\n}}\nfn main(){interfaces::cli::run()}")


HARNESS = r"""
use super::super::{SCANS,TOKENS,Relaxed};
use profile::{ProfileOptions,ProfileRequest};
type ExitCode=u8;
type Receipt=Result<Option<ProfileRequest>,String>;
thread_local! {
    static RECEIPT:std::cell::RefCell<Receipt>=std::cell::RefCell::new(Ok(None));
}
fn run_profile_request(request:&ProfileRequest)->i32 {
    assert_eq!(RECEIPT.replace(Ok(Some(request.clone()))),Ok(None));
    1
}
fn usage_error(message:&str)->i32 {
    assert_eq!(RECEIPT.replace(Err(message.into())),Ok(None));
    2
}

// Old composition for comparison. Canonical input always requires full parsing.
fn reference(raw:&[String])->Receipt {
    if raw[0]=="profile" { return profile::parse_profile_command(&raw[1..]).map(Some); }
    if raw[0]=="run" {
        if let Some(intent)=profile::parse_run_command(&raw[1..])? {return Ok(Some(intent));}
    }
    let canonical=natural::translate(raw)?;
    let args=canonical.as_ref().map_or(raw,|t|&t.argv);
    ProfileOptions::parse_run_args(&args[1..])
}
fn check(line:&str,kind:&str,scans:usize,visits:Option<usize>)->Receipt {
    let raw=line.split_whitespace().map(String::from).collect::<Vec<_>>();
    let expected=reference(&raw);
    SCANS.store(0,Relaxed);
    TOKENS.store(0,Relaxed);
    invoke(raw);
    let actual=RECEIPT.replace(Ok(None));
    let status=match &actual {
        Ok(None)=>"none",
        Ok(Some(ProfileRequest::Lab(_)))=>"lab",
        Ok(Some(ProfileRequest::Core(_)))=>"core",
        Err(message)=>{assert!(!message.contains("PRIVATE_MARKER")); "error"}
    };
    assert_eq!(status,kind,"{line}");
    assert_eq!(actual,expected,"{line}");
    let count=SCANS.load(Relaxed);
    let tokens=TOKENS.load(Relaxed);
    println!("{kind} scans={count} visits={tokens}");
    assert_eq!(count,scans,"{line}");
    if let Some(n)=visits { assert_eq!(tokens,n,"{line}"); }
    actual
}
"""


class ProfileParse(unittest.TestCase):
    def test_scan_budget(self):
        instrument(r"""
    for (line,kind) in [
        ("run vlc --regime quickcore","none"),
        ("run vlc --bench --repeat 3","none"),
        ("run vlc --profile --focus mem,cpu","lab"),
        ("run vlc --profile --focus wrong","error"),
        ("run vlc --profile --out --trace-like","lab"),
        ("run vlc --profile-source-extra lab --profile","error"),
        ("run vlc --trace-like","none"),
        ("run","none"),
    ] {
        let _=check(line,kind,1,Some(line.split_whitespace().count()-1));
    }
""")

    def test_dispatch_equivalence(self):
        instrument(r"""
    let natural=check("run vlc with memory profiling","lab",2,None);
    let shorthand=check("profile vlc memory","lab",1,Some(2));
    assert_eq!(natural,shorthand);
    let _=check("benchmark vlc 2 times","none",1,Some(4));
    let _=check("benchmark --trace","error",1,None);
    let explicit=check("run vlc --profile --profile-source core --json","core",1,None);
    let _=check("run vlc with profiling --profile-source core --json","error",1,None);
    assert_eq!(explicit,check("run vlc with profiling and export as json --profile-source core","core",1,None));
    assert_eq!(explicit,check("profile vlc and export as json --profile-source core","core",1,None));
    let _=check("run vlc --profile --out --trace","error",1,None);
    let _=check("run vlc --profile --profile-source lab --trace","error",1,None);
    let _=check("run vlc --profile --profile-source core --focus PRIVATE_MARKER","error",1,None);
    let _=check("run vlc --profile --profile-source core --profile-source lab","error",1,None);
    let _=check("run vlc --profile --trace --bench","error",1,None);
    let _=check("run vlc --profile-source core","error",1,None);
    let _=check("run vlc --profile --profile-source lab","lab",1,None);
    assert_eq!(natural,check("run vlc --profile --focus mem","lab",1,Some(4)));
""")
