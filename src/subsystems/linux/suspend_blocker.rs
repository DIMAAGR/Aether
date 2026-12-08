//! Private ABI of the admitted SystemServer power JNI adapter.
use super::{FILES, Pending, SPACE};
use crate::{platforms::memory::copy, subsystems::android::suspend_blocker::MAX_NAME};
use std::io::ErrorKind;

pub(super) const SUSPEND_BLOCKER: u64 = 0x4145_5457;

pub(super) fn change(args: [u64; 6]) -> Result<i64, Pending> {
    let [_, operation, address, length, reserved, _] = args;
    if operation > 1 || reserved != 0 || !(1..=MAX_NAME as u64).contains(&length) {
        return Ok(-22);
    }
    let domain = FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .binder_domain();
    let Some(domain) = domain.filter(|domain| domain.is_system_server()) else {
        return Ok(-13);
    };
    let mut name = vec![0; length as usize];
    {
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        if !space.accessible(address as usize, name.len(), false)?
            || !copy::read(address as usize, &mut name)
        {
            return Ok(-14);
        }
    }
    Ok(match domain.suspend_blocker(operation == 1, &name) {
        Ok(()) => 0,
        Err(e) => match e.kind() {
            ErrorKind::PermissionDenied => -13,
            ErrorKind::InvalidInput => -22,
            ErrorKind::WouldBlock => -11,
            _ => -5,
        },
    })
}
