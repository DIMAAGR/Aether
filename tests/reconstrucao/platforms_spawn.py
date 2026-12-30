"""AET-241. Inspect native spawn inputs before the process-wide Mach lock."""
import unittest

from .private_objects import ALLOCATOR
from .selecao import ROOT, function, pilot


class SpawnInputs(unittest.TestCase):
    def test_program_and_vectors(self):
        source = (ROOT / "src/platforms/macos/iosurface_hub/mod.rs").read_text()
        spawn = function(source, "spawn_sealed_with_port")
        inputs = spawn[spawn.index("let prog ="):spawn.index("let check =")]
        pilot(ALLOCATOR + r"""
use std::{ffi::{c_char, CString, OsStr}, io, os::unix::ffi::OsStrExt,
          process::Command};

fn check(command: &Command, extra: bool) -> io::Result<()> {
    NEW.store(0, Relaxed);
    RESIZE.store(0, Relaxed);
    """ + inputs + r"""
    let counts = (NEW.load(Relaxed), RESIZE.load(Relaxed));
    println!("extra={extra} allocations and resizes: {counts:?}");
    assert_eq!(prog.as_bytes(), b"/tmp/fixture");
    assert_eq!(argv.len(), if extra { 4 } else { 2 });
    assert_eq!(envp.len(), if extra { 2 } else { 1 });
    assert!(argv.last().unwrap().is_null() && envp.last().unwrap().is_null());
    if extra {
        assert_eq!(c_args[1].as_bytes(), b"");
        assert_eq!(c_args[2].as_bytes(), b"arg\xff");
        assert_eq!(c_envs[0].as_bytes(), b"ONE=value=2");
        assert_eq!(argv[1].cast_const(), c_args[1].as_ptr());
        assert_eq!(argv[2].cast_const(), c_args[2].as_ptr());
        assert_eq!(envp[0].cast_const(), c_envs[0].as_ptr());
        assert_eq!(c_cwd.as_ref().unwrap().as_bytes(), b"/tmp/a b");
    } else {
        assert!(c_cwd.is_none());
    }
    assert_eq!(prog.as_ptr(), argv[0].cast_const());
    if !extra {
        assert!(counts.0 <= 4 && counts.1 == 0, "allocations and resizes: {counts:?}");
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let mut command = Command::new("/tmp/fixture");
    command.env_clear();
    check(&command, false)?;
    command.arg("").arg(OsStr::from_bytes(b"arg\xff"))
           .current_dir("/tmp/a b").env("ONE", "value=2").env_remove("REMOVED");
    check(&command, true)
}
""")
