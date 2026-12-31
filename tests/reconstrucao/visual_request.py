"""Bound split FD lifetime without changing dispatch ownership or hash order."""
import unittest

from .constant_modules import ACTIVITY_CONTRACT
from .selecao import ROOT, function, pilot

SOURCE = ROOT / "src/core/app/activity/visual_request"
LAUNCH_SLOT = f'''
mod core {{ pub mod contracts {{
    {ACTIVITY_CONTRACT}
    #[path = r#"{ROOT / "src/core/contracts/completion.rs"}"#]
    pub mod completion;
}} pub mod foundation {{
    #[path = r#"{ROOT / "src/core/foundation/synchronization.rs"}"#]
    pub mod synchronization;
}} }}
'''

FIXTURE = r"""
use std::{fs, io::{self,Read}, path::{Path,PathBuf}, os::unix::fs::{MetadataExt,PermissionsExt},
    cell::RefCell, ops::RangeInclusive};
mod android {pub mod package {pub const MAX_APK_SIZE:u64=32;}}
mod core {pub mod constants {pub mod android {pub mod apk {
    pub use crate::android::package::MAX_APK_SIZE;
}}}}
const DENIED:io::ErrorKind=io::ErrorKind::PermissionDenied;
const INODE:&std::ffi::CStr=c"aether.android.inode";
const DIR:&str="data/app/~~one/lab-slot";

#[derive(Default)]
struct Trace {
    live: usize,
    peak: usize,
    scans: usize,
    stats: usize,
    order: Vec<String>,
    duplicate: bool,
    bad_label: bool,
}
thread_local! {static TRACE: RefCell<Trace> = RefCell::default();}
fn reset() {
    TRACE.with_borrow_mut(|t| {
        assert_eq!(t.live,0);
        *t=Trace::default();
    });
}
struct File(fs::File,PathBuf,bool);
impl File {
    fn at(path:impl AsRef<Path>,split:bool)->io::Result<Self> {
        let path=path.as_ref();
        let raw=fs::File::open(path)?;
        if split {
            TRACE.with_borrow_mut(|t| {t.live+=1;t.peak=t.peak.max(t.live);});
        }
        Ok(Self(raw,path.to_owned(),split))
    }
    fn metadata(&self)->io::Result<fs::Metadata> {
        let m=self.0.metadata()?;
        if m.is_file() { TRACE.with_borrow_mut(|t| t.stats+=1); }
        Ok(m)
    }
}
impl Drop for File {
    fn drop(&mut self) {
        if self.2 { TRACE.with_borrow_mut(|t| t.live-=1); }
    }
}
mod private_files {
    use super::*;
    fn path(dir:&File,name:&[u8])->PathBuf {dir.1.join(std::str::from_utf8(name).unwrap())}
    pub fn open_directory(dir:&File,name:&[u8])->io::Result<File> {
        let f=File::at(path(dir,name),false)?;
        if !f.0.metadata()?.is_dir(){return Err(DENIED.into());}
        Ok(f)
    }
    pub fn entries(dir:&File)->io::Result<Vec<(Vec<u8>,bool)>> {
        if dir.1.ends_with("data/app") {TRACE.with_borrow_mut(|t| t.scans+=1);}
        fs::read_dir(&dir.1)?.map(|e| {
            let e=e?;
            Ok((e.file_name().as_encoded_bytes().to_vec(),e.file_type()?.is_dir()))
        }).collect()
    }
    pub fn open(dir:&File,name:&[u8],r:bool,w:bool,c:bool)->io::Result<File> {
        assert_eq!((r,w,c),(true,false,false));
        File::at(path(dir,name),name.starts_with(b"split_"))
    }
    pub fn attribute(file:&File,key:&std::ffi::CStr)->io::Result<Option<Vec<u8>>> {
        assert_eq!(key,INODE);
        if file.1.ends_with("split_b.apk") && TRACE.with_borrow(|t|t.bad_label) {
            return Ok(None);
        }
        Ok(Some(b"1000 1000 644 u:object_r:apk_data_file:s0".to_vec()))
    }
}
fn sha256_matches(file:&File,sizes:RangeInclusive<u64>,digest:&str)->io::Result<bool> {
    let mut bytes=Vec::new();
    (&file.0).read_to_end(&mut bytes)?;
    let name=file.1.file_name().unwrap().to_str().unwrap();
    TRACE.with_borrow_mut(|t|t.order.push(name.to_owned()));
    if name=="split_c.apk" && TRACE.with_borrow(|t|t.duplicate) {
        fs::create_dir_all("data/app/~~two/lab-other")?;
    }
    assert_eq!(sizes,bytes.len() as u64..=bytes.len() as u64);
    Ok(bytes==digest.as_bytes())
}
struct Split {digest:&'static str}
impl Split {
    fn file(&self)->String {format!("split_{}.apk",self.digest)}
}
#[derive(Clone,Copy)]
struct AdmittedApp(bool);
impl AdmittedApp {
    fn package(self)->&'static str {"lab"}
    fn digest(self)->&'static str {"base"}
    fn splits(self)->&'static [Split] {
        if self.0 { &[Split{digest:"a"},Split{digest:"b"},Split{digest:"c"}] } else { &[] }
    }
}
fn write(name:&str,value:&str)->io::Result<()> {
    let path=Path::new(DIR).join(name);
    fs::write(&path,value)?;
    fs::set_permissions(path,fs::Permissions::from_mode(0o600))
}
fn setup()->io::Result<File> {
    fs::create_dir_all(DIR)?;
    write("base.apk","base")?;
    for s in AdmittedApp(true).splits() {write(&s.file(),s.digest)?;}
    File::at(".",false)
}
const ALL:[&str;4]=["split_a.apk","split_b.apk","split_c.apk","base.apk"];
"""


