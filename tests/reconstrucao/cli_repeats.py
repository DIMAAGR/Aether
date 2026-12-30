"""AET-245, AET-252. The command line answers each question in one place."""
import json
import re
import unittest

from .cli_language import display, module, startup_module
from .selecao import ROOT, function, pilot

CLI = ROOT / "src/interfaces/cli"
VALIDATION = "natural/validation.rs"


def documented():
    """The invocations that the usage text and the profile topic give."""
    usage = (CLI / "mod.rs").read_text().split('const USAGE: &str = "', 1)[1].split('";', 1)[0]
    topic = (CLI / "natural/examples.rs").read_text().split('Some("profile") => "', 1)[1].split('",\n', 1)[0]
    return usage, topic


DISPLAY = "extern crate self as aether;\n" + display()
REQUEST = DISPLAY + r'''
mod interfaces { pub mod cli {
#[path=NATURAL] pub mod natural;
pub mod profile {
#[path=OPTIONS] pub mod options;
#[path=REQUEST] pub mod request;
pub(crate) use options::ProfileOptions; pub(crate) use request::*;
}}}
use interfaces::cli::profile::*;
/// Every way to take or leave the optional groups of a line of help.
fn expand(line:&str)->Vec<String>{
    let Some(open)=line.find('[') else {return vec![line.into()]};
    let close=open+line[open..].find(']').unwrap();
    let mut out=vec![];
    for choice in std::iter::once("").chain(line[open+1..close].split(" | ")) {
        out.extend(expand(&format!("{}{choice}{}",&line[..open],&line[close+1..])));
    }
    out
}
fn check(line:&str)->usize{
    let lines=expand(line);
    for command in &lines {
        let words=command.split_whitespace().map(String::from).collect::<Vec<_>>();
        assert_eq!(words[0],"run");
        let Ok(Some(ProfileRequest::Core(request)))=parse_run_command(&words[1..])
            else {panic!("not a Core request: {command}")};
        assert_eq!(request.scope.is_some(),command.contains("--profile-scope"));
        assert_eq!(request.min_duration_ns,command.contains("--profile-min-duration").then_some(2_000_000));
        assert_eq!(request.mode==ProfileMode::Trace,command.contains("--trace"));
        assert_eq!(request.mode==ProfileMode::Detailed,command.contains("--deep"));
        // These are the choices that the Core refuses, so no line may offer them.
        assert!(request.metrics.is_empty() && request.out_path.is_none());
        assert_ne!(request.format,Some(Format::Html));
    }
    lines.len()
}
'''


class Help(unittest.TestCase):
    def test_core_options(self):
        names = {"NATURAL": "natural/mod.rs", "OPTIONS": "profile/options.rs", "REQUEST": "profile/request.rs"}
        source = REQUEST
        for key, name in names.items():
            source = source.replace(f"#[path={key}]", f"#[path={json.dumps(str(CLI / name))}]")
        checks = ""
        for text in documented():
            lines = re.findall(r"^ +aether (run [^\n]*--profile-source core.*)$", text, re.M)
            self.assertEqual(len(lines), 1, "the help does not name the Core options")
            line = " ".join(lines[0].split())
            for option in ("--trace", "--deep", "--profile-scope package", "--profile-min-duration"):
                self.assertIn(option, line)
            line = re.sub(r" \(build [^)]*\)$", "", line)
            line = re.sub(r"^run <[^>]*>", "run app", line).replace("<N>ns|us|ms|s", "2ms")
            line = line.replace("systemserver|hybrid|quickcore", "hybrid")
            self.assertNotRegex(line, "[<>]")
            checks += f"assert!(check({json.dumps(line)})>=12);\n"
        pilot(source + "fn main(){\n" + checks + "}")


