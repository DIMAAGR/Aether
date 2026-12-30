"""AET-247. Count work on the two sides of permission listing."""
import unittest

from .selecao import ROOT, function
from .constant_modules import pilot

CORE = ROOT / "src/core/app/activity/visual/permission_choices.rs"
PKG = ROOT / "src/subsystems/android/package"


class Query(unittest.TestCase):
    def test_filter_before_apk(self):
        source = CORE.read_text()
        listing = source[source.index("pub fn list_permissions("):source.index("/// Record one answer")]
        if "fn list_permissions_for(" not in source:
            listing += """
fn list_permissions_for(icons:bool, target:Option<&str>) -> io::Result<Vec<(String, io::Result<AppPermissions>)>> {
    // Original CLI filter, after the full query.
    Ok(list_permissions(icons)?.into_iter().filter(|(name,_)|
        target.is_none_or(|raw| name.eq_ignore_ascii_case(raw)
        || (raw.eq_ignore_ascii_case("alias") && name=="a.package"))).collect())
}
"""
        pilot(r'''
use std::{io,sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static OPENS:AtomicUsize=AtomicUsize::new(0);
pub struct AppPermissions(bool);
struct AdmittedApp;
impl AdmittedApp {
    fn all()->impl Iterator<Item=Self>{std::iter::once(Self)}
    fn stem(self)->&'static str{"Alias"}
    fn package(self)->&'static str{"a.package"}
}
impl Copy for AdmittedApp {}
impl Clone for AdmittedApp { fn clone(&self)->Self{*self} }
fn container_states()->io::Result<Vec<(String,())>> {
    Ok(["a.package","alias","broken","third"].map(|name|(name.into(),())).into())
}
fn describe(name:&str, icons:bool)->io::Result<AppPermissions>{
    OPENS.fetch_add(1,Relaxed);
    if name=="broken"{Err(io::ErrorKind::InvalidData.into())}else{Ok(AppPermissions(icons))}
}
''' + listing + r'''
fn main(){
    let mut costs=Vec::new();
    for (raw, names) in [
        ("A.PACKAGE",vec!["a.package"]), ("aliAS",vec!["a.package","alias"]),
        ("third",vec!["third"]), ("broken",vec!["broken"]), ("missing",vec![])
    ]{
        OPENS.store(0,Relaxed);
        let result=list_permissions_for(true, Some(raw)).unwrap();
        assert_eq!(result.iter().map(|v| v.0.as_str()).collect::<Vec<_>>(),names);
        for (name,details) in result {
            match details { Ok(a)=>assert!(a.0), Err(_)=>assert_eq!(name,"broken") }
        }
        costs.push(OPENS.load(Relaxed));
    }
    assert_eq!(list_permissions(false).unwrap().len(),4);
    assert_eq!(costs,[1,2,1,1,0]);
}
''')

    def test_label_only(self):
        src = (PKG / "icon/metadata.rs").read_text()
        # Only the label/table gate is instrumented. Drawing is replaced
        # by a counter. The conversion of XML and PNG has separate tests.
        fragment = src[src.index("    let attrs = manifest"):src.index("    // An unsupported drawable")]
        call = "DRAW.fetch_add(1,Relaxed);"
        pilot(r'''
use std::{io::{self, ErrorKind::InvalidData}, sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static READ:AtomicUsize=AtomicUsize::new(0);
static DRAW:AtomicUsize=AtomicUsize::new(0);
use crate::core::constants::android::apk::RESOURCES_ENTRY;
use crate::core::constants::android::manifest::LABEL;
const MAX_ENTRY_SIZE:u64=1024;
enum Value{Reference(u32),Str(String)}
struct Declared{application:Option<Vec<Value>>}
struct Manifest{declared:Declared}
use crate::core::constants::android::manifest::AndroidAttr;
mod manifest{
    use super::*;
    pub(super) fn find(attrs:&[Value],_:AndroidAttr)->Option<&Value>{attrs.first()}
}
fn resolve(_:&[u8],id:u32)->io::Result<Value>{
    assert_eq!(id,1);Ok(Value::Str("resolved".into()))
}
fn fields(label:Value, icons:bool)->io::Result<(Option<String>,Option<()>)>{
    let manifest=Manifest{declared:Declared{application:Some(vec![label])}};
    let read=|name:&str,limit:u64|->io::Result<Vec<u8>>{
        assert_eq!((name,limit),("resources.arsc",MAX_ENTRY_SIZE));
        READ.fetch_add(1,Relaxed);Ok(vec![1])
    };
''' + fragment + call + r'''
    Ok((label,Some(())))
}
fn main(){
    let mut costs=Vec::new();
    for (v,icons,label) in [
        (Value::Str("literal".into()),false,"literal"),
        (Value::Reference(1),false,"resolved"),
        (Value::Str("literal".into()),true,"literal"),
        (Value::Reference(1),true,"resolved")
    ]{
        assert_eq!(fields(v,icons).unwrap().0.as_deref(),Some(label));
        costs.push((READ.swap(0,Relaxed), DRAW.swap(0,Relaxed)));
    }
    assert_eq!(costs,[(0,0),(1,0),(1,1),(1,1)]);
}
''')
        self.assertIn("fn launcher_fields(", src)

    def test_receipt_and_archive_reuse(self):
        app = CORE.read_text()
        inventory = (PKG / "inspection/inventory.rs").read_text()
        for name in ["describe", "decide_permissions"]:
            body = function(app.replace("pub fn decide_permissions", "fn decide_permissions"), name)
            self.assertIn("stored_with_digest(name)?", body)
            self.assertNotIn("package::inspect(&bytes)", body)
        self.assertIn("package::inspect_permissions(", app)
        method = function(inventory, "inspect_permissions")
        self.assertIn("Some(digest)", method)
        self.assertIn("inspect_internal(", method)
        self.assertIn("launcher_fields(", method)
        self.assertNotIn("ZipArchive::parse(", method)
        self.assertNotIn("manifest::parse(", method)
        self.assertIn("whole_manifest(&archive, &mut budget)?", inventory)
        self.assertIn("archive.read_stream(", inventory)
