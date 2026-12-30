"""Private, inert AArch64 packages. No executable mapping or APK installation."""
from hashlib import sha256
from pathlib import Path
import struct
import subprocess
import tempfile
import tomllib
import unittest

from .selecao import PACKAGE, ROOT, function
from .zip_reader import sample


def artifacts():
    size = 16384
    elf = bytearray(size)
    struct.pack_into("<16sHHIQQQIHHHHHH", elf, 0, b"\x7fELF\2\1\1", 3, 183, 1,
                     0, 64, 0, 0, 64, 56, 1, 0, 0, 0)
    struct.pack_into("<IIQQQQQQ", elf, 64, 1, 5, 0, 0, 0, size, size, size)
    name = "lib/arm64-v8a/libunit.so"
    filler = b"A" * (size - 61 - len(name))
    return {"lib": elf, "direct": sample([("f", filler, 0), (name, elf, 0)]),
            "compressed": sample([(name, elf, 8)]),
            "unaligned": sample([(name, elf, 0)]), "empty": sample([]), "bad": b"not an apk"}


def manifest(path):
    # Restrict this offline compilation to the two reachable dependency trees.
    versions = {"miniz_oxide": "0.9.1", "sha2": "0.11.0"}
    packages = (ROOT / "Cargo.lock").read_text().split("[[package]]")
    graph = {}
    for section in packages[1:]:
        row = tomllib.loads(section)
        graph.setdefault(row["name"], []).append((section, row))
    pending, selected = list(versions), {}
    while pending:
        name = pending.pop()
        if name in selected:
            continue
        (section, row), = graph[name]
        selected[name] = section
        pending.extend(d.split()[0] for d in row.get("dependencies", []))
    lock = "[[package]]".join([packages[0], *selected.values(), """
name = "image-pilot"
version = "0.0.0"
dependencies = ["miniz_oxide", "sha2"]
"""])
    (path / "Cargo.lock").write_text(lock)
    (path / "Cargo.toml").write_text("""
[package]
name = "image-pilot"
edition = "2024"
version = "0.0.0"
[[bin]]
name = "pilot"
path = "main.rs"
[profile.dev]
debug = 0
incremental = false
[dependencies]
""" + "".join(f'{n} = "={v}"\n' for n, v in versions.items()))


def exercise(case):
    src = ROOT / "src"
    linux = (src / "subsystems/linux/mod.rs").read_text()
    native = PACKAGE / "inspection/native.rs"
    parent = (PACKAGE / "mod.rs").read_text()
    insp = (PACKAGE / "inspection/mod.rs").read_text()
    mac = (src / "platforms/macos/thread_pointer/library.rs").read_text()
    digest = (src / "shared/algorithms/digest.rs").read_text()
    anchor = "fn sha256_hex(bytes: &[u8]) -> String {"
    assert digest.count(anchor) == 1
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)
        manifest(path)
        for name, data in artifacts().items():
            (path / name).write_bytes(data)
            (path / (name + ".hash")).write_text(sha256(data).hexdigest())
        (path / "digest.rs").write_text(digest.replace(
            anchor, anchor + "\ncrate::HASHES.lock().unwrap().push(bytes.len());"))
        start = parent.index("pub use crate::core::constants::android::apk::{")
        types = parent[start:parent.index("};", start) + 2]
        types += "\nmod inventory {\n" + function(
            (PACKAGE / "inventory.rs").read_text(), "native_abi") + "\n}"
        stages = linux[linux.index("pub fn admit_package_code("):linux.index("/// What may run of")]
        segment = mac.index("pub(crate) struct CodeSegment")
        structs = mac[mac.rindex("#[derive", 0, segment):mac.index("static PACKAGE_CODE")]
        body = FRAME.replace("@SRC", str(src)).replace("@DIGEST", str(path / "digest.rs"))
        body = body.replace("@TYPES", types).replace("@NATIVE", str(native))
        body = body.replace("@BUDGET", insp[insp.index("struct Budget"):])
        body = body.replace("@STRUCTS", structs)
        (path / "main.rs").write_text(body + stages + "\nfn main(){\n" + case + "\n}")
        subprocess.run(["cargo", "run", "--offline", "--locked", "-j1"], cwd=path, check=True)


