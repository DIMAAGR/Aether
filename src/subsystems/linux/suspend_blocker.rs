//! Private ABI of the admitted SystemServer power JNI adapter.
use super::{FILES, Pending, SPACE};
use crate::{platforms::memory::copy, subsystems::android::suspend_blocker::MAX_NAME};
use std::io::ErrorKind;

pub(super) const SUSPEND_BLOCKER: u64 = 0x4145_5457;

pub(super) fn change(args: [u64; 6]) -> Result<i64, Pending> {
    let [_, operation, address, length, reserved, _] = args;
    let valid_input = match operation {
        0 | 1 => (1..=MAX_NAME as u64).contains(&length),
        2 | 3 => length == 0 && address == 0,
        _ => false,
    };
    if !valid_input || reserved != 0 {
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
    if !name.is_empty() {
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        if !space.accessible(address as usize, name.len(), false)?
            || !copy::read(address as usize, &mut name)
        {
            return Ok(-14);
        }
        if name.starts_with(super::eventhub_wake::NAME_PREFIX) {
            return Ok(-13);
        }
    }
    Ok(
        match domain.suspend_blocker(matches!(operation, 1 | 3), &name) {
            Ok(()) => 0,
            Err(e) => match e.kind() {
                ErrorKind::PermissionDenied => -13,
                ErrorKind::InvalidInput => -22,
                ErrorKind::WouldBlock => -11,
                _ => -5,
            },
        },
    )
}
