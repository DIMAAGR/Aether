//! Open once and enforce the byte budget below buffering. Consumers decide
//! which lines matter and whether a prefix is useful for their own model.
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

pub(crate) const LIMIT: u64 = 32 * crate::units::MIB;

// A rename can preserve both length and modification time. Device and
// inode detect replacement, while change time also covers in-place edits.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct FileVersion {
    device: u64,
    inode: u64,
    pub(crate) length: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl FileVersion {
    // Traces can read the tail of logs larger than the journal limit.
    // Share the identity check without imposing the journal's size policy.
    pub(crate) fn of(meta: &fs::Metadata) -> Self {
        Self {
            device: meta.dev(),
            inode: meta.ino(),
            length: meta.len(),
            modified: (meta.mtime(), meta.mtime_nsec()),
            changed: (meta.ctime(), meta.ctime_nsec()),
        }
    }
}

/// A name can be replaced between a probe and this open. NOFOLLOW covers
/// the final component only. NONBLOCK keeps a substituted FIFO from waiting
/// for a writer before the regular-file check. Callers own directory policy.
pub(crate) fn regular(path: &Path) -> io::Result<(File, fs::Metadata)> {
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok((file, meta))
}

/// Standalone Services and Scene treat absent inputs as optional. A change
/// during streaming invalidates the aggregate. Callers must discard it on
/// error. Focus already pins all inputs and checks them together at commit.
pub(crate) fn broker(path: &Path, visit: impl FnMut(&[u8])) -> io::Result<()> {
    let Ok((file, meta)) = regular(path) else {
        return Ok(());
    };
    broker_lines(&file, meta.len(), visit)?;
    let after = path.symlink_metadata()?;
    if !after.is_file() || FileVersion::of(&meta) != FileVersion::of(&after) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

/// Keep a final line without LF only at actual EOF. A budget boundary
/// inside a longer record must not turn a partial service name into an
/// offer. The length comes from this descriptor, never a prior path probe.
/// Return true only when every byte was consumed. Release evidence needs
/// that fact even when the last visible record ends exactly at the cap.
pub(crate) fn broker_lines(
    file: impl Read,
    length: u64,
    mut visit: impl FnMut(&[u8]),
) -> io::Result<bool> {
    let mut left = length.min(LIMIT);
    let mut input = BufReader::new(file.take(left));
    let mut line = Vec::new();
    while left != 0 {
        let n = input.read_until(b'\n', &mut line)?;
        left -= n as u64;
        let terminated = line.ends_with(b"\n");
        if n == 0 || (left != 0 && !terminated) {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        if length <= LIMIT || terminated {
            visit(&line);
        }
        line.clear();
    }
    Ok(length <= LIMIT)
}