FRAME = r'''
#![allow(dead_code,unused_imports,unexpected_cfgs)]
use std::{sync::Mutex, fs::File, io::ErrorKind::*};
static HASHES: Mutex<Vec<usize>> = Mutex::new(Vec::new());
static STAGES: Mutex<Vec<&str>> = Mutex::new(Vec::new());
static PUBLISHED: Mutex<Vec<Vec<platforms::thread_pointer::CodeImage>>> = Mutex::new(Vec::new());
mod core {#[path="@SRC/core/constants/mod.rs"] pub mod constants;}
mod shared {
    #[path="@SRC/shared/protection_display.rs"] pub mod protection_display;
    pub mod algorithms {
        #[path="@DIGEST"] pub mod digest;
        #[path="@SRC/shared/algorithms/checksum.rs"] pub mod checksum;
    }
    pub mod codecs {
        pub mod binary {#[path="@SRC/shared/codecs/binary/little_endian.rs"] pub mod little_endian;}
        #[path="@SRC/shared/codecs/entry_path.rs"] pub mod entry_path;
        #[path="@SRC/shared/codecs/zip/mod.rs"] pub mod zip;
    }
}
mod subsystems {pub mod execution {#[path="@SRC/subsystems/execution/elf/mod.rs"] pub mod elf;}}
mod platforms {
    pub mod stages {
        pub fn timed_bytes<T>(label:&'static str,_:u64,f:impl FnOnce()->T)->T {
            crate::STAGES.lock().unwrap().push(label); f()
        }
    }
    pub mod thread_pointer {
        @STRUCTS
        pub fn admit_package_code(code:Vec<CodeImage>)->std::io::Result<()> {
            crate::PUBLISHED.lock().unwrap().push(code); Ok(())
        }
    }
}
mod android {pub mod package {
    #[path="@SRC/subsystems/android/package/diagnostics.rs"] mod diagnostics;
    pub use diagnostics::{ApkError, ErrorKind};
    @TYPES
    mod inspection {
        use super::{ApkError, ErrorKind, MAX_TOTAL_EXTRACTED};
        use crate::shared::codecs::zip::{Entry, ZipArchive};
        @BUDGET
        #[path="@NATIVE"] pub mod native;
    }
    pub(crate) use inspection::native::*;
}}
'''


class NativeAdmission(unittest.TestCase):
    def test_direct(self):
        exercise(r'''
let a=File::open("direct").unwrap();
let c=File::open("compressed").unwrap();
let (d,l,z)=(include_str!("direct.hash"),include_str!("lib.hash"),include_str!("compressed.hash"));
let list=admit_package_code(&[(&a,d),(&c,z)]).unwrap();
let item=(Some("lib/arm64-v8a/libunit.so".to_owned()), l.to_owned());
assert_eq!(list,[item.clone(),(None,d.to_owned()),item]);
let groups=PUBLISHED.lock().unwrap();
assert_eq!(groups.len(),1);
assert_eq!(groups[0].len(),3);
for (i,image) in groups[0].iter().enumerate(){
    assert_eq!(image.digest,list[i].1);
    assert_eq!(image.segments.len(),1);
    let s=&image.segments[0];
    assert_eq!((s.offset,s.size,s.data),(if i==1{16384}else{0},16384,0));
    assert!(image.late.is_none());
}
assert_eq!(&*STAGES.lock().unwrap(),&["images.read","images.hash","images.inspect"].repeat(2));
let hashes=std::mem::take(&mut *HASHES.lock().unwrap());
println!("hashed sizes {hashes:?}");
let direct=include_bytes!("direct");
let compressed=include_bytes!("compressed");
assert_eq!(android::package::native_code_images(direct).unwrap()[1].digest,d);
assert_eq!(android::package::native_code_images(compressed).unwrap().len(),1);
assert_eq!(android::package::native_code_images(include_bytes!("unaligned")).unwrap().len(),1);
assert!(android::package::native_code_images(include_bytes!("empty")).unwrap().is_empty());
assert_eq!(*HASHES.lock().unwrap(),[16384,direct.len(),16384,16384]);
assert_eq!(hashes,[direct.len(),16384,compressed.len(),16384]);
''')

    def test_refusal(self):
        exercise(r'''
let a=File::open("direct").unwrap();
let bad=File::open("bad").unwrap();
let d=include_str!("direct.hash");
assert_eq!(admit_package_code(&[(&a,d),(&bad,d)]).unwrap_err().kind(),PermissionDenied);
assert_eq!(STAGES.lock().unwrap().split_off(3),["images.read","images.hash"]);
assert_eq!(admit_package_code(&[(&bad,include_str!("bad.hash"))]).unwrap_err().kind(),InvalidData);
std::fs::write("direct",include_bytes!("compressed")).unwrap();
assert_eq!(admit_package_code(&[(&a,d)]).unwrap_err().kind(),PermissionDenied);
assert!(PUBLISHED.lock().unwrap().is_empty());
''')
