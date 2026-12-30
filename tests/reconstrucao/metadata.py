"""Count descriptor observations in the actual pre-I/O Rust guards.

The slice stops before the effect. A post-read identity check is a different
operation and is intentionally outside this per-decision budget.
"""
from pathlib import Path
import subprocess
import tempfile
import unittest

from .constant_modules import CORE


ROOT = Path(__file__).resolve().parents[2] / "src"
ACTIVITY = ROOT / "core/app/activity"


def guard(path, start, end, handle):
    code = path.read_text().split(start, 1)[1].split(end, 1)[0]
    first = code.rindex("\n", 0, code.index(f"{handle}.metadata()?"))
    snippet = code[first:].strip()
    assert snippet.startswith(("if !", "let ")) and snippet.endswith("}")
    return snippet


class Observations(unittest.TestCase):
    def test_one_stat_per_decision(self):
        profile = [
            (ACTIVITY / "role_apex.rs", "fn replace(", "file.set_len(", "file", "links"),
            (ACTIVITY / "snapshot.rs", "for name in [READY, SERIAL]", "file.write_all(", "file", "exact"),
            (ACTIVITY / "visual/selection.rs", "fn read_bounded(", "let mut bytes =", "file", "limit"),
            (ROOT / "subsystems/android/package/signature/verifier.rs", "fn verifier(", "let mut jar = Vec::new()", "input", "limit"),
        ]
        program = CORE + r"""
use crate::core::constants::units::MIB;
use std::{cell::Cell,io};
const BAD:io::ErrorKind = io::ErrorKind::InvalidData;
const SIZE:u64=8;
const MAX_JAR:u64=8;
struct Handle {
    regular:bool, size:u64, links:u64, reads:Cell<u8>,
}
impl Handle {
    fn metadata(&self)->io::Result<&Self>{
        self.reads.set(self.reads.get()+1);
        Ok(self)
    }
    fn is_file(&self)->bool {self.regular}
    fn len(&self)->u64 {self.size}
    fn nlink(&self)->u64 {self.links}
}
fn main() {
    let mut counts=Vec::new();
"""
        for path, start, end, handle, mode in profile:
            expected = {"links":"links==1", "exact":"size==8", "limit":"size<=8"}[mode]
            program += """
    {
        let check=|%s:&Handle| ->io::Result<()>{
            %s
            %s
            Ok(())
        };
        for (regular,size,links) in [(true,8,1),(false,8,1),(true,7,1),(true,9,1),(true,8,2)] {
            let fd=Handle{regular,size,links,reads:Cell::new(0)};
            assert_eq!(check(&fd).is_ok(), regular && %s);
            counts.push(fd.reads.get());
        }
    }
""" % (handle, "let limit=8;" if handle=="file" and mode=="limit" else "",
       guard(path,start,end,handle), expected)
        program += "assert_eq!(counts,vec![1;20]);\n}\n"
        with tempfile.TemporaryDirectory() as tmp:
            exe = Path(tmp) / "observe"
            subprocess.run(["rustc", "--edition", "2024", "-", "-o", exe],
                           input=program, text=True, check=True)
            subprocess.run([exe], check=True)