class Dispatch(unittest.TestCase):
    def test_early_verbs_have_one_route(self):
        # The raw verb decides these. A translation never turns into them.
        run = function((CLI / "mod.rs").read_text(), "run")
        self.assertEqual(run.count("call::run_as_runner("), 1)
        self.assertEqual(run.count("natural::examples::NATURAL_OVERVIEW"), 1)
        pilot(DISPLAY + module("natural", "natural/mod.rs") + r'''
fn main(){
    let words=|s:&str|s.split_whitespace().map(String::from).collect::<Vec<_>>();
    for verb in ["help","--help","-h","__runner"] {
        for tail in [""," run"," for app with logs"," run app on quickcore"] {
            assert_eq!(natural::translate(&words(&format!("{verb}{tail}"))).unwrap(),None);
        }
    }
    for (command,verb) in [
        ("run help with logs","run"),("open help on quickcore","open"),("benchmark help","run"),
        ("stop help in environment help","stop"),("show information about help","resolve"),
        ("list installed apps as json","list"),("allow camera for help","permission"),
        ("reset environment help","env"),("set display zoom to 100","display"),
        ("disable microg","microg"),("remove account help from help","accounts"),
        ("install help with preview","install"),("check help before install","install"),
        ("check policy for run of help","policy"),("verify help","install"),
        ("uninstall help with preview","uninstall"),("inspect help with signature","inspect"),
        ("diagnose help","doctor"),("call help help for 2 seconds","call"),
        ("test help with watch","test"),("activity run help in environment help","activity"),
        ("show dashboard for run help","dashboard"),
    ] {
        assert_eq!(natural::translate(&words(command)).unwrap().unwrap().argv[0],verb,"{command}");
    }
}''')


class Limits(unittest.TestCase):
    def test_one_owner(self):
        """Hold and package source keep their bounds in every parser."""
        launch = (CLI / "launch.rs").read_text()
        root = (CLI / "mod.rs").read_text()
        activity = root[root.index('[flag, seconds] if flag == "--hold"'):]
        activity = activity[activity.index("match "):activity.index("},\n                        _ =>") + 1]
        activity = activity.replace("return ExitCode::from(", "return Err(").replace(" as u8,", ",")
        shape = launch[launch.index("struct Launch<'a>"):].split("\n}", 1)[0] + "\n}"
        methods = "\n".join(function(launch, n) for n in ("parse_launch", "parse_install_options"))
        pilot(module("validation", VALIDATION).replace("] mod", "] pub mod") + r'''
extern crate self as aether;
''' + display() + r'''pub mod natural {pub use crate::validation;}
pub mod activity {
    pub enum Environment<'a>{Named(&'a str),Disposable}
    #[derive(Clone,Copy)] pub struct Regime;
    impl Regime{pub fn parse(_: &str)->Option<Self>{Some(Self)}}
    pub enum LaunchLogs{Full,Off,Terminal,Only{err:bool,warn:bool,policy:bool},
        TerminalOnly{err:bool,warn:bool,policy:bool}}
    #[derive(Default)] pub struct InstallOptions{pub allow_update:bool,pub confirmed:Option<String>,
        pub install_source:Option<ManifestInstallSource>}
    pub struct ManifestInstallSource{pub initiating:Option<String>,pub installing:Option<String>,
        pub update_owner:Option<String>,pub originating:Option<String>,pub package_source:i32}
}
fn default_launch_regime()->activity::Regime{activity::Regime}
fn usage_error(_: &str)->i32{2}
''' + "".join(re.findall(r"^use super::natural::validation::.*;\n", launch, re.M)).replace("super", "crate")
              + (shape + methods).replace("pub(super) ", "")
              + "\nfn activity_hold(seconds:&str)->Result<u16,i32>{Ok(" + activity + r''')}
fn main(){
    let args=|v:&[&str]|v.iter().map(|s|s.to_string()).collect::<Vec<_>>();
    for text in ["","0","1","+1","01","300","301","65535","65536","65837","4294967297","-1","1.5"," 1"] {
        let expected=text.parse::<u32>().ok().filter(|n|(1..=300).contains(n));
        let launch=args(&["app","--hold",text]);
        assert_eq!(parse_launch(&launch).map(|l|u32::from(l.hold)),expected,"{text:?}");
        assert_eq!(activity_hold(text).ok().map(u32::from),expected,"{text:?}");
        if let Ok(n)=text.parse::<u32>() {
            assert_eq!(validation::check_hold_seconds(n).ok().map(u32::from),expected);
        }
    }
    assert_eq!(validation::check_hold_seconds(301).unwrap_err(),
        "duration must be between 1 and 300 seconds (got 301)");
    for text in ["-1","0","+5","5","6","2147483648","x",""] {
        let expected=text.parse::<i32>().ok().filter(|n|(0..=5).contains(n));
        let install=args(&["--yes","--package-source",text,"a.apk"]);
        let parsed=parse_install_options(&install).map(|(_,o)|o.install_source.unwrap().package_source);
        assert_eq!(parsed,expected,"{text:?}");
        assert_eq!(validation::check_package_source(text).ok(),expected,"{text:?}");
    }
    assert_eq!(validation::check_package_source("6").unwrap_err(),"package source out of range `6` (expected 0..=5)");
}''')
        written = [text.count("..=300") for text in (methods, activity)]
        self.assertEqual(written, [0, 0])
        self.assertNotIn("0..=5", methods)


