"""Exercise borrowed manifest process names and global process admission."""
import unittest

from .constant_modules import pilot
from .properties_area import METER
from .selecao import ROOT


class PackageProcessNames(unittest.TestCase):
    def test_processes(self):
        base = ROOT / "src/subsystems/android/package/app_info"
        source = (base / "attributes.rs").read_text()
        body = source[source.index("fn valid_name("):source.index("pub(super) fn sdk_level(")]
        declarations = (base / "declarations.rs").read_text()
        names = declarations[declarations.index("    let task_affinity ="):
                             declarations.index("    if app.bool(false, CANT_SAVE_STATE)")]
        pilot(METER + r"""
mod process {
use std::io;
const PROCESS: usize = 0;
const TASK_AFFINITY: usize = 1;
pub(crate) struct Manifest { package: String, processes: Vec<String> }
pub(crate) struct ApplicationInfo { process_name: Option<String> }
pub(crate) struct Element<'a>([Option<&'a str>; 2]);
impl Element<'_> {
    fn text(&self, key: usize) -> io::Result<Option<&str>> {
        match self.0[key] {
            Some("@resource") => Err(io::ErrorKind::Unsupported.into()),
            value => Ok(value),
        }
    }
    fn string(&self, key: usize) -> io::Result<Option<String>> {
        Ok(self.text(key)?.map(str::to_owned))
    }
}
fn invalid(s:String) -> io::Error { io::Error::new(io::ErrorKind::InvalidData,s) }
""" + body + r"""
fn application(package: &str, app: &Element<'_>) -> io::Result<(Option<String>, String)> {
""" + names + r"""
    Ok((task_affinity, process_name))
}
pub fn run() {
    let package = "dev.test";
    let manifest = Manifest { package: package.into(), processes: vec![] };
    let app = ApplicationInfo { process_name: Some("dev.test:inherited".into()) };
    let mut costs = vec![];
    for (name, expected) in [(None,"dev.test:inherited"), (Some(""),"dev.test:inherited"),
                             (Some(":worker"),"dev.test:worker"), (Some("dev.other"),"dev.other")] {
        let row = Element([name,name]);
        let (out, cost) = super::measured(|| component_process(&manifest, &app, &row));
        assert_eq!(out.unwrap().as_deref(), Some(expected));
        let (out, both) = super::measured(|| application(package, &row));
        let (task, process) = out.unwrap();
        let actual = if matches!(name, None | Some("")) {package} else {expected};
        assert_eq!(task.as_deref(), if name == Some("") {None} else {Some(actual)});
        assert_eq!(process, actual);
        costs.push((cost.0, both.0));
    }
    for (name, kind) in [("invalid",io::ErrorKind::InvalidData),(":",io::ErrorKind::InvalidData),
                         ("@resource",io::ErrorKind::Unsupported)] {
        let row = Element([Some(name),Some(name)]);
        assert_eq!(component_process(&manifest,&app,&row).unwrap_err().kind(),kind);
        assert_eq!(application(package,&row).unwrap_err().kind(),kind);
    }
    let mut copies = 0;
    for (name, expected) in [("sYsTeM",true),("system.ui",false),("ANDROID",true),
                             ("Android.ui",true),("com.Android",true),("com.ANDROID.audio",true),
                             ("dev.AeTher",true),("DEV.AETHER.worker",true),("androidX",false),
                             ("dev.aethér",false),("androiÉ",false),("dev.other",false)] {
        let (actual, cost) = super::measured(|| reserved_global_process(package,name));
        assert_eq!(actual, expected);
        assert!(!reserved_global_process(name,name));
        copies += cost.0;
    }
    println!("component/application={costs:?} reserved={copies}");
    assert_eq!(copies,0);
    assert_eq!(costs,[(1,2),(1,1),(1,2),(1,2)]);
}
}
fn main() { process::run(); }
""")
