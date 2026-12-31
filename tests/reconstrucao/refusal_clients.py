"""Closed Activity diagnostics. Synthetic payloads stay in the child pipe."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from . import document_grants
from .constant_modules import CORE
from .common_adapters import refusal_module
from .activity_owners import leaf, method
from .selecao import ROOT


CLIENTS = [
    ("package_installer", "installer", "package_installer_call", "installer"),
    ("grants", "prompt", "permission_manager", "permissionmgr"),
    ("media", "cursor", "answer", "media"),
    ("documents", "protocol", "answer", "documents"),
    ("documents", "permissions", "answer_grants", "document-grant"),
]


def run(source, *, closed=False):
    with tempfile.TemporaryDirectory() as directory:
        Path(directory, "main.rs").write_text("#![allow(dead_code,unused_imports)]\n" + CORE + source)
        subprocess.run(["rustc", "--edition", "2024", "main.rs"], cwd=directory, check=True)
        # FD 2 is present but unwritable in the failure control. Leave the
        # parent's diagnostics untouched, including during compilation.
        if closed:
            with open(os.devnull, "rb") as bad:
                failure = subprocess.run(["./main"], cwd=directory, stderr=bad)
            if failure.returncode:
                raise AssertionError(f"stderr failure interrupted rollback, exit {failure.returncode}")
            read, write = os.pipe()
            os.close(read)
            with os.fdopen(write, "wb") as broken:
                failed_pipe = subprocess.run(["./main"], cwd=directory, stderr=broken)
            if failed_pipe.returncode:
                raise AssertionError(f"broken pipe interrupted rollback, exit {failed_pipe.returncode}")
        result = subprocess.run(["./main"], cwd=directory, capture_output=True)
        if result.stdout or result.returncode:
            raise AssertionError(f"unexpected output or exit {result.returncode}, closed={closed}")
        return result.stderr


def expected(service, code, exception):
    return (f"level=WARN event=activity.refused service={service} "
            f"code={code} exception={exception}\n").encode()


class RefusalClients(unittest.TestCase):
    def test_boundaries(self):
        for folder, part, name, label in CLIENTS:
            with self.subTest(label=label):
                src = method(leaf(folder, part), name)
                self.assertNotRegex(src, r"(?:e?print(?:ln)?!|stderr\()")
                self.assertEqual(src.count("crate::android::binder::refusal::write_refusal("), 1)
                if label == "permissionmgr":
                    self.assertIn("self.permission_info(call)", src)
                    self.assertIn("self.own_permission(call)", src)
                self.assertIn(f'"{label}"', src)
        grants = method(leaf("documents", "permissions"), "grants")
        self.assertNotRegex(grants, r"(?:e?print(?:ln)?!|stderr\()")

    def test_permission_writer(self):
        src = method(leaf("grants", "prompt"), "permission_manager")
        for token in ("refusal::write_refusal(", "Err(Refusal::Exception(",
                      "Parcel::new(", "self.permission_info(call)", "self.own_permission(call)"):
            with self.subTest(token=token):
                self.assertEqual(src.count(token), 1)

    def test_restore(self):
        assembly = []
        with patch.object(document_grants, "pilot", assembly.append):
            document_grants.documents(r"""
