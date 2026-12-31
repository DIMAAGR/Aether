"""AET-248. Recheck installed identities and release uncommitted launch results."""
from hashlib import sha256
import unittest

from .selecao import ROOT, function, pilot
from .visual_request import installed_fixture

OLD = ROOT / "src/core/app/activity/visual_request.rs"
MODULE = OLD.with_suffix("")
INLINE = "636ce309580af6eba8833e81fea979e3963a4b2f616254a257a4a0aa305384aa"


def sources():
    if OLD.exists():
        text = OLD.read_text()
        return text, text
    return (MODULE / "mod.rs").read_text(), (MODULE / "code.rs").read_text()


def block(text, start):
    pos = text.index(start)
    return text[pos:text.index("\n}", pos) + 2]


def run(body):
    parent, code = sources()
    names = ["installed_directory", "installed_file", "verify_apk", "verified_splits",
             "verified_package", "revalidate_setup", "revalidate_code", "checked_package_path"]
    code = code.replace("pub(in super::super) ", "").replace("pub(super) ", "")
    definitions = "\n".join(block(parent, "struct " + n + " {")
                            for n in ("VerifiedPackage", "InstalledCode"))
    definitions += "\n" + "\n".join(function(code, name) for name in names)
    definitions += "\n" + block(code, "impl VerifiedPackage {")
    installed = block(code, "impl InstalledCode {")
    definitions += "\n" + installed
    fixture = installed_fixture().replace("    Ok(bytes==digest.as_bytes())", """
    if name=="base.apk" && SWAP.take() { replace("base.apk","base")?; }
    Ok(bytes==digest.as_bytes())""")
    constants = ROOT / "src/core/constants"
    keys = (constants / "environment/session.rs").read_text().splitlines()
    fd = next(line for line in keys if "const HOST_INSTALLED_CODE_FD:" in line)
    fixture += f"\nmod env_keys {{ {fd} }}\n"
    pilot(fixture + "\n" + DOUBLES + definitions + "\n" + body)


DOUBLES = r"""
use std::{cell::Cell,io::Seek,process::Command};
thread_local!{
    static SWAP:Cell<bool>=Cell::default();
    static CHECKS:Cell<usize>=Cell::default();
    static ROOTS:Cell<usize>=Cell::default();
    static CHANGE_ROOTS:Cell<usize>=Cell::default();
    static RELEASES:Cell<usize>=Cell::default();
    static CALLS:Cell<usize>=Cell::default();
}
fn replace(name:&str,bytes:&str)->io::Result<()>{
    write("fresh",bytes)?;
    fs::rename(Path::new(DIR).join("fresh"),Path::new(DIR).join(name))
}
impl AdmittedApp {fn external(self)->bool{false}}
impl File {fn try_clone(&self)->io::Result<Self>{panic!("unexpected external code")}}
mod process {
    pub fn inherit_private_fd(_:&mut std::process::Command,_:super::File)->i32{panic!()}
}
fn verify_owner(_:&Path,_:&File,_:&[u8;16])->io::Result<()>{
    CHECKS.set(CHECKS.get()+1);Ok(())
}
mod app_snapshot {
    use super::*;
    pub fn source(_:&File,name:&str)->io::Result<File>{File::at(name,false)}
}
fn package_data_inodes(_:&File,_:&str,_:&fs::Metadata)->io::Result<(u64,u64)>{
    ROOTS.set(ROOTS.get()+1);
    Ok(if ROOTS.get()==CHANGE_ROOTS.get(){(7,9)}else{(7,8)})
}
mod install_receipt {
    use super::*;
    pub struct Registered(pub bool);
    impl Registered {
        pub fn open(self,_:&File,_:AdmittedApp,a:u64,b:u64)->io::Result<()>{
            CALLS.set(CALLS.get()+1);assert_eq!((a,b),(7,8));
            if self.0 {replace("split_b.apk","b")?}
            Ok(())
        }
    }
}
mod platforms { pub mod stages {
    pub fn timed_result<T>(name:&str,index:usize,run:impl FnOnce()->std::io::Result<T>)->std::io::Result<T>{
        assert_eq!((name,index),("open.installd_receipt",0));run()
    }
}}
struct Prepared;
impl Drop for Prepared{fn drop(&mut self){RELEASES.set(RELEASES.get()+1);}}
"""


