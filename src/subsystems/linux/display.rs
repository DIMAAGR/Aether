//! Copy the compositor's logical display descriptor into admitted guest memory.
use super::{FILES, Pending, SPACE};
use crate::platforms::memory::copy;
use std::{io::ErrorKind, os::unix::fs::FileTypeExt};

pub(super) const DESCRIBE: u64 = 0x4145_4449;

pub(super) const WATCH: u64 = 0x4145_4457;

pub(super) fn control(args: [u64; 6]) -> Result<i64, Pending> {
    let address = match args {
        [DESCRIBE, address, 32, 0, 0, _] => Some(address),
        [WATCH, 0, 0, 0, 0, _] => None,
        _ => return Ok(-22),
    };
    let domain = FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .binder_domain();
    let Some(domain) = domain.filter(|d| d.is_system_server()) else {
        return Ok(-13);
    };
    let Some(address) = address else {
        let pipe = match domain.watch_display() {
            Ok(pipe) if pipe.metadata().is_ok_and(|m| m.file_type().is_fifo()) => pipe,
            Err(e) if e.kind() == ErrorKind::PermissionDenied => return Ok(-13),
            _ => return Ok(-5),
        };
        let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        return Ok(files
            .publish_pipe_end(
                pipe.into(),
                super::eventfd::CLOEXEC | super::eventfd::NONBLOCK,
                0,
            )
            .map(i64::from)
            .unwrap_or(-24));
    };
    let descriptor = match domain.display_descriptor() {
        Ok(descriptor) => descriptor,
        Err(e) if e.kind() == ErrorKind::PermissionDenied => return Ok(-13),
        Err(_) => return Ok(-5),
    };
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address as usize, descriptor.len(), true)? {
        return Ok(-14);
    }
    // SAFETY: only the checked guest-writable range is touched while SPACE is held.
    if !unsafe { copy::write(address as usize, &descriptor) } {
        return Ok(-14);
    }
    Ok(0)
}
