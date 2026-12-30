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