class VisualCode(unittest.TestCase):
    def test_facade(self):
        self.assertFalse(OLD.exists())
        parent, code = sources()
        frozen = parent.index("#[cfg(test)]\npub(super) use tests::with_installed_code;")
        # rustfmt wrapped this single match arm. Keep the original fingerprint
        # and require the exact same attribute mutation in both layouts.
        assignment = 'private_files::set_attribute(&pin.installed, INODE, b"changed")?'
        wrapped = '                        "late_apk" => {\n' + " " * 28 + assignment + "\n" + " " * 24 + "}"
        inline = parent[frozen:].replace(wrapped, '                        "late_apk" => ' + assignment + ',')
        call = "private_files::same_version(&refreshed, &file.metadata()?)"
        self.assertEqual(inline.count(call), 1)
        inline = inline.replace(call, call.replace("private_files::", "package_cache::"))
        self.assertEqual(sha256(inline.encode()).hexdigest(), INLINE)
        self.assertNotIn("package_cache::same_version", code)
        self.assertEqual(code.count("fn direct_roots("), 1)
        self.assertIn("#[cfg(test)]\n    pub(in super::super) fn direct_roots(", code)
        self.assertNotIn("pub(super) use private_files::same_version",
                         (MODULE.parent / "package_cache/mod.rs").read_text())
        self.assertIn("mod dispatch;", parent)
        self.assertIn("mod code;", parent)
        for name in ["InstalledCode", "VerifiedPackage"]:
            self.assertNotIn("pub", block(parent, "struct " + name + " {"))
            self.assertIn(f"impl {name} {{", code)
            self.assertNotIn(f"impl {name} {{", parent)
        self.assertIn("pub(super) fn revalidate_code(", code)
        self.assertRegex(block(code, "impl InstalledCode {"),
                         r"pub\(super\) fn data_inodes\(\s*&self,\s*volume: &File,\s*pinned:")
        self.assertNotIn("pub(crate)", code)

    def test_revalidation(self):
        run(r"""
fn main()->io::Result<()> {
    let volume=setup()?;
    let app=AdmittedApp(false);
    let acquire=||VerifiedPackage::acquire(&volume,app.package(),app.digest());
    let first=acquire()?;
    let current=acquire()?;
    first.check_current(&current)?;
    first.check_path(&volume,DIR)?;
    (&first.installed.0).seek(std::io::SeekFrom::Start(2))?;
    let recheck=||revalidate_setup(&volume,app,&first.installed,&first.version);
    recheck()?;
    assert_eq!((&first.installed.0).stream_position()?,2);
    let bad=revalidate_code(&volume,app,&first.installed,&first.version,"wrong");
    assert_eq!(bad.unwrap_err().kind(),DENIED);
    SWAP.set(true);
    assert_eq!(recheck().unwrap_err().kind(),io::ErrorKind::InvalidData);
    assert!(!SWAP.get());
    assert!(first.check_path(&volume,DIR).is_err());
    assert!(first.check_current(&current).is_err());
    assert!(first.check_current(&acquire()?).is_err());
    assert_eq!((&first.installed.0).stream_position()?,2);
    Ok(())
}
""")
        self.assertTrue((MODULE / "code.rs").is_file())

    def test_direct_ownership(self):
        run(r"""
fn main()->io::Result<()>{
    for step in 0..4 {
        reset();
        for c in [&CHECKS,&ROOTS,&RELEASES,&CALLS]{c.set(0)}
        let volume=setup()?;
        let code=InstalledCode::acquire(&volume,AdmittedApp(true))?;
        let sealed=if step==0{[8,7]}else{[7,8]};
        let result=code.admit_direct(Path::new("."),&volume,&[1;16],sealed,
            install_receipt::Registered(step==1),|held|{
                assert!(step>=2);
                assert_eq!(held.splits().count(),3);
                if step==2 {replace("base.apk","base")?}
                Ok(Prepared)
            });
        assert_eq!(result.is_ok(),step==3);
        assert_eq!(CALLS.get(),usize::from(step!=0));
        assert_eq!(CHECKS.get(),[1,2,3,3][step]);
        assert_eq!(ROOTS.get(),[1,1,2,3][step]);
        assert_eq!(RELEASES.get(),usize::from(step==2));
        TRACE.with_borrow(|t|assert_eq!(t.live,0));
        drop(result);
        assert_eq!(RELEASES.get(),usize::from(step>=2));
    }
    Ok(())
}
""")
        self.assertTrue((MODULE / "code.rs").is_file())

    def test_direct_roots_at_every_boundary(self):
        run(r"""
fn main()->io::Result<()>{
    for boundary in 1..=3 {
        reset();
        for c in [&CHECKS,&ROOTS,&RELEASES,&CALLS]{c.set(0)}
        CHANGE_ROOTS.set(boundary);
        let volume=setup()?;
        let code=InstalledCode::acquire(&volume,AdmittedApp(true))?;
        let result=code.admit_direct(Path::new("."),&volume,&[1;16],[7,8],
            install_receipt::Registered(false),|_| {
                assert_eq!(boundary,3);
                Ok(Prepared)
            });
        assert!(matches!(result,Err(e) if e.kind()==DENIED));
        assert_eq!(ROOTS.get(),boundary);
        assert_eq!(CHECKS.get(),boundary);
        assert_eq!(CALLS.get(),usize::from(boundary>1));
        assert_eq!(RELEASES.get(),usize::from(boundary==3));
        TRACE.with_borrow(|t|assert_eq!(t.live,0));
    }
    Ok(())
}
""")
