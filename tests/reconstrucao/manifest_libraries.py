"""Exercise the real library declaration reader with counted attribute lookups."""
import unittest

from .constant_modules import pilot
from .properties_area import METER
from .selecao import PACKAGE


class ManifestLibraries(unittest.TestCase):
    def test_names_and_flags(self):
        source = PACKAGE / "manifest/libraries.rs"
        pilot(METER + r"""
mod model {
use std::io;
use std::cell::Cell;
thread_local! { static LOOKUPS: Cell<usize> = const { Cell::new(0) }; }
const NAME:u32 = 1;
const REQUIRED:u32 = 2;
enum Value { Str(String), Bool(bool) }
type Attribute = (u32,Value);
fn find(attrs:&[Attribute], key:u32) -> Option<&Value> {
    if key == REQUIRED { LOOKUPS.set(LOOKUPS.get()+1); }
    attrs.iter().find(|(k,_)| *k==key).map(|(_,v)|v)
}
#[derive(Default)]
struct Declared {
    requested_java_libraries:Vec<Vec<Attribute>>,
    provided_java_libraries:Vec<Vec<Attribute>>,
}
#[derive(Default)]
pub(crate) struct Manifest { declared:Declared }
#[derive(Debug)]
pub(crate) struct UsesJavaLibrary { name:String, required:bool }
""" + f'#[path="{source}"] mod libraries;\n' + r"""
pub fn run() {
    let name = |s:&str| (NAME, Value::Str(s.to_owned()));
    let mut manifest = Manifest::default();
    assert!(!manifest.has_requested_java_libraries());
    for i in 0..32 {
        let mut attrs = vec![name(if i%2==0 {"z.jar"} else {"a_2"})];
        if i != 30 { attrs.push((REQUIRED,Value::Bool(false))); }
        manifest.declared.requested_java_libraries.push(attrs);
    }
    let (result,cost)=super::measured(||manifest.requested_java_libraries().unwrap());
    let lookups=LOOKUPS.get();
    assert_eq!(result.iter().map(|x|(x.name.as_str(),x.required)).collect::<Vec<_>>(),
               [("z.jar",true),("a_2",false)]);
    for bad in [vec![name("")],vec![name("bad/path")],vec![name("x"),name("y")],
                vec![name("x"),(REQUIRED,Value::Str("true".into()))]] {
        manifest.declared.requested_java_libraries=vec![bad];
        assert_eq!(manifest.requested_java_libraries().unwrap_err().kind(),io::ErrorKind::Unsupported);
    }
    manifest.declared.provided_java_libraries=vec![vec![name("lib-a")],vec![name("lib-z")]];
    let provided=manifest.provided_java_library_names().unwrap();
    drop(manifest);
    assert_eq!(provided,["lib-a","lib-z"]);
    println!("required lookups={lookups} allocations={cost:?}");
    assert_eq!(lookups,32);
    assert!(cost.0<=3);
}
}
fn main() { model::run(); }
""")
