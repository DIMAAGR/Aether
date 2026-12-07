//! ABI do arquivo de consulta SELinux fornecido ao worker Binder.

use super::{
    FILES, Pending, SPACE,
    errno::{EFAULT, EINVAL},
};
use crate::{platforms::memory::copy, subsystems::android::binder::Domain};
use std::{io::ErrorKind, sync::Mutex};

pub(super) const PERMISSIONS: &[u8] = b"/sys/fs/selinux/class/service_manager/perms";
pub(super) const ACCESS: &[u8] = b"/sys/fs/selinux/access";
pub(super) fn self_context_path(path: &[u8]) -> bool {
    if matches!(
        path,
        b"/proc/thread-self/attr/current" | b"/proc/self/attr/current"
    ) {
        return true;
    }
    if let Some(pid) = path
        .strip_prefix(b"/proc/")
        .and_then(|tail| tail.strip_suffix(b"/attr/current"))
    {
        return std::str::from_utf8(pid)
            .ok()
            .and_then(|p| p.parse::<i32>().ok())
            == Some(crate::platforms::process::pid());
    }
    false
}

const MAX_QUERY: usize = 768;

#[derive(Default)]
pub(super) struct Access {
    submitted: bool,
    response: Vec<u8>,
}

impl Access {
    fn submit(&mut self, domain: &Domain, bytes: &[u8]) -> i64 {
        if self.submitted {
            return -16; // EBUSY: uma consulta por descrição aberta.
        }
        self.submitted = true;
        match domain.compute_access(bytes) {
            Ok(response) => {
                self.response = response;
                bytes.len() as i64
            }
            Err(error) => match error.kind() {
                ErrorKind::PermissionDenied => -super::errno::EACCES,
                ErrorKind::InvalidInput => -EINVAL,
                _ => -5, // EIO: autoridade indisponível.
            },
        }
    }

    pub(super) fn read_at(&self, offset: u64, bytes: &mut [u8]) -> usize {
        let start = (offset as usize).min(self.response.len());
        let count = bytes.len().min(self.response.len() - start);
        bytes[..count].copy_from_slice(&self.response[start..start + count]);
        count
    }
}

pub(super) fn try_write(fd: i32, address: usize, count: u64) -> Option<Result<i64, Pending>> {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let access = files.selinux_access(fd)?;
    let domain = files.binder_domain()?;
    drop(files);
    Some(write(&access, &domain, address, count))
}

fn write(
    access: &Mutex<Access>,
    domain: &Domain,
    address: usize,
    count: u64,
) -> Result<i64, Pending> {
    if count == 0 || count > MAX_QUERY as u64 {
        return Ok(-EINVAL);
    }
    let mut bytes = [0; MAX_QUERY];
    let bytes = &mut bytes[..count as usize];
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, bytes.len(), false)? || !copy::read(address, bytes) {
        return Ok(-EFAULT);
    }
    drop(space);
    Ok(access
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .submit(domain, bytes))
}

pub(super) fn getdents(args: [u64; 6]) -> Result<i64, Pending> {
    // linux_dirent64: ino, next position, reclen, type and NUL-terminated name.
    const NAMES: [(&[u8], u8); 5] = [
        (b".", 4),
        (b"..", 4),
        (b"add", 8),
        (b"find", 8),
        (b"list", 8),
    ];
    const RECORD: usize = 24;
    let [fd, address, count, ..] = args;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let Some(offset) = files.selinux_permissions_offset(fd as i32) else {
        return Err(Pending("getdents64 fora do diretório SELinux admitido"));
    };
    let next = (*offset as usize).min(NAMES.len());
    if next == NAMES.len() {
        return Ok(0);
    }
    let mut entries = [0u8; NAMES.len() * RECORD];
    let mut written = 0;
    for (i, &(name, kind)) in NAMES
        .iter()
        .enumerate()
        .skip(next)
        .take(count as usize / RECORD)
    {
        let record = &mut entries[written..written + RECORD];
        record[..8].copy_from_slice(&(i as u64 + 1).to_le_bytes());
        record[8..16].copy_from_slice(&(i as u64 + 1).to_le_bytes());
        record[16..18].copy_from_slice(&(RECORD as u16).to_le_bytes());
        record[18] = kind;
        record[19..19 + name.len()].copy_from_slice(name);
        written += RECORD;
    }
    if written == 0 {
        return Ok(-EINVAL);
    }
    if !space.accessible(address as usize, written, true)? {
        return Ok(-EFAULT);
    }
    // SAFETY: destination stays writable while SPACE is held.
    if !unsafe { copy::write(address as usize, &entries[..written]) } {
        return Ok(-EFAULT);
    }
    *offset += (written / RECORD) as u64;
    Ok(written as i64)
}
