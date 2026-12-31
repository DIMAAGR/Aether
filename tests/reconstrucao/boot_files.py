"""Check allocation scaling and the exact textual contracts of boot inputs."""
import unittest

from .private_objects import ENTRY
from .selecao import ROOT, function
from .constant_modules import pilot
from .system_split import profile_source

APP = ROOT / "src/core/app/activity"
ALLOCATOR = ENTRY.split("fn main()", 1)[0]
COMMON = r"""
use std::{collections::BTreeSet, io::{self,ErrorKind}};
const BAD: ErrorKind = ErrorKind::InvalidData;
fn allocations<T>(run: impl FnOnce() -> T) -> (T, usize) {
    NEW.store(0, Relaxed);
    RESIZE.store(0, Relaxed);
    let value = run();
    (value, NEW.load(Relaxed) + RESIZE.load(Relaxed))
}
"""


class BootFiles(unittest.TestCase):
    def test_mutable_property_paths(self):
        source = (APP / "boot_files.rs").read_text()
        owner = (ROOT / "src/subsystems/android/properties/mod.rs").read_text()
        self.assertEqual(source.count("fn empty_area("), 0)
        self.assertIn("use crate::android::properties::empty_area;", source)
        constants = owner[owner.index("const AREA_SIZE:"):owner.index("fn invalid(")]
        area = constants + function(owner, "empty_area")
        helpers = source[source.index("const PROPERTY_PREFIX:"):source.index("fn build_properties(")]
        pilot(ALLOCATOR + COMMON + area + helpers + function(source, "properties") + r"""
use std::io::Write;
use crate::core::constants::units::KIB;
type File = Vec<u8>;
fn build_properties(_: &File, _: &mut File) -> io::Result<()> { Ok(()) }
fn sha256_hex(_: &[u8]) -> &'static str { "digest" }
struct Area(u64);
impl Area {
    fn metadata(self) -> io::Result<Self> { Ok(self) }
    fn len(&self) -> u64 { self.0 }
}
fn source(root: &File, path: &str) -> io::Result<Area> {
    assert!(["debug_prop", "dalvik_runtime_prop", "timezone_prop"].iter().any(|n| path.contains(n)));
    Ok(Area(if root.is_empty() { 1 } else { 131072 }))
}
fn create(root: &File, path: &str, bytes: &[u8]) -> io::Result<()> {
    if path == "/mutable-properties.txt" { assert_eq!(bytes, root); }
        else {
            assert_eq!(bytes.len(), 131072);
            assert_eq!(&bytes[..16], &[112,0,0,0,0,0,0,0,0x50,0x52,0x4f,0x50,0xab,0xd0,0x6e,0xfc]);
            assert!(bytes[16..].iter().all(|b| *b == 0));
        }
    Ok(())
}
fn main() {
    assert_eq!(properties(&vec![], &mut vec![], false).unwrap_err().kind(), BAD);
    let mut counts = Vec::new();
    for launch in [false, true] {
        let mut names = vec!["system", "debug", "dalvik_runtime", "timezone",
                             "binder_cache_system_server", "default"];
        if launch { names.extend(["config", "bootanim_system", "boot_status",
                                  "exported3_system", "camera_config"]); }
        names.extend(["retaildemo", "crashrecovery", "system_lmk", "powerctl"]);
        let expected: String = names.iter().map(|n|
            format!("/dev/__properties__/u:object_r:{n}_prop:s0\n")).collect();
        let mut manifest = Vec::with_capacity(128);
        let root = expected.into_bytes();
        let (result, count) = allocations(|| properties(&root, &mut manifest, launch));
        result.unwrap();
        assert_eq!(manifest, if launch {
            "file /dev/__properties__/u:object_r:init_service_status_private_prop:s0 digest 0 0\n"
        } else { "" }.as_bytes());
        println!("mutable launch={launch} allocations={count}");
        counts.push(count);
    }
    assert!(counts.iter().all(|&n| n <= 2));
}
""")

    def test_mount_rows(self):
        code = function((APP / "boot_files.rs").read_text(), "mounts")
        pilot(ALLOCATOR + COMMON + code + r"""
fn main() {
    let rw = format!("53ef{}", "0".repeat(236));
    let mut ro = rw.clone();
    ro.replace_range(160..162,"01");
    let rows = format!(
        "dir /etc\nfs /apex/z/path {ro}\nfs /system/lib {ro}\nfs /other ignored\n\
         fs /data/system {rw}\nfs /apex/data/a {ro}\nfs /apex/system {ro}\n\
         fs /apex/alpha/a {ro}\nfs /apex/z/second {ro}\n"
    );
    let expected = concat!(
        "alpha /apex/alpha ext4 ro 0 0\n",
        "data /apex/data ext4 ro 0 0\n",
        "data /data ext4 rw 0 0\n",
        "system /apex/system ext4 ro 0 0\n",
        "system /system ext4 ro 0 0\n",
        "z /apex/z ext4 ro 0 0\n"
    );
    for bad in [
        rows.replace("/data/system", "/data/local"),
        rows.replace("/system/lib","/vendor/lib"),
        format!("{rows}fs /other bad extra"),
        format!("{rows}fs /other"),
        format!("{rows}fs /apex//n {ro}"),
        format!("{rows}fs /apex/./n {ro}"),
        format!("{rows}fs /apex/../n {ro}"),
        format!("{rows}fs /system/b {rw}"),
        format!("{rows}fs /apex/z/b {rw}"),
        format!("{rows}fs /system/b {}",ro.replace("53ef","aaaa")),
        format!("{rows}fs /apex/z/b {}",ro.replace("53ef","53xx")),
        format!("{rows}fs /data/system {}", &rw[..239]),
    ] { assert_eq!(mounts(&bad).unwrap_err().kind(),BAD); }
    let many=rows.repeat(500);
    let (single,a)=allocations(||mounts(&rows));
    let (repeated,b)=allocations(||mounts(&many));
    assert_eq!(single.unwrap(),expected);
    assert_eq!(repeated.unwrap(),expected);
    println!("mount allocations single={a} repeated={b}");
    assert_eq!(a,b,"allocations grew for duplicate mounts");
}
""")

    def test_configuration_paths(self):
        code = function(profile_source("libraries"), "base_without_library_config").removeprefix("pub(super) ")
        pilot(ALLOCATOR + COMMON + code + r"""
fn main() {
    let rows = concat!(
        "dir /a\ndir /a 0 0\ndir /a 0 0 755\n",
        "file /a/b h\nfile /a/c h 0 0\nfile /a/d h 0 0 644\n",
        "fs /a/b x\nalias /x/y /vendor/etc/sysconfig2/lib\n",
        "dir /vendor/etc2/permissions\nfile /etc/folder/sysconfig a\n",
        "alias /é\t/system/lib64/a.so\r\n"
    );
    for bad in [
        "", " ", "dir", "dir /abc 1", "dir /a 0 0 755 extra",
        "file /a", "file /a h 1", "file /a h 0 0 644 extra",
        "fs /a", "fs /a h extra", "alias /a", "alias /a /b extra",
        "unknown /etc/sysconfig h", "alias /etc/permissions /a extra",
        "dir /abc\n\n", "file /a\ndir /etc/sysconfig",
    ] { assert_eq!(base_without_library_config(bad).unwrap_err().kind(),BAD); }
    for bad in [
        "dir /", "dir a", "dir /a/", "dir //a", "dir /./b", "fs /a/../b h",
        "alias /a /system/etc/permissions", "alias /a relative",
        "alias /vendor/etc/sysconfig /public", "file /etc/permissions/a h",
        "dir /etc/etc/permissions", "dir /etc/sysconfig\nunknown /a",
    ] {
        assert_eq!(base_without_library_config(bad).unwrap_err().kind(), ErrorKind::Unsupported);
    }
    let text=rows.repeat(500);
    let (result,count)=allocations(||base_without_library_config(&text));
    result.unwrap();
    println!("configuration allocations={count}");
    assert_eq!(count,0,"allocations for validated manifest rows");
}
""")
