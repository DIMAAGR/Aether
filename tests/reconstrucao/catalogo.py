"""Exercise the preverified branch with live Rust source and counting adapters."""
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "src/core/app/activity"


def body(source, start):
    section = source[source.index(start):]
    return section[:section.index("\n}") + 2]


class Catalog(unittest.TestCase):
    def test_missing_catalog_keeps_one_resolution(self):
        # Preserve the production branch around the optional migration. The
        # stub file objects never touch a real install or Android runtime.
        visual = (APP / "visual/reservation.rs").read_text()
        branch = body(visual, "fn resolve_locked_with_preverified(")
        start = branch.index("        let entry = ")
        end = branch.index("        return Ok((entry,")
        source = r"""
use std::{cell::Cell,io};
thread_local! { static READS:Cell<usize>=Cell::new(0); }
mod catalog {
    use super::*;
    pub struct Entry;
    impl Entry {
        pub fn resolve_with_digest(_: &(),_: &(),_: (),_: &str,bytes:&[u8]) -> io::Result<Self>{
            READS.set(READS.get()+1);
            if bytes == b"admitted" {Ok(Self)}else{Err(io::ErrorKind::NotFound.into())}
        }
    }
}
struct Lease{root:()}
fn main()->io::Result<()>{
    let reservation=((),);
    let lease=Lease{root:()};
    let app=();
    let digest=String::new();
    let bytes=b"admitted".to_vec();
""" + branch[start:end] + """
    let _=entry;
    assert_eq!(READS.get(),1);
    Ok(())
}
"""
        with tempfile.TemporaryDirectory() as temp:
            exe = Path(temp) / "single"
            subprocess.run(["rustc", "--edition", "2024", "-o", exe, "-"],
                           input=source, text=True, check=True)
            subprocess.run([exe], check=True)


if __name__ == "__main__":
    unittest.main()
