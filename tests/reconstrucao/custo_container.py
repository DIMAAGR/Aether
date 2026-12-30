"""R247-C. Real descriptors and receipt swaps, instrumented synthetic digest."""

import unittest

from .container_source import apk_digest_source, container_package_source, container_source
from .selecao import ROOT, function, pilot


def run_case(case, *, foreign_parent=False):
    container = container_source("location", "inventory", "publication")
    private = (ROOT / "src/platforms/macos/private_files/mod.rs").read_text()
    admission = function(private, "open_private_object")
    if foreign_parent:
        # Exercise the production object check without changing file ownership.
        needle = "dir.metadata()?.uid()"
        assert admission.count(needle) == 1
        admission = admission.replace(needle, "dir.metadata()?.uid().wrapping_add(1)")
    names = [
        "located", "receipt", "versioned_receipt", "stored_checked",
        "checked_receipt", "checked_directory", "stored_file_and_digest", "verify_admitted",
    ]
    for helper in ("matches_set", "validate_admitted", "stream_base", "apk_parent", "with_receipt", "read_admitted"):
        if f"fn {helper}" in container:
            names.append(helper)
    pilot(r"""
use std::{fs::{self, File}, io::{self, ErrorKind, Read}, os::unix::fs::{MetadataExt, PermissionsExt},
          sync::atomic::{AtomicUsize, Ordering::SeqCst}};
static READS: AtomicUsize = AtomicUsize::new(0);
static HASHES: AtomicUsize = AtomicUsize::new(0);
static SPLITS: AtomicUsize = AtomicUsize::new(0);
static LOOKUPS: AtomicUsize = AtomicUsize::new(0);
static ROOT_FD: AtomicUsize = AtomicUsize::new(0);
static DUPLICATES: AtomicUsize = AtomicUsize::new(0);
use std::os::fd::AsRawFd;
const MANIFEST_NAME: &str = "receipt";
const MANIFEST_LIMIT: usize = 128;
const SOURCE_LIMIT: u64 = 1024;
struct Manifest { package: String, base: String, sha256: String, parts: Vec<(String, String)> }
impl Manifest {
    fn parse(bytes: &[u8]) -> Result<Self, String> {
        let marker = String::from_utf8(bytes.to_vec()).unwrap();
        Ok(Self { package:"com.a".into(), base:"package/base.apk".into(), sha256:"checked".into(),
            parts: vec![("config".into(), marker)] })
    }
    fn splits(&self) -> &[(String, String)] { &self.parts }
}
struct Split { name: String, digest: String }
#[derive(Clone, Copy)]
struct AdmittedApp<'a>(&'a [Split]);
impl AdmittedApp<'_> {
    fn package(self) -> &'static str { "com.a" }
    fn digest(self) -> &'static str { "checked" }
    fn splits(&self) -> &[Split] { self.0 }
}
fn verify_splits(_: &File, manifest: &Manifest) -> io::Result<()> {
    SPLITS.fetch_add(1, SeqCst);
    if fs::read_to_string("split")? != manifest.parts[0].1 { return Err(ErrorKind::InvalidData.into()); }
    Ok(())
}
fn invalid(reason: impl std::fmt::Display) -> io::Error { io::Error::new(ErrorKind::InvalidData, reason.to_string()) }
fn package_name(name: &str) -> bool { name == "com.a" }
fn home() -> io::Result<()> { Ok(()) }
fn root(_: &(), _: bool) -> io::Result<()> { Ok(()) }
fn locate(_: &(), _: &str) -> io::Result<File> {
    LOOKUPS.fetch_add(1, SeqCst);
    let root = File::open(".")?;
    ROOT_FD.store(root.as_raw_fd() as usize,SeqCst);
    Ok(root)
}
mod files {
    use super::*;
    pub fn open_directory(parent: &File, name: &[u8]) -> io::Result<File> {
        assert_eq!(name, b"package");
        if parent.as_raw_fd() as usize != ROOT_FD.load(SeqCst) {
            DUPLICATES.fetch_add(1,SeqCst);
        }
        File::open("package")
    }
    pub fn open(_: &File, name: &[u8], _: bool, _: bool, _: bool) -> io::Result<File> {
        match name {
            b"base.apk" => File::open("package/base.apk"),
            b"receipt" => File::open(MANIFEST_NAME),
            _ => panic!("unexpected file"),
        }
    }
    pub fn read_versioned_object(dir: &File, name: &[u8], _:usize) -> io::Result<(Vec<u8>,std::fs::Metadata)> {
        READS.fetch_add(1, SeqCst);
        let mut file = open(dir, name, true, false, false)?;
        let version = file.metadata()?;
        let mut bytes = vec![];
        file.read_to_end(&mut bytes)?;
        Ok((bytes,version))
    }
""" + admission + "\n" + function(private, "same_version") + r"""
}
mod shared { pub mod algorithms { pub mod digest {
    use super::super::super::*;
    pub fn sha256_stream_hex(mut file: &File, limit: u64) -> io::Result<String> {
        HASHES.fetch_add(1, SeqCst);
        assert_eq!(limit, SOURCE_LIMIT);
        let mut bytes = vec![];
        file.read_to_end(&mut bytes)?;
        if fs::exists("replacement")? { fs::rename("replacement", MANIFEST_NAME)?; }
        if fs::exists("mutate")? { fs::write("package/base.apk", "changed")?; }
        Ok(if bytes == b"apk" { "checked" } else { "invalid" }.into())
    }
} } }
mod container {
    use super::*;
""" + container_package_source() + apk_digest_source() + "\n" + "\n".join(function(container, n) for n in names) + r"""
}
fn counts() -> (usize,usize,usize,usize) {
    (LOOKUPS.swap(0,SeqCst), READS.swap(0,SeqCst), HASHES.swap(0,SeqCst), SPLITS.swap(0,SeqCst))
}
fn main() -> io::Result<()> {
    fs::create_dir("package")?;
    fs::write("package/base.apk","apk")?;
    fs::set_permissions("package/base.apk", fs::Permissions::from_mode(0o600))?;
    fs::write(MANIFEST_NAME,"split-a")?;
    fs::write("split","split-a")?;
""" + case + "\nOk(())\n}")


