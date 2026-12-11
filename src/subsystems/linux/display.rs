//! Copy the compositor's logical display descriptor into admitted guest memory.
use super::{FILES, Pending, SPACE};
use crate::platforms::memory::copy;
use std::{io::ErrorKind, os::unix::fs::FileTypeExt};

pub(super) const DESCRIBE: u64 = 0x4145_4449;

pub(super) const WATCH: u64 = 0x4145_4457;
pub(super) const VSYNC: u64 = 0x4145_4456;
pub(super) const REFRESH_HZ: u64 = 0x4145_4452;

pub(super) fn control(args: [u64; 6]) -> Result<i64, Pending> {
    match args {
        [DESCRIBE, _, 32, 0, 0, _] | [WATCH | VSYNC | REFRESH_HZ, 0, 0, 0, 0, _] => {}
        _ => return Ok(-22),
    }
    let domain = FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .binder_domain();
    let Some(domain) = domain.filter(|d| d.is_system_server()) else {
        return Ok(-13);
    };
    if args[0] == REFRESH_HZ {
        return Ok(domain.display_refresh_hz().map(i64::from).unwrap_or(-13));
    }
    if args[0] == VSYNC {
        let stream = match domain.connect_display_vsync() {
            Ok(stream) => stream,
            Err(e) if e.kind() == ErrorKind::PermissionDenied => return Ok(-13),
            Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(-11),
            Err(_) => return Ok(-5),
        };
        return Ok(super::publish_connected_unix_stream(stream)
            .map(i64::from)
            .unwrap_or(-24));
    }
    if args[0] == WATCH {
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
    }
    let address = args[1];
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
