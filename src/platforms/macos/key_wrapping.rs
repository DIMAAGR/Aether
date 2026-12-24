//! CryptoKit adapter for device-bound owners and authenticated envelopes.
use std::io::{self, ErrorKind};

unsafe extern "C" {
    fn aether_owner_create(out: *mut u8, capacity: usize) -> isize;
    fn aether_owner_seal(
        owner: *const u8,
        size: usize,
        binding: *const u8,
        count: usize,
        raw: *const u8,
        out: *mut u8,
    ) -> isize;
    fn aether_owner_verify(
        owner: *const u8,
        size: usize,
        binding: *const u8,
        count: usize,
        sealed: *const u8,
    ) -> isize;
}

pub(crate) const MAX_OWNER: usize = 4096;
pub(crate) type Envelope = [u8; 113];

pub(crate) fn create() -> io::Result<Vec<u8>> {
    let mut data = vec![0; MAX_OWNER];
    // SAFETY: Swift Int has pointer width. Only this call writes to data, at
    // most capacity bytes. Swift retains neither the pointer nor the owner.
    let len = unsafe { aether_owner_create(data.as_mut_ptr(), data.len()) };
    if !(1..=MAX_OWNER as isize).contains(&len) {
        return Err(ErrorKind::Unsupported.into());
    }
    data.truncate(len as usize);
    Ok(data)
}

pub(crate) fn seal(owner: &[u8], binding: &[u8], material: &[u8; 32]) -> io::Result<Envelope> {
    let mut out = [0; 113];
    // SAFETY: lengths come from immutable live slices, raw has exactly 32
    // readable bytes and out has 113 exclusive bytes. No pointers escape.
    let len = unsafe {
        aether_owner_seal(
            owner.as_ptr(),
            owner.len(),
            binding.as_ptr(),
            binding.len(),
            material.as_ptr(),
            out.as_mut_ptr(),
        )
    };
    if len != out.len() as isize {
        return Err(ErrorKind::InvalidData.into());
    }
    verify(owner, binding, &out)?;
    Ok(out)
}

pub(crate) fn verify(owner: &[u8], binding: &[u8], sealed: &Envelope) -> io::Result<()> {
    // SAFETY: inputs are borrowed for one synchronous call. Swift copies
    // exactly the given lengths and 113 bytes from sealed, never writing.
    let valid = unsafe {
        aether_owner_verify(
            owner.as_ptr(),
            owner.len(),
            binding.as_ptr(),
            binding.len(),
            sealed.as_ptr(),
        )
    };
    if valid != 1 {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(())
}

use std::{ffi::c_void, ptr::NonNull};

unsafe extern "C" {
    fn aether_user_keys(
        password: *const u8,
        length: usize,
        binding: *const u8,
        size: usize,
        record: *mut u8,
        create: isize,
    ) -> *mut c_void;
    fn aether_release_user_keys(keys: *mut c_void);
}

/// One Swift-owned set. Never shared with the guest or another session.
pub(crate) struct UserKeys(NonNull<c_void>);
pub(crate) type UserRecord = [u8; 174];

impl UserKeys {
    pub(crate) fn acquire(
        password: &[u8],
        binding: &[u8],
        record: &mut UserRecord,
        create: bool,
    ) -> io::Result<Self> {
        if password.is_empty() || binding.is_empty() {
            return Err(ErrorKind::InvalidInput.into());
        }
        // SAFETY: the two slices and exclusive 174-byte record remain valid
        // through this call. Swift retains only its own typed key objects.
        let ptr = unsafe {
            aether_user_keys(
                password.as_ptr(),
                password.len(),
                binding.as_ptr(),
                binding.len(),
                record.as_mut_ptr(),
                isize::from(create),
            )
        };
        NonNull::new(ptr)
            .map(Self)
            .ok_or_else(|| ErrorKind::InvalidData.into())
    }
}

impl Drop for UserKeys {
    fn drop(&mut self) {
        // SAFETY: the successful acquire transferred one retained reference.
        // No Clone or other path to release the object exists.
        unsafe { aether_release_user_keys(self.0.as_ptr()) }
    }
}

unsafe extern "C" {
    fn aether_owner_seal_message(
        owner: *const u8,
        size: usize,
        binding: *const u8,
        count: usize,
        sealed: *const u8,
        plain: *const u8,
        length: usize,
        out: *mut u8,
        capacity: usize,
    ) -> isize;
    fn aether_owner_open_message(
        owner: *const u8,
        size: usize,
        binding: *const u8,
        count: usize,
        sealed: *const u8,
        combined: *const u8,
        length: usize,
        out: *mut u8,
        capacity: usize,
    ) -> isize;
}

pub(crate) fn seal_message(
    owner: &[u8],
    binding: &[u8],
    sealed: &Envelope,
    plain: &[u8],
) -> io::Result<Vec<u8>> {
    if plain.is_empty() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let capacity = plain
        .len()
        .checked_add(28)
        .ok_or(ErrorKind::InvalidInput)?;
    let mut out = vec![0u8; capacity];
    // SAFETY: synchronous Swift C ABI (Int has pointer width). All immutable
    // slices and the 113-byte record remain live, exclusive output cannot alias
    // them. Swift retains no pointers and writes exactly `capacity` bytes.
    let written = unsafe {
        aether_owner_seal_message(
            owner.as_ptr(),
            owner.len(),
            binding.as_ptr(),
            binding.len(),
            sealed.as_ptr(),
            plain.as_ptr(),
            plain.len(),
            out.as_mut_ptr(),
            out.len(),
        )
    };
    if written != capacity as isize {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(out)
}

pub(crate) fn open_message(
    owner: &[u8],
    binding: &[u8],
    sealed: &Envelope,
    combined: &[u8],
    out: &mut [u8],
) -> io::Result<()> {
    if out.is_empty() || combined.len().checked_sub(28) != Some(out.len()) {
        return Err(ErrorKind::InvalidInput.into());
    }
    // SAFETY: synchronous Swift C ABI (Int has pointer width). All immutable
    // slices and the 113-byte record remain live, exclusive output cannot
    // alias them. Swift retains no pointers and writes only after verification.
    let written = unsafe {
        aether_owner_open_message(
            owner.as_ptr(),
            owner.len(),
            binding.as_ptr(),
            binding.len(),
            sealed.as_ptr(),
            combined.as_ptr(),
            combined.len(),
            out.as_mut_ptr(),
            out.len(),
        )
    };
    if written != out.len() as isize {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(())
}
