//! The capability ABI used by libcap for the admitted SystemServer.

use super::{
    Pending, SPACE,
    errno::{EFAULT, EINVAL},
};
use crate::platforms::memory::copy;

const VERSION_1: u32 = 0x1998_0330;
const VERSION_2: u32 = 0x2007_1026;
const VERSION_3: u32 = 0x2008_0522;
const CAP_BLOCK_SUSPEND: u32 = 36;
const CAP_CHECKPOINT_RESTORE: u64 = 40;
pub(super) const PR_CAPBSET_READ: u64 = 23;

pub(super) fn bounding_member(capability: u64) -> i64 {
    if capability > CAP_CHECKPOINT_RESTORE {
        return -EINVAL;
    }
    // Workers have no file capability gains. The SystemServer's existing
    // suspend grant is effective and permitted, outside the bounding set.
    0
}

pub(super) fn get(args: [u64; 6], block_suspend: bool) -> Result<i64, Pending> {
    let header = args[0] as usize;
    let output = args[1] as usize;
    let space = SPACE.lock().unwrap_or_else(|error| error.into_inner());
    let mut request = [0; 8];
    if !space.accessible(header, request.len(), false)? || !copy::read(header, &mut request) {
        return Ok(-EFAULT);
    }
    let version = u32::from_le_bytes(request[..4].try_into().expect("capability version"));
    let length = match version {
        VERSION_1 => 12,
        VERSION_2 | VERSION_3 => 24,
        _ => {
            if !space.accessible(header, 4, true)? {
                return Ok(-EFAULT);
            }
            // SAFETY: SPACE holds the writable capability version field.
            return Ok(
                if unsafe { copy::write(header, &VERSION_3.to_le_bytes()) } {
                    if output == 0 { 0 } else { -EINVAL }
                } else {
                    -EFAULT
                },
            );
        }
    };
    if output == 0 {
        return Ok(0);
    }
    let pid = i32::from_le_bytes(request[4..].try_into().expect("capability pid"));
    if pid < 0 {
        return Ok(-EINVAL);
    }
    if pid != 0 && i64::from(pid) != super::threads::tid()? {
        return Err(Pending("capget de outra thread fora do perfil"));
    }
    let mut bytes = [0; 24];
    if block_suspend && length == bytes.len() {
        let capability = (1u32 << (CAP_BLOCK_SUSPEND - 32)).to_le_bytes();
        bytes[12..16].copy_from_slice(&capability); // effective
        bytes[16..20].copy_from_slice(&capability); // permitted
    }
    if !space.accessible(output, length, true)? {
        return Ok(-EFAULT);
    }
    // SAFETY: SPACE holds the complete Linux capability output writable.
    Ok(if unsafe { copy::write(output, &bytes[..length]) } {
        0
    } else {
        -EFAULT
    })
}
