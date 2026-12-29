"""Independent Python archives, production ZIP reader, isolated offline dependency graph."""
import io
from pathlib import Path
import struct
import subprocess
import tempfile
import unittest
import warnings
import zipfile

from .selecao import ROOT, PACKAGE, function
from .wire_text import HARNESS


def sample(entries):
    data = io.BytesIO()
    with warnings.catch_warnings(), zipfile.ZipFile(data, "w") as out:
        warnings.simplefilter("ignore", UserWarning)
        for name, payload, method in entries:
            out.writestr(zipfile.ZipInfo(name), payload, method)
    return bytearray(data.getvalue())


def pilot(body, files, *, replace_before_map=False):
    shared = ROOT / "src/shared"
    src = shared / "codecs/zip"
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)
        for name, data in files.items():
            (path / name).write_bytes(data)
        (path / "Cargo.toml").write_text("""
[package]
name = "zip-pilot"
version = "0.0.0"
edition = "2024"
[dependencies]
miniz_oxide = "=0.9.1"
[features]
keystore = []
[[bin]]
name = "pilot"
path = "main.rs"
[profile.dev]
debug = 0
incremental = false
""")
        packages = (ROOT / "Cargo.lock").read_text().split("[[package]]")
        locked = [p for p in packages if p.strip().splitlines()[0] in
                  ('name = "miniz_oxide"', 'name = "adler2"')]
        assert len(locked) == 2
        (path / "Cargo.lock").write_text("[[package]]".join([packages[0], *locked, """
name = "zip-pilot"
version = "0.0.0"
dependencies = ["miniz_oxide"]
"""]))
        # Count real directory searches without counting an EOCD read as an admission.
        for file in src.glob("*.rs"):
            source = file.read_text()
            if file.name == "directory.rs":
                anchor = "let target = name.as_bytes();"
                assert source.count(anchor) == 1
                source = source.replace(anchor, anchor + " crate::LOOKUPS.fetch_add(1,crate::Relaxed);")
            (path / file.name).write_text(source)
        visit = function((PACKAGE / "inspection/file.rs").read_text(), "with_peeked_entry")
        if replace_before_map:
            point = "let meta = file.metadata()?;"
            assert visit.count(point) == 1
            visit = visit.replace(point, 'fs::write("first",fs::read("second")?)?;' + point)
        (path / "main.rs").write_text("#![allow(dead_code,unused_imports)]\n" +
            HARNESS.split("const VALUES:")[0].replace("use wire::{Reader, Writer};", "") +
            f'#[path="{shared}"]' + r"""
mod shared {
    pub mod algorithms { pub mod checksum; }
    pub mod codecs {
        pub mod binary { pub mod little_endian; }
        pub mod entry_path;
    }
}
#[path="mod.rs"] mod zip;
use zip::{ZipArchive, ZipFile, ZipErrorKind};
use std::{fs::{self,File}, io::{self, Read}};
static LOOKUPS: AtomicUsize = AtomicUsize::new(0);
mod platforms { pub mod memory { pub mod file {
    use super::super::super::*;
    pub struct ReadOnlyMap(File, Vec<u8>);
    impl ReadOnlyMap {
        pub fn new(f:File,n:usize)->io::Result<Self>{
            use std::os::unix::fs::FileExt;
            let mut bytes=vec![0;n]; f.read_exact_at(&mut bytes,0)?;
            Ok(Self(f,bytes))
        }
        pub fn metadata(&self)->io::Result<fs::Metadata>{self.0.metadata()}
    }
    impl std::ops::Deref for ReadOnlyMap {
        type Target=[u8];
        fn deref(&self)->&[u8]{&self.1}
    }
}}}
""" + visit + "\nfn main() {\n" + body + "\n}")
        subprocess.run(["cargo", "run", "--offline", "--locked", "-j1", "--features",
                        "keystore"], cwd=path, check=True)


