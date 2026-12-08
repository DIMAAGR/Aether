//! Copy the compositor's logical display descriptor into admitted guest memory.
use super::{FILES, Pending, SPACE};
use crate::platforms::memory::copy;
use std::io::ErrorKind;

pub(super) const DESCRIBE: u64 = 0x4145_4449;

pub(super) fn describe(args: [u64; 6]) -> Result<i64, Pending> {
    let [_, address, 32, 0, 0, _] = args else {
        return Ok(-22);
    };
    let domain = FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .binder_domain();
    let Some(domain) = domain.filter(|d| d.is_system_server()) else {
        return Ok(-13);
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
