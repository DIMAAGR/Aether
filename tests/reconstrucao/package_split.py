"""AET-247. Private fixtures for the APK and distribution module boundaries."""
import unittest
from zipfile import ZipFile

from .constant_modules import CORE
from .selecao import PACKAGE, ROOT, function, pilot


def stored(directory):
    # No external inflater in the standalone pilot. Preserve Stored, CRC,
    # limits and the parser. An attempted deflate path fails the probe.
    origin = ROOT / "src/shared/codecs/zip"
    dest = directory / "zip"
    dest.mkdir()
    for name in ("mod.rs", "directory.rs", "extraction.rs"):
        text = (origin / name).read_text()
        if name == "extraction.rs":
            text = text.replace(function(text, "ended"), "")
            text = "\n".join(line for line in text.splitlines() if not line.startswith("use miniz_oxide"))
            marker = "Method::Deflated => {"
            assert text.count(marker) == 2
            while marker in text:
                start = text.index(marker)
                end = text.index("\n            }", start) + len("\n            }")
                text = text[:start] + 'Method::Deflated => panic!("not a stored fixture"),' + text[end:]
        (dest / name).write_text(text)


def diagnostics(body, setup=lambda directory: None):
    root = (PACKAGE / "mod.rs").read_text()
    limits = root[root.index("pub use crate::core::constants::android::apk::{"):root.index("#[cfg(test)]\nmod tests")]
    owner = PACKAGE / "diagnostics.rs"
    imports = f'#[path="{owner}"] mod diagnostics;\npub use diagnostics::{{ApkError,ErrorKind}};\n'
    inspection = PACKAGE / "inspection"
    budget = (inspection / "mod.rs").read_text()
    inventory = (inspection / "inventory.rs").read_text()
    file = (inspection / "file.rs").read_text().replace("pub(in super::super) ", "")
    program = CORE + r"""
mod zip;
mod shared {
    pub mod algorithms {#[path="@SRC/shared/algorithms/checksum.rs"] pub mod checksum;}
    pub mod codecs {
        pub mod binary {#[path="@SRC/shared/codecs/binary/little_endian.rs"] pub mod little_endian;}
        #[path="@SRC/shared/codecs/entry_path.rs"] pub mod entry_path;
        pub(crate) use crate::zip;
    }
}
mod package {
use crate::shared::codecs::zip::{Entry,ZipArchive};
""" + imports + "\n" + limits + budget[budget.index("use crate::core::constants::android::apk::MANIFEST_ENTRY"):] + "\n"
    program += function(inventory, "read_manifest") + "\n" + function(file, "manifest_xml")
    program += "\npub fn check(){\n" + body + "\n}}\nfn main(){package::check()}"
    def prepare(directory):
        stored(directory)
        setup(directory)
    pilot(program.replace("@SRC", str(ROOT / "src")), prepare)


