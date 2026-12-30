"""AET-248 VIEW6. Exercise GuestLog against deterministic appends on a real file."""
import unittest

from .constant_modules import CONSTANTS
from .volume_roots import SOURCE, extract, run_harness


GUEST = SOURCE.parents[3] / "core/app/activity/diagnostics/guest.rs"

PILOT = f'''
mod core {{ pub mod constants {{
    #[path="{CONSTANTS.parent}/units/mod.rs"] pub mod units;
    #[path="{CONSTANTS.parent}/logs.rs"] pub mod logs;
}} }}
''' + r"""
use crate::core::constants::logs as log_files;
use std::{cell::Cell, fs, io::{self, Read, Seek, SeekFrom, Write}, path::Path};

const BLOCK: usize = 16 << 10;
const FIRST: &[u8] = b"Exception in thread \"main\" demo.First: secret\n";
const NEXT: &[u8] = b"Exception in thread \"later\" demo.Other: hidden\n";
const EXPECTED: Option<&str> = Some("exceção Java não capturada · demo.First em main");

// Append through a different open description after each successful read.
// No timing race or polling thread. A sentinel bounds the old drain-to-EOF loop.
struct File {
    input: fs::File,
    output: fs::File,
    reads: usize,
    seeks: usize,
    stats: Cell<usize>,
    growing: Cell<bool>,
    max_chunk: Cell<usize>,
    interrupt: Cell<bool>,
}

impl File {
    fn metadata(&self) -> io::Result<fs::Metadata> {
        self.stats.set(self.stats.get() + 1);
        self.input.metadata()
    }
}

impl Read for File {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        self.reads += 1;
        if self.reads > 24 {
            return Err(io::Error::other("sentinel: writer still keeping GuestLog in read"));
        }
        if self.interrupt.take() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let size = self.max_chunk.get().min(bytes.len());
        let n = self.input.read(&mut bytes[..size])?;
        if n > 0 && self.growing.get() { self.output.write_all(b"x")?; }
        Ok(n)
    }
}

impl Seek for File {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.seeks += 1;
        self.input.seek(pos)
    }
}

fn worker_stream(logs: &Path, name: &str) -> io::Result<File> {
    let path = logs.join(name);
    Ok(File {
        input: fs::File::open(&path)?,
        output: fs::OpenOptions::new().append(true).open(path)?,
        reads: 0, seeks: 0, stats: Cell::new(0), growing: Cell::new(false),
        max_chunk: Cell::new(usize::MAX), interrupt: Cell::new(false),
    })
}

mod diagnostics {
    use super::*;
    mod guest {
        use super::*;
        /* SOURCE */
    }
    pub(super) use guest::GuestLog;
}
use diagnostics::GuestLog;

fn run_turn(
    name: &str, initial: &[u8], growing: bool, chunk: usize, interrupt: bool,
    expected: Option<&str>, expected_io: (usize, usize, usize), expected_position: usize,
    next: Option<&[u8]>,
) -> io::Result<()> {
    fs::write("activity-probe.stderr", initial)?;
    let mut guest = GuestLog::open(Path::new("."))?;
    let file = guest.file();
    file.growing.set(growing);
    file.max_chunk.set(chunk);
    file.interrupt.set(interrupt);
    let failure = guest.read()?.map(str::to_owned);
    let file = guest.file();
    let counts = (file.reads, file.seeks, file.stats.get());
    let position = (&file.input).stream_position()?;
    let end = file.input.metadata()?.len();
    eprintln!("{name} reads/seeks/stats={counts:?} position={position} end={end}");
    assert_eq!(failure.as_deref(), expected, "{name}");
    assert_eq!(position, expected_position as u64, "{name}");
    assert_eq!(counts, expected_io, "{name}");
    assert_eq!(end > position, growing);
    if let Some(more) = next {
        file.growing.set(false);
        (&file.output).write_all(more)?;
        assert_eq!(guest.read()?, EXPECTED);
        let file = guest.file();
        assert_eq!((&file.input).stream_position()?, file.input.metadata()?.len());
    }
    Ok(())
}

#[test]
fn finite_turn() -> io::Result<()> {
    let mut late = vec![b'x'; 4 * BLOCK];
    late.push(b'\n');
    late.extend_from_slice(FIRST);
    run_turn("late fatal", &late, true, BLOCK, true, EXPECTED,
             (6, 1, 1), late.len() + 4, Some(NEXT))?;
    run_turn("short writer", b"abcd", true, 1, false, None, (8, 1, 1), 8, None)?;
    run_turn("exact", &late[..4 * BLOCK], false, BLOCK, false, None,
             (4, 1, 1), 4 * BLOCK, None)?;
    run_turn("split", &late[..late.len() - 1], false, BLOCK, false, None,
             (5, 1, 1), late.len() - 1, Some(b"\n"))?;
    run_turn("empty", b"", false, BLOCK, false, None, (1, 0, 0), 0, None)?;
    run_turn("quiet", b"log\n", false, BLOCK, false, None, (2, 0, 0), 4, None)?;
    let early = [FIRST, NEXT, &[b'x'; 50_000]].concat();
    run_turn("first", &early, false, BLOCK, false, EXPECTED,
             (4, 1, 1), early.len(), Some(NEXT))?;
    Ok(())
}
"""


class GuestBudget(unittest.TestCase):
    def test_finite_turn(self):
        guest = GUEST.read_text()
        code = (
            extract(guest, "pub(in super::super) struct GuestLog", "// Only expose the class")
            + extract(guest, "pub(super) fn java_failure_context", "// The worker prints")
        )
        self.assertEqual(run_harness("finite_turn", PILOT.replace("/* SOURCE */", code)), 0)
