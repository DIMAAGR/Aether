"""AET-248. Exercise retention with child-private stderr and scratch paths."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from .path_open import directory_reader, path_reader
from .selecao import ROOT


PILOT = r"""
#![allow(dead_code, unused_imports)]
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
    #[path = """ + f'"{ROOT / "src/shared/codecs/utf8.rs"}"' + r"""] pub mod utf8;
}}
mod core {
    #[path = """ + f'"{ROOT / "src/core/constants"}"' + r"""] pub mod constants {
        pub mod environment;
        pub mod logs;
        pub mod units;
    }
}
use std::{fs::{self, File}, io::{self, Read, Write}, path::Path,
          os::unix::fs::{MetadataExt, symlink}, process::{Command, Stdio}};

// The temporary tree has only one owner. No parallel recovery, APEX or
// suite rotation may run in this pilot.
mod private_files {
    use super::*;
""" + directory_reader() + r"""
    pub struct Held(File);
    impl Held { pub fn exclusive(dir: File) -> io::Result<Self> { Ok(Self(dir)) } }
    pub fn entries(_: &File) -> io::Result<Vec<(Vec<u8>, bool)>> { unreachable!() }
    pub fn open_directory(_: &File, _: &[u8]) -> io::Result<File> { unreachable!() }
}
/* MODES */
#[path = "/* MODULE */"] mod diagnostics;

fn main() -> io::Result<()> {
    let scenario = std::env::args().nth(1).unwrap();
    let dest = Path::new("logs");
    let root = dest.with_extension("scratch");
    let (scratch, mut host) = diagnostics::Scratch::new(dest)?;
    let only = LaunchLogs::Only { err: true, warn: false, policy: false };
    if scenario == "cleanup" {
        drop(host);
        fs::remove_dir_all(root)?;
        drop(scratch);
        return Ok(());
    }
    writeln!(host, "stopped")?;
    drop(host);
    let outside = Path::new("outside").canonicalize()?;
    if scenario == "parent" {
        symlink(&outside, &scratch.work)?;
    } else if scenario != "absent" {
        fs::create_dir(&scratch.work)?;
    }
    let preview = scratch.work.join("preview.stdout");
    match scenario.as_str() {
        "normal" => {
            fs::write(scratch.work.join("worker.stderr"), "error: bad\nwarning: omit\n")?;
            fs::write(preview, format!("{}screen_locked=1\npresentation failed or revoked at 42\n",
                                      "x\n".repeat(300)))?;
        }
        "exists" => fs::create_dir(dest)?,
        "link" => symlink(outside.join("preview.stdout"), preview)?,
        "host" => {
            fs::remove_file(root.join("host.stderr"))?;
            symlink(outside.join("host.stderr"), root.join("host.stderr"))?;
        }
        "fifo" => fs::rename("pipe", preview)?,
        "directory" => fs::create_dir(preview)?,
        "parent" | "absent" => {}
        _ => unreachable!(),
    }
    let result = scratch.finish(dest, only, false);
    if scenario == "exists" {
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
    } else {
        result?;
    }
    drop(scratch);
    assert!(!root.try_exists()?);
    Ok(())
}
"""


def compile_pilot(work):
    activity = ROOT / "src/core/app/activity"
    source = (activity / "visual/mod.rs").read_text()
    start = source.index("pub enum LaunchLogs {")
    modes = "#[derive(PartialEq, Eq, Clone, Copy)]\n" + source[start:source.index("\n}", start) + 2]
    code = PILOT.replace("/* MODES */", modes).replace(
        "/* MODULE */", str(activity / "diagnostics/mod.rs")
    )
    subprocess.run(["rustc", "--edition=2024", "-", "-o", "pilot"], input=code,
                   text=True, check=True, cwd=work)
    return Path(work) / "pilot"


@unittest.skipUnless(sys.platform == "darwin", "Darwin file flags")
class Retention(unittest.TestCase):
    def run_child(self, pilot, scenario, broken=False):
        with tempfile.TemporaryDirectory() as work:
            parent = Path(work)
            outside = parent / "outside"
            outside.mkdir()
            (outside / "preview.stdout").write_text("presentation failed or revoked at 991\n")
            (outside / "host.stderr").write_text("external\n")
            if scenario == "fifo":
                os.mkfifo(parent / "pipe", 0o600)
            stderr = subprocess.PIPE
            if broken:
                reader, stderr = os.pipe()
                os.close(reader)
            try:
                result = subprocess.run([pilot, scenario], cwd=work, stderr=stderr,
                                        text=True, timeout=3)
            finally:
                if broken:
                    os.close(stderr)
            if result.stderr:
                sys.stderr.write(result.stderr)
            self.assertEqual(result.returncode, 0)
            self.assertFalse((parent / "logs.scratch").exists())
            self.assertEqual((outside / "host.stderr").read_text(), "external\n")
            if scenario in ("cleanup", "exists"):
                self.assertFalse((parent / "logs/filtered.log").exists())
                return
            reason = "session failed" if scenario == "host" else "stopped"
            record = ""
            if scenario == "normal":
                reason += " (presentation failed or revoked at 42) (macOS screen locked)"
                record = "[err] worker error: bad\n"
            record += f"[err] supervisor {reason}\n"
            self.assertEqual((parent / "logs/filtered.log").read_text(), record)
            if not broken:
                self.assertEqual(result.stderr, f"{reason}\n{record}log logs/filtered.log\n")

    def test_broken_stderr(self):
        with tempfile.TemporaryDirectory() as work:
            pilot = compile_pilot(work)
            for scenario, broken in [("normal", False), ("normal", True), ("exists", True),
                                     ("cleanup", True)]:
                with self.subTest(scenario=scenario, broken=broken):
                    self.run_child(pilot, scenario, broken)

    def test_regular_sources(self):
        with tempfile.TemporaryDirectory() as work:
            pilot = compile_pilot(work)
            for scenario in ["link", "host", "parent", "directory", "absent", "fifo"]:
                with self.subTest(scenario=scenario):
                    self.run_child(pilot, scenario)