class ZipReader(unittest.TestCase):
    def test_directory(self):
        entries = [(f"{i:03}", b"x", 0) for i in range(128)]
        data = sample(entries)
        start = data.index(b"PK\x01\x02")
        reverse = data[:start] + b"".join(data[i:i+49] for i in
                                         reversed(range(start, len(data)-22, 49))) + data[-22:]
        mismatch = data.copy()
        mismatch[30] ^= 1
        overlap = data.copy()
        struct.pack_into("<II", overlap, start + 20, 2, 2)
        pilot(r"""
let bytes=fs::read("ordered").unwrap();
let (archive,cost)=measured(|| ZipArchive::parse(&bytes).unwrap());
let file=File::open("ordered").unwrap();
let (disk,dcost)=measured(||ZipFile::open(file).unwrap());
assert_eq!(archive.entries(),disk.entries());
let rev=fs::read("reverse").unwrap();
let backwards=ZipArchive::parse(&rev).unwrap();
assert!(backwards.entries().iter().eq(archive.entries().iter().rev()));
for (file,kind) in [("bad",ZipErrorKind::Malformed),("overlap",ZipErrorKind::Malformed),
                     ("dupe",ZipErrorKind::Duplicate)] {
    assert_eq!(ZipArchive::parse(&fs::read(file).unwrap()).unwrap_err().kind,kind);
    assert_eq!(ZipFile::open(File::open(file).unwrap()).unwrap_err().kind(),InvalidData);
}
eprintln!("memory={cost:?} disk={dcost:?}");
assert!(cost.0<=130 && dcost.0<=132 && cost.1==0 && dcost.1==0);
""", dict(ordered=data, reverse=reverse, bad=mismatch, overlap=overlap,
          dupe=sample(entries[:1]*2)))

    def test_count(self):
        files = {}
        for n in [0, 65534, 65535]:
            data = sample([])
            struct.pack_into("<HH", data, 8, n, n)
            files[str(n)] = data
        pilot(r"""
assert!(ZipArchive::parse(&fs::read("0").unwrap()).unwrap().entries().is_empty());
assert_eq!(ZipArchive::parse(&fs::read("65535").unwrap()).unwrap_err().kind,ZipErrorKind::Unsupported);
let bytes=fs::read("65534").unwrap();
let (err,cost)=measured(||ZipArchive::parse(&bytes).unwrap_err());
assert_eq!(err.kind,ZipErrorKind::Truncated);
assert!(err.message.contains("entrada 0"));
eprintln!("allocations before error={cost:?}");
assert!(cost.0<=1);
""", files)

    def test_buffer(self):
        data = sample([("s", b"a"*32768, 0), ("d", b"a"*32768, 8)])
        bad = data.copy()
        bad[31] ^= 1
        pilot(r"""
let bytes=fs::read("both").unwrap();
let archive=ZipArchive::parse(&bytes).unwrap();
let disk=ZipFile::open(File::open("both").unwrap()).unwrap();
let mut grows=0;
for e in disk.entries() {
    let (value,cost)=measured(||disk.read(e,32768).unwrap());
    eprintln!("{} {cost:?}",e.name);
    grows+=cost.1;
    assert_eq!(value,vec![b'a';32768]);
    assert_eq!(archive.read(e,32768).unwrap().as_ref(),value);
    let mut emitted=Vec::new();
    archive.read_stream(e,32768,|part|emitted.extend_from_slice(part)).unwrap();
    assert_eq!(emitted,value);
    assert_eq!(disk.read(e,32767).unwrap_err().kind(),io::ErrorKind::FileTooLarge);
}
let bad=ZipFile::open(File::open("corrupt").unwrap()).unwrap();
assert_eq!(bad.read(&bad.entries()[0],32768).unwrap_err().kind(),InvalidData);
File::create("both").unwrap();
assert_eq!(disk.read(&disk.entries()[0],32768).unwrap_err().kind(),io::ErrorKind::UnexpectedEof);
assert_eq!(grows,0);
""", dict(both=data, corrupt=bad))

    def test_preview(self):
        target = "resources.arsc"
        data = sample([(target, b"table", 0)])
        bad = data.copy()
        bad[30+len(target)] ^= 1
        pilot(r"""
let mut counts=Vec::new();
for (file,limit,error) in [("absent",5,false),("stored",5,false),("deflated",16,false),
                           ("corrupt",5,true),("stored",4,true)] {
    let mut calls=0;
    let f=File::open(file).unwrap();
    LOOKUPS.store(0,Relaxed);
    let result=with_peeked_entry(&f,"resources.arsc",limit,|b|{
        calls+=1; assert_eq!(b,b"table");
    });
    counts.push(LOOKUPS.load(Relaxed));
    assert_eq!(result.is_err(),error);
    assert_eq!(calls,usize::from(!error && file!="absent"));
}
eprintln!("lookups={counts:?}");
assert_eq!(counts,[1;5]);
""", dict(stored=data, absent=sample([]), corrupt=bad,
          deflated=sample([(target, b"table", 8)])))

    def test_changed_size(self):
        # Rewrite the same inode just before the adapter checks the map length.
        # Both versions are valid in isolation and have different lengths.
        pilot(r"""
let f=File::open("first").unwrap();
let mut calls=0;
let result=with_peeked_entry(&f,"resources.arsc",16,|_|calls+=1);
let lookups=LOOKUPS.load(Relaxed);
assert_eq!(ZipArchive::peek(&f,"resources.arsc",16).unwrap().unwrap(),b"replacement");
eprintln!("lookups={lookups} visits={calls}");
assert_eq!(calls,0);
assert_eq!(lookups,1);
assert_eq!(result.unwrap_err().kind(),InvalidData);
""", dict(first=sample([("resources.arsc", b"a", 0)]),
          second=sample([("resources.arsc", b"replacement", 0)])), replace_before_map=True)
