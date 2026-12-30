"""Compile only the selected functions. Synthetic files live in a private tempdir."""
from pathlib import Path
import re
import subprocess
import tempfile
import unittest
import warnings
import zipfile


from .container_source import container_package_source, container_source

ROOT = Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "src/subsystems/android/package"


def function(source, name):
    match = re.search(r"^(?:pub\(super\) |pub\(crate\) )?fn " + name + r"\b.*?^}", source, re.M | re.S)
    if not match:
        raise AssertionError(name)
    return match.group()


def pilot(body, setup=lambda directory: None, *, features=()):
    with tempfile.TemporaryDirectory() as tmp:
        directory = Path(tmp)
        setup(directory)
        (directory / "pilot.rs").write_text("#![allow(dead_code, unused_imports)]\n" + body)
        flags = [flag for name in features for flag in ("--cfg", f'feature="{name}"')]
        subprocess.run(["rustc", "--edition", "2024", *flags, "pilot.rs"], check=True, cwd=directory)
        subprocess.run(["./pilot"], check=True, cwd=directory)


class Selection(unittest.TestCase):
    def test_receipt_replaced_during_hash(self):
        container = container_source("location")
        files = (ROOT / "src/platforms/macos/private_files/mod.rs").read_text()
        names = ["receipt", "stored_with_digest", "stored_mapped_with_digest", "located"]
        for new in ["versioned_receipt", "stored_checked", "with_receipt"]:
            if f"fn {new}" in container:
                names.append(new)
        consumers = container_package_source() + "\n".join(function(container, n) for n in names)
        pilot(r"""
use std::{fs::{self, File}, io::{self, ErrorKind}, sync::atomic::{AtomicUsize, Ordering::SeqCst}};
static LOOKUPS: AtomicUsize = AtomicUsize::new(0);
static READS: AtomicUsize = AtomicUsize::new(0);
static HASHES: AtomicUsize = AtomicUsize::new(0);
const MANIFEST_NAME: &str = "receipt";
const MANIFEST_LIMIT: usize = 64;
struct Manifest { package: String }
impl Manifest {
    fn parse(bytes: &[u8]) -> Result<Self, String> {
        Ok(Self { package: String::from_utf8(bytes.to_vec()).unwrap() })
    }
}
mod platforms { pub mod memory { pub mod file { pub struct ReadOnlyMap; } } }
mod files {
    use super::*;
    pub fn open(_: &File, _: &[u8], _: bool, _: bool, _: bool) -> io::Result<File> {
        File::open(MANIFEST_NAME)
    }
    pub fn read_versioned_object(_: &File, _: &[u8], _: usize) -> io::Result<(Vec<u8>, fs::Metadata)> {
        READS.fetch_add(1, SeqCst);
        Ok((fs::read(MANIFEST_NAME)?, fs::metadata(MANIFEST_NAME)?))
    }
    pub fn read_object(dir: &File, name: &[u8], limit: usize) -> io::Result<(Vec<u8>, u64)> {
        read_versioned_object(dir, name, limit).map(|(bytes,_)| (bytes, 0))
    }
""" + function(files, "same_version") + r"""
}
fn invalid(reason: impl std::fmt::Display) -> io::Error { io::Error::new(ErrorKind::InvalidData, reason.to_string()) }
fn package_name(name: &str) -> bool { name == "com.a" }
fn home() -> io::Result<()> { Ok(()) }
fn root(_: &(), _:bool) -> io::Result<()> { Ok(()) }
fn locate(_: &(), _: &str) -> io::Result<File> {
    LOOKUPS.fetch_add(1, SeqCst);
    File::open(".")
}
fn hash() -> io::Result<String> {
    HASHES.fetch_add(1, SeqCst);
    if fs::exists("replacement")? { fs::rename("replacement", MANIFEST_NAME)?; }
    Ok("checked".into())
}
fn base_with_digest(_: &File, _: &Manifest) -> io::Result<(Vec<u8>,String)> { Ok((vec![1], hash()?)) }
fn base_mapped_with_digest(_: &File, _: &Manifest) -> io::Result<(platforms::memory::file::ReadOnlyMap,String)> {
    Ok((platforms::memory::file::ReadOnlyMap, hash()?))
}
mod container {
    use super::*;
""" + consumers + r"""
}
fn main() {
    assert!(container::stored_with_digest("invalid").is_err());
    fs::write(MANIFEST_NAME,"com.a").unwrap();
    for mapped in [false,true] {
        for swap in [false,true] {
            if swap { fs::write("replacement","com.a").unwrap(); }
            let result = if mapped { container::stored_mapped_with_digest("com.a").map(|r|r.2) }
                         else { container::stored_with_digest("com.a").map(|r|r.2) };
            assert_eq!(LOOKUPS.swap(0, SeqCst),1);
            assert_eq!(READS.swap(0, SeqCst),1);
            assert_eq!(HASHES.swap(0, SeqCst),1);
            if swap { assert_eq!(result.err().map(|e|e.kind()), Some(ErrorKind::InvalidData)); }
            else { assert_eq!(result.unwrap(),"checked"); }
        }
    }
    fs::write(MANIFEST_NAME,"com.b").unwrap();
    assert!(container::stored_with_digest("com.a").is_err());
    assert_eq!(HASHES.load(SeqCst),0);
}
""")

    def test_manifest_reader_and_cache(self):
        target = PACKAGE / "inspection"
        sources = [target.with_suffix(".rs")] if not target.is_dir() else sorted(target.glob("*.rs"))
        source = "\n".join(p.read_text() for p in sources)
        self.assertEqual(source.count("ZipArchive::peek(file, MANIFEST, MAX_MANIFEST_SIZE)"), 1)
        self.assertEqual(source.count(".find(MANIFEST)"), 1)
        self.assertEqual({p.stem for p in sources}, {"file", "native", "inventory", "mod"})
        rules = (PACKAGE / "contents.rs").read_text().split("const RULES: u64 = {")[1].split("};")[0]
        for p in sources:
            self.assertEqual(rules.count(f'include_bytes!("inspection/{p.name}")'), 1)
        self.assertNotIn('include_bytes!("inspection.rs")', rules)

    def test_preview_is_not_archive_validation(self):
        # Real directory reader, stored entries only. The DEFLATE dependency
        # is deliberately unreachable in this standalone rustc pilot.
        shared = ROOT / "src/shared"
        z = shared / "codecs/zip"
        declarations = (z / "mod.rs").read_text()
        declarations = declarations[declarations.index("use std::fmt;"):declarations.index("#[cfg(test)]")]
        def setup(directory):
            with warnings.catch_warnings():
                warnings.simplefilter("ignore", UserWarning)
                with zipfile.ZipFile(directory / "sample.apk", "w") as archive:
                    archive.writestr("AndroidManifest.xml", b"preview")
                    archive.writestr("duplicate", b"a")
                    archive.writestr("duplicate", b"b")

        pilot(f"""
#[path = "{shared}"]
mod shared {{
    pub mod algorithms {{ pub mod checksum; }}
    pub mod codecs {{
        pub mod binary {{ pub mod little_endian; }}
        pub mod entry_path;
    }}
}}
#[path = "{z / 'directory.rs'}"]
mod directory;
{declarations}
""" + r"""
impl ZipArchive<'_> {
    fn read(&self, _: &Entry, _: u64) -> Result<std::borrow::Cow<'_, [u8]>, ZipError> {
        unreachable!("compressed input")
    }
}
fn main() {
    let file = std::fs::File::open("sample.apk").unwrap();
    assert_eq!(ZipArchive::peek(&file, "AndroidManifest.xml", 7).unwrap().unwrap(), b"preview");
    assert!(ZipArchive::peek(&file, "AndroidManifest.xml", 6).is_err());
    let bytes = std::fs::read("sample.apk").unwrap();
    assert_eq!(ZipArchive::parse(&bytes).unwrap_err().kind, ZipErrorKind::Duplicate);
}
""", setup)
        file = PACKAGE / "inspection/file.rs"
        self.assertTrue(file.exists(), "preview and full archive validation still interleaved")
        source = file.read_text()
        self.assertIn("manifest::parse_platform", source)
        self.assertIn("manifest::parse", source)
        self.assertIn("ZipArchive::parse(bytes)?", source)
