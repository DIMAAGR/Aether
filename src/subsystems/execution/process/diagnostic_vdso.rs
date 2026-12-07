use super::PAGE_SIZE;
use crate::platforms::memory::{Protection, Reservation};
use std::{io, ptr, slice};

std::arch::global_asm!(include_str!("diagnostic_vdso.S"));

unsafe extern "C" {
    static aether_vdso_start: u8;
    static aether_vdso_end: u8;
}

pub(super) fn map() -> io::Result<Reservation> {
    let page = PAGE_SIZE as usize;
    let start = ptr::addr_of!(aether_vdso_start);
    let end = ptr::addr_of!(aether_vdso_end);
    let len = end.addr() - start.addr();
    if len > page {
        return Err(io::Error::other("vDSO diagnóstico excede uma página"));
    }
    // SAFETY: both assembly labels bound a single contiguous, immutable blob
    // in the current executable, including its resolved bridge literal.
    let bytes = unsafe { slice::from_raw_parts(start, len) };
    let mut image = Reservation::new(page)?;
    image.load(0..page, 0, bytes, Protection::ReadExecute)?;
    Ok(image)
}
