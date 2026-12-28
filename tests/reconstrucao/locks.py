"""E60. Compile just the production lock operations and Held against Darwin."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2] / "src/platforms/macos"
CASE = "two_readers_exclude_writer_until_last_guard_drops"

HARNESS = r"""
use std::{fs::File, io, os::fd::{AsFd, AsRawFd, BorrowedFd}};

mod memory {
    pub mod file {
        use super::super::*;

        // Darwin <sys/fcntl.h>. Link to libSystem directly in this isolated
        // fixture, so a production build and its Cargo dependencies are optional.
        mod libc {
            pub const LOCK_SH: i32 = 1;
            pub const LOCK_EX: i32 = 2;
            pub const LOCK_NB: i32 = 4;
            pub const LOCK_UN: i32 = 8;
            unsafe extern "C" {
                pub fn flock(fd: i32, operation: i32) -> i32;
            }
        }
        /* OPERATIONS */
    }
}
mod private_files {
    use super::*;
    /* HELD */
}

#[test]
fn two_readers_exclude_writer_until_last_guard_drops() -> io::Result<()> {
    use private_files::Held;
    let open = || File::open(".");
    let first = Held::shared(open()?)?;
    let second = Held::shared(open()?)?;
    let duplicate = second.0.try_clone()?;
    let refused = || -> io::Result<()> {
        let file = open()?;
        let start = std::time::Instant::now();
        let error = Held::exclusive(file).unwrap_err();
        eprintln!("writer refused after {:?}", start.elapsed());
        assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
        assert_eq!(error.raw_os_error(), Some(35)); // Darwin EAGAIN
        Ok(())
    };
    refused()?;
    drop(first);
    refused()?;
    drop(second);
    // A duplicate may still exist during spawn. Explicit release matters.
    let writer = Held::exclusive(open()?)?;
    assert_eq!(Held::shared(open()?).unwrap_err().kind(), io::ErrorKind::WouldBlock);
    refused()?;
    drop(writer);
    let _reader = Held::shared(open()?)?;
    drop(duplicate);

    let code = r###"/* ACQUISITION */"###;
    assert_eq!(code.matches("libc::flock(").count(), 1, "one acquisition syscall site");
    assert_eq!(code.matches("io::Error::last_os_error()").count(), 1);
    assert_eq!(code.matches("libc::LOCK_NB").count(), 1);
    Ok(())
}
"""


def fixture():
    file = (ROOT / "memory/file.rs").read_text()
    private = (ROOT / "private_files.rs").read_text()
    imports = "use std::{fs::File, io};"
    acquire = file[file.index(imports) + len(imports):file.index("/// Exclusive ownership")]
    start = file.index("pub(crate) fn unlock(")
    unlock = file[start:file.index("/// # Safety", start)]
    held = private[private.index("#[derive(Debug)]\npub(crate) struct Held"):
                   private.index("/// Removes the directories a dead operation left")]
    source = (HARNESS.replace("/* OPERATIONS */", acquire + unlock)
              .replace("/* HELD */", held).replace("/* ACQUISITION */", acquire))
    return source


def main():
    if sys.platform != "darwin" or sys.argv[1:] != [CASE]:
        raise SystemExit(f"macOS only, pass exact case {CASE}")
    source = fixture()
    with tempfile.TemporaryDirectory() as work:
        subprocess.run(["rustc", "--edition=2024", "--test", "-", "-o", "locks"],
                       input=source, text=True, cwd=work, check=True)
        run = subprocess.run(["./locks", "--exact", CASE, "--nocapture"], cwd=work,
                             env={**os.environ, "RUST_TEST_THREADS": "1"}, timeout=10)
        raise SystemExit(run.returncode)


if __name__ == "__main__":
    main()
