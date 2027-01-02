"""Ownership and contract checks for the three independent Package fronts."""
from hashlib import sha256
from pathlib import Path
import re
import subprocess
import tempfile
import unittest

from .selecao import PACKAGE, ROOT, pilot

CLI = ROOT / "src/interfaces/cli"
METHOD = re.compile(r"(?ms)^( *)(?:pub(?:\([^\n]*?\))? )?(fn (\w+).*?^\1\})")


class PackageFronts(unittest.TestCase):
    def module(self, path):
        self.assertTrue(path.is_file(), f"missing owner {path.name} in {path.parent.name}")
        return path.read_text()

    def split(self, name, owners, count, methods, legacy, marker, revised=()):
        folder = PACKAGE / name
        self.assertFalse(folder.with_suffix(".rs").exists(), name + " still monolithic")
        body = (folder / "mod.rs").read_bytes()
        start = body.index(marker)
        self.assertEqual(sha256(body[start:]).hexdigest(), legacy)
        front = body[:start].decode()
        sources = [front]
        for owner, entries in owners.items():
            self.assertIn(f"mod {owner};", front)
            source = self.module(folder / f"{owner}.rs")
            present = {m[3] for m in METHOD.finditer(source)}
            self.assertTrue(set(entries) <= present, (owner, present))
            sources.append(source)
        # Function visibility can change for sibling access. Freeze everything
        # from fn up to and including the closing brace, in the original scope.
        # A body revised after the move is named and has a case of its own.
        found = [m for text in sources for m in METHOD.finditer(text)]
        self.assertTrue(set(revised) <= {m[3] for m in found})
        # Require each migrated expression before comparing with the 67ed4478
        # aggregate. SearchIdentity checks the actual values of these constants.
        changes = {
            "own_user_only": (
                "use crate::core::constants::android::permission::INTERACT_ACROSS_USERS as ACROSS;",
                'const ACROSS: &str = "android.permission.INTERACT_ACROSS_USERS";'),
            "placed": ("storage_paths::SYSTEM_DATA_DIR.to_owned()", '"/data/system".to_owned()'),
            # Keep the original aggregate pinned. NullableText checks both
            # production branches against independent UTF-16 byte vectors.
            "named": (
                """\
            GET_INSTALLER_PACKAGE_NAME => {
                reply.nullable_string(package.install_source.installing_package.as_deref())
            }
            GET_INSTALL_SOURCE_INFO => {
                let src = &package.install_source;
                reply
                    .i32(1)
                    .nullable_string(src.initiating_package.as_deref())
                    .i32(-1) // initiatingPackageSigningInfo
                    .nullable_string(src.originating_package.as_deref())
                    .nullable_string(src.installing_package.as_deref())
                    .nullable_string(src.update_owner_package.as_deref())
                    .i32(src.package_source)
            }""",
                """\
            // The user opened the APK. No other app installed it.
            GET_INSTALLER_PACKAGE_NAME => match package.install_source.installing_package.as_deref()
            {
                Some(name) => reply.string(name),
                None => reply.i32(-1),
            },
            // Initiating package and its signature, originating, installing
            // and update owner packages, packageSource.
            GET_INSTALL_SOURCE_INFO => {
                let src = &package.install_source;
                let opt = |r: &mut Writer, value: Option<&str>| match value {
                    Some(name) => {
                        r.string(name);
                    }
                    None => {
                        r.i32(-1);
                    }
                };
                reply.i32(1);
                opt(&mut reply, src.initiating_package.as_deref());
                reply.i32(-1); // initiatingPackageSigningInfo
                opt(&mut reply, src.originating_package.as_deref());
                opt(&mut reply, src.installing_package.as_deref());
                opt(&mut reply, src.update_owner_package.as_deref());
                reply.i32(src.package_source)
            }"""),
            "own_searchability": ("!APPLICATION_UIDS.contains(&uid)",
                                  "!(FIRST_APPLICATION_UID..20_000).contains(&uid)"),
        } if name == "authority" else {}
        bodies = []
        for match in found:
            body, method = match[2], match[3]
            if method in revised:
                continue
            if method in changes:
                current, original = changes.pop(method)
                self.assertEqual(body.count(current), 1, method)
                body = body.replace(current, original)
            bodies.append(body)
        self.assertFalse(changes)
        bodies.sort()
        self.assertEqual(len(bodies), count)
        self.assertEqual(sha256("\0".join(bodies).encode()).hexdigest(), methods)
        imports = {
            "mod": (
                "identity::{ FUSED_LOCATION_PACKAGE, SETTINGS_PACKAGE, SHELL_PACKAGE, }",
                "binder::{INTERFACE, PING, UNKNOWN_TRANSACTION}",
                "parcel::{ EX_BAD_PARCELABLE, EX_ILLEGAL_ARGUMENT, EX_NULL_POINTER, EX_SECURITY, EX_UNSUPPORTED_OPERATION, }",
                "interfaces::PACKAGE_MANAGER as DESCRIPTOR",
                "permission::REQUEST_INSTALL_PACKAGES",
                "identity::{APPLICATION_UIDS, FIRST_APPLICATION_UID}",
                "permission::INTERACT_ACROSS_USERS as ACROSS",
            ),
            "projection": ("storage as storage_paths",),
            "components": ("intent::CATEGORY_DEFAULT as DEFAULT",),
        } if name == "authority" else {}
        for unit, text in zip(["mod", *owners], sources, strict=True):
            text = " ".join(text.split())
            for binding in imports.get(unit, ()):
                statement = f"use crate::core::constants::android::{binding};"
                self.assertEqual(text.count(statement), 1, unit)
                text = text.replace(statement, "")
            self.assertNotIn("crate::core", text)
            self.assertNotIn("crate::interfaces", text)
        return front

    def test_cli(self):
        self.assertFalse((CLI / "gapps.rs").exists(), "CLI still monolithic")
        entry = self.module(CLI / "gapps/mod.rs")
        child = self.module(CLI / "gapps/render.rs")
        self.assertIn("mod render;", entry)
        self.assertIn("render::emit(", entry)
        self.assertEqual(entry.count("File::open(path)"), 1)
        self.assertNotIn("File::open", child)
        self.assertNotIn("Distribution::", child)
        for name in ["to_json", "to_text"]:
            self.assertNotIn("." + name + "(", entry)
            self.assertEqual(child.count("." + name + "("), 1)
            self.assertIn("fn " + name + "(", self.module(PACKAGE / "gapps/render.rs"))

    def test_output(self):
        owner = CLI / "gapps/render.rs"
        self.module(owner)
        pilot(f'#[path="{owner}"] mod render;\n' + r'''
use std::{io::{self,Write},sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static JSON:AtomicUsize=AtomicUsize::new(0);
static TEXT:AtomicUsize=AtomicUsize::new(0);
struct Inventory;
impl Inventory{
    fn to_json(self)->String{JSON.fetch_add(1,Relaxed);r#"{"groups":[]}"#.into()}
    fn to_text(self)->String{TEXT.fetch_add(1,Relaxed);"empty\n".into()}
}
#[derive(Default)]
struct Short(Vec<u8>);
impl Write for Short{
    fn write(&mut self,b:&[u8])->io::Result<usize>{
        let n=b.len().min(2);self.0.extend_from_slice(&b[..n]);Ok(n)
    }
    fn flush(&mut self)->io::Result<()>{panic!("unexpected flush")}
}
fn main(){
    let mut out=Short::default();
    render::emit(Inventory,true,&mut out).unwrap();
    assert_eq!(out.0,b"{\"groups\":[]}\n");
    render::emit(Inventory,false,&mut out).unwrap();
    assert_eq!(out.0,b"{\"groups\":[]}\nempty\n");
    assert_eq!((JSON.load(Relaxed),TEXT.load(Relaxed)),(1,1));
    let mut none=&mut [][..];
    assert_eq!(render::emit(Inventory,true,&mut none).unwrap_err().kind(),io::ErrorKind::WriteZero);
    assert_eq!((JSON.load(Relaxed),TEXT.load(Relaxed)),(2,1));
}
''')

    def test_config(self):
        front = self.split("system_config", {
            "xml": ("unescape", "tag", "tokens", "invalid"),
            "libraries": ("resolve_absent_optional_libraries", "resolve_java_libraries", "check"),
        }, 19, "a36210375258b7c33cb01ec7edf8077b6d4365d8cfbf85d359598f7fc1d63f68",
           "ec70ff1e83d7b9937cb44de858e4b69a0b81c89bbb4c0f87c062087867b89eec",
           b"#[cfg(test)]\nmod tests")
        self.assertIn('#[path = "../compat_changes.rs"]', front)
        self.assertIn("fn read(", front)

    def test_image(self):
        owner = PACKAGE / "system_config/mod.rs"
        self.module(owner)
        # Compile the actual modules with their normal cfg, including compat_changes.
        body = f'#[path="{owner}"] mod config;\n' + r'''
mod android {pub mod package{pub const DEVICE_SDK:i32=35;}}
mod manifest {
    #[derive(Clone,Debug,PartialEq,Eq)]
    pub struct UsesJavaLibrary{pub name:String,pub required:bool}
}
struct Manifest(bool);
impl Manifest{
    fn requested_java_libraries(&self)->std::io::Result<Vec<manifest::UsesJavaLibrary>>{
        Ok(vec![manifest::UsesJavaLibrary{name:"demo".into(),required:self.0}])
    }
}
use config::{Collector,Partition::*};
fn main(){
    let mut c=Collector::new(false);
    let split=r#"<permissions><split-permission name="a"><new-permission name="b"/></split-permission></permissions>"#;
    c.read(split,Device).unwrap();assert!(c.splits().is_empty());
    c.read(split,Platform).unwrap();assert_eq!(c.take_splits().len(),1);
    let bad=r#"<config><feature name="x" name="y"/></config>"#;
    assert_eq!(c.read(bad,Device).unwrap_err().to_string(),"duplicate attribute");
    let changes=r#"<config><compat-change id="7" disabled="true"/></config>"#;
    assert_eq!(config::CompatChanges::for_target(33,[changes]).unwrap().disabled,vec![7]);
    assert!(config::CompatChanges::for_target(33,["<config/>"]).is_err());
    assert!(config::CompatChanges::for_target(0,[changes]).is_err());
    let optional=Manifest(false);let required=Manifest(true);
    let absent=c.resolve_absent_optional_libraries(&optional,&[]).unwrap();
    assert!(absent.resolved().is_empty());absent.check(&optional).unwrap();
    assert_eq!(absent.check(&required).unwrap_err().kind(),std::io::ErrorKind::PermissionDenied);
    assert!(c.resolve_absent_optional_libraries(&required,&[]).is_err());
    c.read(r#"<config><library name="demo" file="/system/demo.jar"/></config>"#,Platform).unwrap();
    assert!(c.resolve_absent_optional_libraries(&optional,&[]).is_err());
    let result=c.resolve_java_libraries(&required,&[],&["/system/demo.jar"]).unwrap();
    assert_eq!(result.resolved().len(),1);
    assert_eq!(result.resolved()[0].path,"/system/demo.jar");
}
'''
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "main.rs").write_text("#![allow(dead_code, unused_imports)]\n" + body)
            subprocess.run(["rustc", "--edition=2024", "--cfg", 'feature="keystore"', "main.rs"],
                           cwd=tmp, check=True)
            subprocess.run(["./main"], cwd=tmp, check=True)


    def test_authority(self):
        front = self.split("authority", {
            "projection": ("application_info", "reported_signing", "direct_activity", "own", "absent"),
            "components": ("own_activity", "own_providers", "own_services", "own_activities"),
            "state": ("component_setting", "dispatch"),
        }, 16, "16fc745a40f82263c7bdb4028305a5316c4c75013f2fc1e7e4d467673981f01f",
           # 086013a8 uses the same TYPE_HANDLE and cee7b064 shares capture readers.
           "17c7b6a7b98b1864b207da28ee4729795983241de7d7fb9aa3461200e1cbe2f6",
           b"#[cfg(test)]\npub(crate) fn captured_packages",
           revised=(
               "answer", "bound", "declared_provider", "direct_activity", "dispatch", "info",
               "matching_activity", "oneway", "own_activities", "own_provider",
               "own_providers", "own_receivers", "own_service", "own_services", "providers_in",
               "reported_signing", "see_through"))
        for item in ("mod others;", "mod properties;", "impl Service for PackageAuthority"):
            self.assertIn(item, front)

    def test_user(self):
        root = PACKAGE / "authority"
        body = self.module(root / "projection.rs")
        facade = self.module(root / "mod.rs")
        functions = {m[3]: m[2] for source in (body, facade) for m in METHOD.finditer(source)}
        constants = facade[facade.index("const UNKNOWN_TRANSACTION:"):facade.index(
            "];", facade.index("const SYSTEM_PACKAGE_NAMES:")) + 2]
        pilot(r'''
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static SYSTEM:AtomicUsize=AtomicUsize::new(0);
mod manifest{pub fn is_package_name(name:&str)->bool{name.contains('.')}}
mod projection{
use super::*;
enum Refusal{Exception(i32,String)}
struct PackageAuthority{packages:Vec<Installed>,single_app_image:bool,system:fn()->Option<()>}
struct Installed{manifest:Manifest,state:State}
struct Manifest{package:String}
struct State{app_id:i32}
''' + constants + "\n" + functions["own_user_only"] + "\n" + functions["unanswered"] + r'''
impl PackageAuthority{
    fn other(&self,_uid:u32,name:&str)->Option<()>{(name=="visible.app").then_some(())}
''' + functions["own"] + "\n" + functions["absent"] + r'''
}
pub fn exercise(){
    assert!(matches!(own_user_only(10100,0,0x400003,false),Err(Refusal::Exception(-1,_))));
    assert!(matches!(own_user_only(10100,0,0x400003,true),Ok(3)));
    assert!(matches!(own_user_only(10100,0,7,false),Ok(7)));
    let installed=||Installed{manifest:Manifest{package:"same.app".into()},state:State{app_id:10100}};
    let mut a=PackageAuthority{packages:vec![installed()],single_app_image:true,
        system:||{SYSTEM.fetch_add(1,Relaxed);Some(())}};
    assert!(a.own(10100,"same.app").is_ok());
    assert!(a.own(10101,"same.app").is_err());
    for name in ["same.app","visible.app","bad","com.android.shell"]{
        assert!(!a.absent(10100,name));
    }
    assert!(!a.absent(10101,"missing.app"));
    assert_eq!(SYSTEM.load(Relaxed),0);
    assert!(a.absent(10100,"missing.app"));
    a.packages.push(installed());
    assert!(!a.absent(10100,"missing.app"));
    assert_eq!(SYSTEM.load(Relaxed),1);
}
}
fn main(){projection::exercise()}
''')
