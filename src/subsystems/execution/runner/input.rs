use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use super::RunnerError;
use crate::shared::algorithms::digest::sha256_hex;
use crate::subsystems::execution::elf::MAX_FILE_SIZE;

pub(super) fn read_provider(
    directory: Option<&Path>,
    name: &str,
    out: &mut impl Write,
) -> Result<Vec<u8>, RunnerError> {
    let dir = directory.ok_or_else(|| {
        RunnerError::Dependency(format!("{name}: origem sem diretório de bibliotecas"))
    })?;
    let path = dir.join(name);
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&path)
        .map_err(|e| RunnerError::Dependency(format!("DT_NEEDED {name}: {e}")))?;
    let metadata = file.metadata().map_err(RunnerError::Read)?;
    if !metadata.is_file() {
        return Err(RunnerError::Dependency(format!(
            "{name}: provedor não é arquivo regular"
        )));
    }
    let bytes = read_file(file, metadata.len())?;
    writeln!(out, "provedor: {name} sha256 {}", sha256_hex(&bytes)).ok();
    Ok(bytes)
}

pub(super) fn read_limited(path: &Path) -> Result<Vec<u8>, RunnerError> {
    let file = File::open(path).map_err(RunnerError::Read)?;
    let size = file.metadata().map_err(RunnerError::Read)?.len();
    read_file(file, size)
}

// The caller already queried this open file. Its size is an allocation
// hint and an early limit only. Read one byte past the cap to detect growth.
fn read_file(file: File, size: u64) -> Result<Vec<u8>, RunnerError> {
    if size > MAX_FILE_SIZE {
        return Err(RunnerError::TooLarge(size));
    }
    let mut bytes = Vec::with_capacity(size as usize);
    file.take(MAX_FILE_SIZE + 1)
        .read_to_end(&mut bytes)
        .map_err(RunnerError::Read)?;
    if bytes.len() as u64 > MAX_FILE_SIZE {
        return Err(RunnerError::TooLarge(bytes.len() as u64));
    }
    Ok(bytes)
}