class PackageSplit(unittest.TestCase):
    def test_diagnostics(self):
        body = (PACKAGE / "mod.rs").read_text()
        self.assertIn("mod diagnostics;", body)
        self.assertIn("pub use diagnostics::{ApkError, ErrorKind};", body)
        owner = (PACKAGE / "diagnostics.rs").read_text()
        for part in ("pub struct ApkError", "pub enum ErrorKind", "impl From<ZipError>"):
            self.assertIn(part, owner)
            self.assertNotIn(part, body)
        self.assertNotIn("crate::core", owner)
        allowed = """#[cfg(feature = "keystore")]
use crate::core::constants::android::apk::{self as apk_limits, MANIFEST_ENTRY, RESOURCES_ENTRY};
pub use crate::core::constants::android::apk::{
    LIBRARY_ALIGNMENT, MAX_APK_SIZE, MAX_ENTRY_SIZE, MAX_MANIFEST_SIZE, MAX_TOTAL_EXTRACTED,
};"""
        self.assertEqual(body.count(allowed), 1)
        self.assertNotIn("crate::core", body.replace(allowed, ""))

    def test_errors(self):
        diagnostics(r"""
use crate::shared::codecs::zip::{ZipError,ZipErrorKind::*};
for (kind,label) in [(ErrorKind::Read,"leitura"),(ErrorKind::Archive,"zip"),
                     (ErrorKind::Manifest,"manifesto"),(ErrorKind::Dex,"dex"),
                     (ErrorKind::Library,"biblioteca")] {
    let failure=ApkError::new(kind,"ç");
    assert_eq!(kind.label(),label);
    assert_eq!(failure.to_string(),format!("{label}: ç"));
    assert_eq!(failure,failure.clone());
}
for (kind,label) in [(Truncated,"truncado"),(Malformed,"estrutura inválida"),
                     (Unsupported,"fora do recorte"),(Duplicate,"entrada duplicada"),
                     (Path,"caminho inválido"),(Limit,"limite"),(Checksum,"integridade")] {
    let error=ApkError::from(ZipError{kind,message:"fixture".into()});
    assert_eq!(error.kind,ErrorKind::Archive);
    assert_eq!(error.message,format!("{label}: fixture"));
}
""")

    def test_limits(self):
        def prepare(directory):
            for name in ["AndroidManifest.xml","elsewhere"]:
                with ZipFile(directory / (name + ".zip"), "w") as archive:
                    archive.writestr(name, b"sample")

        diagnostics(r"""
assert_eq!([MAX_APK_SIZE,MAX_MANIFEST_SIZE,MAX_ENTRY_SIZE,MAX_TOTAL_EXTRACTED,LIBRARY_ALIGNMENT],
           [268435456,4194304,67108864,268435456,16384]);
assert_eq!(&*manifest_xml(include_bytes!("AndroidManifest.xml.zip")).unwrap(),b"sample");
let missing=manifest_xml(include_bytes!("elsewhere.zip")).unwrap_err();
assert_eq!(missing.kind,ErrorKind::Manifest);
assert_eq!(missing.to_string(),"manifesto: AndroidManifest.xml ausente");
assert_eq!(manifest_xml(b"cut").unwrap_err().kind,ErrorKind::Archive);
""", prepare)

    def test_distribution(self):
        root = GAPPS.joinpath("mod.rs").read_text()
        for name, methods in [("archive", ["open", "walk", "unchanged", "unproven"]),
                              ("snapshot", ["copy", "inspect", "inventory", "sha256"])]:
            self.assertIn(f"mod {name};", root)
            text = GAPPS.joinpath(name + ".rs").read_text()
            for method in methods:
                self.assertIn(f"fn {method}(", text)
                self.assertNotIn(f"fn {method}(", root)
        self.assertIn("pub struct Distribution", root)
        self.assertIn("mod tests;", root)
        self.assertEqual(archive().count("self.unchanged()"), 1)
        self.assertEqual(snapshot().count("self.unchanged()?"), 1)

    def test_changed(self):
        check_distribution(r"""
    let old=File::create("package").unwrap();
    old.set_len(17).unwrap();
    let file=File::open("package").unwrap();
    let stamp=Stamp::of(&file.metadata().unwrap());
    let dist=Distribution{file,stamp};
    dist.unchanged().unwrap();
    fs::rename("package","saved").unwrap();
    File::create("package").unwrap().set_len(99).unwrap();
    dist.unchanged().unwrap();
    old.set_len(18).unwrap();
    assert_eq!(dist.unchanged().unwrap_err().kind,ErrorKind::Changed);
""")

    def test_sink(self):
        check_distribution(r"""
    let file=File::create("package").unwrap();
    let stamp=Stamp::of(&file.metadata().unwrap());
    let dist=Distribution{file,stamp};
    let part=Component{name:"unit".into(),group:String::new(),compressed:0,entry:String::new()};
    let mut bounded=Sink{data:vec![],limit:2};
    assert_eq!(dist.copy(&part,"a",&mut bounded).unwrap_err().kind,ErrorKind::Io);
    assert_eq!(bounded.data,b"xy");
    let mut first=Sink{data:vec![],limit:3};
    assert_eq!(dist.copy(&part,"a",&mut first).unwrap_err().kind,ErrorKind::Conflict);
    assert_eq!(first.data,b"xyz");
    let mut out=vec![];
    assert_eq!(dist.copy(&part,"b",&mut out).unwrap(),1);
    assert_eq!(out,b"b");
    dist.file.set_len(1).unwrap();
    out.clear();
    assert_eq!(dist.copy(&part,"b",&mut out).unwrap_err().kind,ErrorKind::Changed);
    assert_eq!(out,b"b"); // Caller must discard this output.
""")


GAPPS = PACKAGE / "gapps"


def archive():
    return (GAPPS / "archive.rs").read_text()


def snapshot():
    return (GAPPS / "snapshot.rs").read_text()


def check_distribution(case):
    source = (GAPPS / "mod.rs").read_text()
    types = source[source.index("#[derive(Clone, Copy, Debug, PartialEq, Eq)]"):
                   source.index("/// A recognized package")]
    stamp = archive().split("impl Stamp {", 1)[1].split("\n}", 1)[0]
    check = archive().split("fn unchanged(", 1)[1].split("\n    }", 1)[0]
    copy = snapshot().split("pub fn copy(", 1)[1].split("\n    }", 1)[0]
    pilot(r"""
use std::{fs::{self,File},fmt,io::{self,Read},os::unix::fs::MetadataExt};
struct Sink{data:Vec<u8>,limit:usize}
impl io::Write for Sink{
    fn write(&mut self,data:&[u8])->io::Result<usize>{
        let n=data.len().min(self.limit-self.data.len());
        if n==0{return Err(io::ErrorKind::BrokenPipe.into())}
        self.data.extend_from_slice(&data[..n]);
        Ok(n)
    }
    fn flush(&mut self)->io::Result<()>{Ok(())}
}
""" + types + "\nimpl Stamp {" + stamp + r"""
}
struct Distribution{file:File,stamp:Stamp}
impl Distribution {
    fn walk(&self,_:&Component,mut visit:impl FnMut(&str,u64,&mut dyn Read)->Result<(),GappsError>)
        -> Result<(),GappsError>{
        for (name,mut data) in [("a",b"xyz".as_slice()),("b",b"b"),("a",b"second")]{
            visit(name,data.len() as u64,&mut data)?;
        }
        self.unchanged()
    }
    fn unchanged(""" + check + "\n    }\n    pub fn copy(" + copy + "\n    }\n}\nfn main(){\n" + case + "\n}")