class Cost(unittest.TestCase):
    def test_borrows_root_for_first_component(self):
        run_case(r"""
    let (dir, _, _) = container::stored_file_and_digest("com.a")?;
    assert_eq!(dir.as_raw_fd() as usize, ROOT_FD.load(SeqCst));
    let parts = [Split { name:"config".into(), digest:"split-a".into() }];
    container::verify_admitted(AdmittedApp(&parts))?;
    assert_eq!(DUPLICATES.load(SeqCst),0);
""")

    def test_stream_identity(self):
        run_case(r"""
    let (_, file, digest) = container::stored_file_and_digest("com.a")?;
    assert_eq!(digest,"checked");
    assert_eq!(file.metadata()?.ino(),fs::metadata("package/base.apk")?.ino());
    assert_eq!(counts(), (1,1,1,0));
    fs::write("replacement","split-a")?;
    assert_eq!(container::stored_file_and_digest("com.a").unwrap_err().kind(),ErrorKind::InvalidData);
    assert_eq!(counts(), (1,1,1,0));
    fs::write("mutate","1")?;
    assert_eq!(container::stored_file_and_digest("com.a").unwrap_err().kind(),ErrorKind::InvalidData);
    assert_eq!(counts(), (1,1,1,0));
    assert!(container::stored_file_and_digest("invalid").is_err());
    assert_eq!(counts(), (0,0,0,0));
""")

    def test_one_admitted_receipt(self):
        run_case(r"""
    let parts = [Split { name:"config".into(), digest:"split-a".into() }];
    let app = AdmittedApp(&parts);
    container::verify_admitted(app)?;
    assert_eq!(counts(), (1,1,1,1));
    fs::write("replacement","split-a")?;
    assert_eq!(container::verify_admitted(app).unwrap_err().kind(),ErrorKind::InvalidData);
    assert_eq!(counts(), (1,1,1,1));
    fs::write(MANIFEST_NAME,"split-b")?;
    assert_eq!(container::verify_admitted(app).unwrap_err().kind(),ErrorKind::PermissionDenied);
    assert_eq!(counts(), (1,1,0,0));
    fs::write(MANIFEST_NAME,"split-a")?;
    fs::write("split","different")?;
    assert!(container::verify_admitted(app).is_err());
    assert_eq!(counts(), (1,1,0,1));
    fs::write("split","split-a")?;
    fs::write("mutate","1")?;
    assert_eq!(container::verify_admitted(app).unwrap_err().kind(),ErrorKind::InvalidData);
    assert_eq!(counts(), (1,1,1,1));
""")
