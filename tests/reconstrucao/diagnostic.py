"""AET-248. Drive the real worker log, receipt and redaction paths with private files."""
import sys
import unittest

from .path_open import directory_reader, path_reader
from .selecao import ROOT, pilot


MODULE = ROOT / "src/core/app/activity/diagnostics"


def exercise(body):
    path = MODULE / "mod.rs" if MODULE.is_dir() else MODULE.with_suffix(".rs")
    # The standalone pilot does not enable keystore, which gates logs in mod.rs.
    constants = ROOT / "src/core/constants"
    utf8 = ROOT / "src/shared/codecs/utf8.rs"
    # Scratch and Rotation are linked but not exercised. Their host adapters
    # must never be reached. Keep the real Darwin open flags for log readers.
    pilot(r"""
extern crate self as libc;
pub const O_NOFOLLOW: i32 = 0x100;
pub const O_NONBLOCK: i32 = 4;
pub const O_DIRECTORY: i32 = 0x100000;
mod reader {
""" + path_reader() + r"""
    pub use self::platforms::private_files;
}
mod platforms {
    pub use crate::reader::private_files;
    pub mod runtime {
        pub fn root() -> std::path::PathBuf { unreachable!() }
    }
}
mod shared { pub mod codecs {
    #[path = """ + f'"{utf8}"' + r"""] pub mod utf8;
}}
mod core {
#[path = """ + f'"{constants}"' + r"""] pub mod constants {
    pub mod environment;
    pub mod logs;
    pub mod units;
}
pub mod app { pub mod activity {
use std::{fs::{self, File}, io::{self, Read, Write, Seek}, path::Path,
           os::unix::fs::MetadataExt, process::{Command, Stdio}};
mod private_files {
    use super::*;
""" + directory_reader() + r"""
    pub struct Held;
    impl Held { pub fn exclusive(_: File) -> io::Result<Self> { unreachable!() } }
    pub fn entries(_: &File) -> io::Result<Vec<(Vec<u8>, bool)>> { unreachable!() }
    pub fn open_directory(_: &File, _: &[u8]) -> io::Result<File> { unreachable!() }
}
#[derive(PartialEq, Clone, Copy)]
enum LaunchLogs { Only{err:bool,warn:bool,policy:bool}, TerminalOnly{err:bool,warn:bool,policy:bool}, Terminal, Full }
#[path = """ + f'"{path}"' + r"""] mod diagnostics;
pub fn run() -> io::Result<()> {
    use diagnostics::*;
    let logs = Path::new(".");
    let worker = logs.join("activity-probe.stderr");
""" + body + r"""
    Ok(())
}
}}}
fn main() { core::app::activity::run().unwrap(); }
""")


@unittest.skipUnless(sys.platform == "darwin", "uses Darwin open flags")
class Diagnostic(unittest.TestCase):
    def test_first_complete(self):
        exercise(r"""
    let first = "Exception in thread \"main\" example.First: secret\n";
    let next = "Exception in thread \"late\" example.Other: private\n";
    let input = format!("{first}{next}");
    let expected = Some("exceção Java não capturada · example.First em main");
    for split in 0..=input.len() {
        let mut writer = File::create(&worker)?;
        let mut guest = GuestLog::open(logs)?;
        writer.write_all(&input.as_bytes()[..split])?;
        assert_eq!(guest.read()?, if split < first.len() { None } else { expected });
        writer.write_all(&input.as_bytes()[split..])?;
        writer.write_all(&[b'x'; 50_000])?;
        assert_eq!(guest.read()?, expected, "at split {split}");
        let mut file = guest.file();
        assert_eq!(file.stream_position()?, file.metadata()?.len());
        writer.write_all(next.as_bytes())?;
        assert_eq!(guest.read()?, expected);
    }
    fs::write(&worker, input)?;
    let failure = check_background(logs, End::Drained).unwrap_err().to_string();
    assert!(failure.ends_with(expected.unwrap()));
    assert!(!failure.contains("secret"));
""")

    def test_receipt_ownership(self):
        exercise(r"""
    fs::write(&worker, "")?;
    fs::write("preview.stderr", "")?;
    fs::write("preview.stdout", "presented=1 time=0.2\nrevoked\n")?;
    check_direct(logs, End::Drained)?;
    fs::write("extra.stderr", "JNI FATAL private")?;
    let fatal = check_direct(logs, End::Drained).unwrap_err().to_string();
    assert!(fatal.contains("JNI fatal") && !fatal.contains("private"));
    fs::remove_file("extra.stderr")?;
    std::os::unix::fs::symlink(&worker, "extra.stderr")?;
    assert!(check_direct(logs, End::Drained).is_err());
    fs::remove_file("extra.stderr")?;
    fs::write("preview.stdout", "presented=1 time=0.2\n")?;
    assert!(check_direct(logs, End::Drained).is_err());
    check_direct(logs, End::Departed)?;
    fs::write(&worker, "Exception in thread \"main\" example.First: secret\nCaused by: demo.Nested: private\n")?;
    let error = check_direct(logs, End::Changed).unwrap_err();
    let msg = benchmark_failure(logs, error).to_string();
    assert!(msg.ends_with("causa observada: demo.Nested"));
    assert!(!msg.contains("secret") && !msg.contains("private"));
""")
        for unit in ["mod", "retention", "receipt", "guest"]:
            self.assertTrue((MODULE / f"{unit}.rs").is_file(), unit)

    def test_filter_decode(self):
        # Count a second UTF-8 validation *after* retention already decoded
        # the input. Severity and fatal detection must keep their priority.
        from .selecao import function
        if MODULE.is_dir():
            src = "\n".join(p.read_text() for p in sorted(MODULE.glob("*.rs")))
        else:
            src = MODULE.with_suffix(".rs").read_text()
        parts = [function(src, name).removeprefix("pub(super) ") for name in ("category", "fatal_kind", "fatal")]
        pilot(r"""
use std::cell::Cell;
thread_local! { static DECODES: Cell<usize> = const { Cell::new(0) }; }
struct String;
impl String {
    fn from_utf8_lossy(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
        DECODES.set(DECODES.get() + 1);
        std::string::String::from_utf8_lossy(bytes)
    }
}
""" + "\n".join(parts) + r"""
fn main() {
    let line = "host info ".repeat(1024);
    for _ in 0..128 {
        assert_eq!(category(&line), None);
        assert_eq!(category("policy JNI FATAL"), Some("err"));
        assert_eq!(category("avc: denied"), Some("policy"));
        assert_eq!(category("12-16 00:00:01.013 1 1 W Runtime"), Some("warn"));
    }
    assert_eq!(DECODES.get(), 0);
}""")