static SAVED:AtomicUsize=AtomicUsize::new(0);
fn main() {
    let mut d=Documents::new(&data(2),Box::new(|_|{
        SAVED.fetch_add(1,Relaxed);
        Err(io::Error::other("PRIVATE_REJECTED\n🌙"))
    }));
    d.entries[0].modes=READ|WRITE;
    let initial=d.entries.clone();
    let before=list(&mut d);
    for (code,flags) in [(TAKE_PERSISTABLE,WRITE),(RELEASE_PERSISTABLE,READ)] {
        let mut w=Writer::default();
        w.interface(GRANTS).i32(1).i32(1).string8(Some(&format!("{PREFIX}{:032x}",0)));
        w.i32(flags).i32(-1).i32(0);
        let mut expected=Writer::default();
        expected.i32(EX_ILLEGAL_STATE).string("grant not saved").i32(0);
        assert_eq!(ask(&mut d,code,&w).bytes,expected.bytes);
        assert_eq!(d.entries,initial);
        assert_eq!(list(&mut d),before);
    }
    assert_eq!(SAVED.load(Relaxed),2);
}
""")
        self.assertEqual(len(assembly), 1)
        source = assembly[0].replace("pub(super)", "pub(crate)")
        captured = run(source, closed=True)
        self.assertTrue(captured == b"".join(expected("document-grant", c, -5)
                                             for c in [1, 2]), "unexpected grant log")

    def test_payload(self):
        source = ""
        for owner, (folder, part, name, _) in zip(
                ["Installer", "Permission", "Media", "Documents", "Grants"], CLIENTS):
            code = method(leaf(folder, part), name)
            source += f"impl {owner} {{\n{code}\n}}\n"
        source += refusal_module()
        wire = ROOT / "src/subsystems/android/binder/wire.rs"
        captured = run(f'#[path="{wire}"] mod wire;\n' + MODEL + source)
        self.assertTrue(captured == b"".join(expected(label, code, -3) for label, code in [
            ("installer", 1), ("installer", 1), ("permissionmgr", 1), ("permissionmgr", 2),
            ("media", 1), ("documents", 1), ("document-grant", 1),
        ]), "the diagnostic vocabulary must not include the reply or caller")


MODEL = r"""
use wire::Writer;
use std::{sync::Arc,fs::File};
const TYPE_FD:u32=0x66642a85;
const PING:u32=10;
const INTERFACE:u32=11;
const INSTALLER_DESCRIPTOR:&str="installer";
const SESSION_DESCRIPTOR:&str="session";
const PACKAGE_INSTALLER_NODE:u64=101;
const GET_PERMISSION_INFO:u32=1;
struct Call<'a>{node:u64,code:u32,input:&'a str}
enum Refusal { Exception(i32,String) }
fn deny<T>(c:&Call)->Result<T,Refusal>{Err(Refusal::Exception(-3,c.input.into()))}
struct Parcel {bytes:Vec<u8>,file:Option<Arc<File>>,document:bool,bridge:bool}
impl Parcel {
    fn new(bytes:Vec<u8>, offsets:Vec<u64>)->Self{
        assert!(offsets.is_empty());
        Self{bytes,file:None,document:false,bridge:false}
    }
}
enum Handed {Reading(File),Bridge(File)}
struct Installer;
impl Installer {
    fn answer_installer(&self,c:&Call,w:&mut Writer,o:&mut Vec<u64>)->Result<(),Refusal>{
        w.i32(77);o.push(77);deny(c)
    }
    fn answer_session(&self,c:&Call,_:Option<&File>,w:&mut Writer,o:&mut Vec<u64>,
                      _: &mut Option<Handed>)->Result<(),Refusal>{self.answer_installer(c,w,o)}
}
struct Info;
impl Info {fn write_to(&self,w:&mut Writer){w.i32(77);}}
struct Permission;
impl Permission {
    fn permission_info(&self,c:&Call)->Result<Option<Info>,Refusal>{
        match c.input { "known"=>Ok(Some(Info)), "absent"=>Ok(None), _=>deny(c) }
    }
    fn own_permission(&self,c:&Call)->Result<i32,Refusal>{if c.code==3{Ok(8)}else{deny(c)}}
}
fn greet(_:u32)->Option<Parcel>{None}
struct Media;
struct Cursors;
impl Media {fn serve(&self,c:&Call,_:&mut Cursors)->Result<Parcel,Refusal>{deny(c)}}
struct Documents;
impl Documents {fn serve(&self,c:&Call)->Result<Parcel,Refusal>{deny(c)}}
struct Grants;
impl Grants {fn grants(&self,c:&Call,_:&str)->Result<Parcel,Refusal>{deny(c)}}
fn main(){
    let c=Call{code:1,node:PACKAGE_INSTALLER_NODE,input:"PRIVATE_REJECTED\n🌙"};
    let mut expected=Writer::default();
    expected.i32(-3).string(c.input).i32(0);
    for p in [
        Installer.package_installer_call(&c,None),
        Installer.package_installer_call(&Call{node:102,..c},None),
        Permission.permission_manager(&c),
        Permission.permission_manager(&Call{code:2,..c}),
        Media.answer(&c,&mut Cursors),
        Documents.answer(&c),
        Grants.answer_grants(&c,"test"),
    ] {
        assert!(p.bytes==expected.bytes && p.file.is_none() && !p.document && !p.bridge);
    }
    let ok=Permission.permission_manager(&Call{code:3,..c});
    assert_eq!(ok.bytes,[0,0,0,0,8,0,0,0]);
    let found=Permission.permission_manager(&Call{input:"known",..c});
    assert_eq!(found.bytes,[0,0,0,0,1,0,0,0,77,0,0,0]);
    let absent=Permission.permission_manager(&Call{input:"absent",..c});
    assert_eq!(absent.bytes,[0,0,0,0,0,0,0,0]);
}
"""