def installed_fixture():
    apk = (ROOT / "src/core/constants/android/apk.rs").read_text()
    base = next(line for line in apk.splitlines() if "const BASE_APK:" in line)
    host = (ROOT / "src/platforms/macos/private_files/mod.rs").read_text()
    fixture = FIXTURE.replace("mod private_files {",
                              "mod private_files {\n" + function(host, "same_version") + "\n", 1)
    return fixture + "\n" + base + "\n"


def run(body):
    parent = (SOURCE / "mod.rs").read_text()
    text = (SOURCE / "code.rs").read_text().replace("pub(in super::super)", "pub(super)")
    checks = text[text.index("pub(super) fn verify_apk"):text.index("impl VerifiedPackage {")]
    code = parent[parent.index("pub(super) struct InstalledCode"):parent.index("/// A stopped package")]
    start = text.index("impl InstalledCode {")
    acquire = text[start:text.index("    pub(super) fn check_path", start)]
    pilot(installed_fixture()
          + function(text, "installed_directory") + function(text, "installed_file").replace("pub(super) ", "")
          + checks.replace("pub(super) ", "") + code.replace("pub(super) ", "")
          + acquire.replace("pub(super) ", "") + "}" + body)


class VisualRequest(unittest.TestCase):
    def test_transient_splits(self):
        run(r"""
fn main()->io::Result<()> {
    let volume=setup()?;
    let (base,version)=verified_code(&volume,AdmittedApp(false))?;
    assert_eq!(base.0.metadata()?.ino(),version.ino());
    TRACE.with_borrow(|t| {
        assert_eq!(t.order,["base.apk"]);
        assert_eq!((t.scans,t.stats,t.peak),(1,2,0));
    });
    reset();
    let (base,version)=verified_code(&volume,AdmittedApp(true))?;
    assert_eq!(base.0.metadata()?.ino(),version.ino());
    let peak=TRACE.with_borrow(|t| {
        assert_eq!(t.order,ALL);
        assert_eq!((t.scans,t.stats,t.live),(2,8,0));
        t.peak
    });
    reset();
    TRACE.with_borrow_mut(|t|t.duplicate=true);
    assert_eq!(verified_code(&volume,AdmittedApp(true)).err().unwrap().kind(),DENIED);
    TRACE.with_borrow(|t| {
        assert_eq!(t.order,ALL[..3]);
        assert_eq!((t.scans,t.live),(2,0));
    });
    assert_eq!(peak,1,"transient split descriptors kept alive");
    Ok(())
}
""")

    def test_retained_splits(self):
        run(r"""
fn main()->io::Result<()> {
    let volume=setup()?;
    let code=InstalledCode::acquire(&volume,AdmittedApp(true))?;
    assert_eq!(code.splits.len(),3);
    for ((file,version),name) in code.splits.iter().zip(ALL) {
        assert!(file.1.ends_with(name));
        assert_eq!(file.0.metadata()?.ino(),version.ino());
    }
    TRACE.with_borrow(|t| {
        assert_eq!(t.order,ALL);
        assert_eq!((t.scans,t.stats,t.live,t.peak),(2,8,3,3));
    });
    drop(code);
    reset();
    TRACE.with_borrow_mut(|t|t.bad_label=true);
    assert_eq!(verified_code(&volume,AdmittedApp(true)).err().unwrap().kind(),DENIED);
    TRACE.with_borrow(|t|assert_eq!(t.order,ALL[..1]));
    reset();
    let path=Path::new(DIR).join("split_b.apk");
    fs::set_permissions(&path,fs::Permissions::from_mode(0o644))?;
    assert_eq!(InstalledCode::acquire(&volume,AdmittedApp(true)).err().unwrap().kind(),DENIED);
    TRACE.with_borrow(|t|assert_eq!(t.order,ALL[..1]));
    fs::set_permissions(&path,fs::Permissions::from_mode(0o600))?;
    write("split_c.apk","z")?;
    for retain in [true,false] {
        reset();
        let error=if retain {
            InstalledCode::acquire(&volume,AdmittedApp(true)).err()
        } else {
            verified_code(&volume,AdmittedApp(true)).err()
        };
        assert_eq!(error.unwrap().kind(),DENIED);
        TRACE.with_borrow(|t| {
            assert_eq!(t.order,ALL[..3]);
            assert_eq!((t.scans,t.stats,t.live),(1,5,0));
            assert_eq!(t.peak,if retain {3} else {1},"split lifetime on rejection");
        });
    }
    Ok(())
}
""")