SWAP = r"""
    static CALLS:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
    // The last look at the block is the one whose result is written.
    if CALLS.fetch_add(1,std::sync::atomic::Ordering::SeqCst)==LAST {
        std::fs::rename(".bashrc","original").unwrap();
        std::fs::write(".bashrc",b"second\n").unwrap();
    }
"""


class Startup(unittest.TestCase):
    def test_removal(self):
        pilot(startup_module() + r"""
fn exercise(){
    use std::{fs,os::unix::fs::{symlink,MetadataExt,PermissionsExt}};
    let bash=target_path("bash").unwrap().0;
    let zsh=target_path("zsh").unwrap().0;
    let absent=format!("no managed completion block found in {}",bash.display());
    assert_eq!(uninstall("bash").unwrap(),"completion not installed for bash");
    // A profile without the block needs no permission to write.
    fs::write(&bash,"alias a=b\n").unwrap();
    fs::set_permissions(&bash,fs::Permissions::from_mode(0o400)).unwrap();
    assert_eq!(uninstall("bash").unwrap(),absent);
    fs::set_permissions(&bash,fs::Permissions::from_mode(0o600)).unwrap();
    install("bash").unwrap();
    let node=fs::metadata(&bash).unwrap().ino();
    assert_eq!(uninstall("bash").unwrap(),format!("completion removed for bash: {}",bash.display()));
    assert_eq!(fs::read_to_string(&bash).unwrap(),"alias a=b\n");
    assert_eq!(fs::metadata(&bash).unwrap().ino(),node);
    assert_eq!(uninstall("bash").unwrap(),absent);
    fs::write("local","preserve\n").unwrap();
    symlink("local",&zsh).unwrap();
    install("zsh").unwrap();
    uninstall("zsh").unwrap();
    assert!(zsh.is_symlink());
    assert_eq!(fs::read_to_string("local").unwrap(),"preserve\n");
}
}""")

    def test_removal_replacement(self):
        source = startup_module()
        marker = "fn strip_block(existing: &str) -> Option<String> {"
        self.assertEqual(source.count(marker), 1)
        looks = 2 if "fn open_profile(" in source else 1
        swap = SWAP.replace("LAST", str(looks - 1))
        pilot(source.replace(marker, marker + swap) + r"""
fn exercise(){
    let bash=target_path("bash").unwrap().0;
    std::fs::write(&bash,format!("first\n{BEGIN}\nx\n{END}\n")).unwrap();
    let result=uninstall("bash");
    assert_eq!(std::fs::read(&bash).unwrap(),b"second\n","replacement overwritten");
    assert!(result.is_err());
}
}""")
