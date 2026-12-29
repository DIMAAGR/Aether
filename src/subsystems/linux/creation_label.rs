//! `/proc/thread-self/attr/fscreate`: the SELinux label a thread asks for the
//! files it creates. The session policy decides who may ask.
use super::{
    FILES, Pending, SPACE,
    errno::{EACCES, EFAULT, EINVAL},
};
use crate::{platforms::memory::copy, subsystems::android::binder::Domain};
use std::{cell::RefCell, io::ErrorKind};

pub(super) const PATH: &[u8] = b"/proc/thread-self/attr/fscreate";
// Class and permission numbers of the reference selinuxfs.
const PROCESS_CLASS: u16 = 2;
const SETFSCREATE: u32 = 1 << 18;
const FILE_CLASS: u16 = 6;
const CREATE: u32 = 1 << 3;
const MAX_LABEL: usize = 255;

thread_local! {
    static LABEL: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The label the calling thread asked for, if it did not leave the choice to
/// the policy.
pub(super) fn current() -> Option<String> {
    LABEL.with_borrow(Clone::clone)
}

pub(super) fn set(label: Option<String>) {
    LABEL.set(label);
}

pub(super) fn try_write(fd: i32, address: usize, count: u64) -> Option<Result<i64, Pending>> {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let owner = files.creation_label_owner(fd)?;
    let domain = files.binder_domain()?;
    drop(files);
    Some(write(&domain, owner, address, count))
}

fn write(domain: &Domain, owner: i64, address: usize, count: u64) -> Result<i64, Pending> {
    let tid = super::threads::tid()?;
    if owner != tid {
        return Ok(-EACCES); // Only the thread the file was opened for.
    }
    if count > MAX_LABEL as u64 + 1 {
        return Ok(-EINVAL);
    }
    // Only the accepted, decoded label needs to outlive this call.
    let mut buffer = [0; MAX_LABEL + 1];
    let bytes = &mut buffer[..count as usize];
    if !bytes.is_empty() {
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        if !space.accessible(address, bytes.len(), false)? || !copy::read(address, bytes) {
            return Ok(-EFAULT);
        }
    }
    let permits = |target: &str, class, required| match domain.permits(tid, target, class, required)
    {
        Ok(allowed) => Ok(allowed),
        Err(error) => Err(match error.kind() {
            ErrorKind::InvalidInput => -EINVAL,
            ErrorKind::PermissionDenied => -EACCES,
            _ => -5, // EIO: the policy authority is gone.
        }),
    };
    match permits(domain.security_context(), PROCESS_CLASS, SETFSCREATE) {
        Ok(true) => (),
        Ok(false) => return Ok(-EACCES),
        Err(errno) => return Ok(errno),
    }
    let label = match requested(bytes) {
        Ok(label) => label,
        Err(errno) => return Ok(errno),
    };
    // The kernel checks file creation when a file is created. Evaluating the
    // label here only establishes that the policy knows it.
    if let Some(label) = &label
        && let Err(errno) = permits(label, FILE_CLASS, CREATE)
    {
        return Ok(errno);
    }
    set(label);
    Ok(count as i64)
}

/// What a write asks for. An empty value returns the choice to the policy.
fn requested(bytes: &[u8]) -> Result<Option<String>, i64> {
    if matches!(bytes.first(), None | Some(0 | b'\n')) {
        return Ok(None);
    }
    let text = bytes
        .strip_suffix(b"\n")
        .unwrap_or(bytes)
        .split(|&b| b == 0)
        .next()
        .unwrap_or_default();
    if !text.iter().all(u8::is_ascii_graphic) {
        return Err(-EINVAL);
    }
    Ok(Some(
        String::from_utf8(text.to_vec()).expect("checked ASCII"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_label_or_a_reset_is_accepted() {
        for reset in [b"".as_slice(), b"\0", b"\n"] {
            assert_eq!(requested(reset), Ok(None));
        }
        let label = "u:object_r:packages_list_file:s0";
        for suffix in ["", "\0", "\n"] {
            let bytes = [label, suffix].concat();
            assert_eq!(requested(bytes.as_bytes()), Ok(Some(label.into())));
        }
        // A space would add a field to the query of the policy authority.
        for invalid in ["u:object_r:a:s0 6 8", "u:object_r:á:s0", "a\tb"] {
            assert_eq!(requested(invalid.as_bytes()), Err(-EINVAL));
        }
    }
}
