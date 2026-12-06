//! Contabilidade de páginas em intervalos pertencentes ao chamador.

use std::{io, ops::Range};

#[derive(Default)]
pub(crate) struct ResidentPages {
    pub internal: usize,
    pub external: usize,
    pub internal_dirty: usize,
}

impl ResidentPages {
    /// # Safety
    /// O chamador possui todas as páginas de `range` durante a consulta.
    pub(crate) unsafe fn count(
        &mut self,
        range: Range<usize>,
        buffer: &mut [i32],
    ) -> io::Result<()> {
        const PRESENT: i32 = 0x01;
        const FICTITIOUS: i32 = 0x02;
        const DIRTY: i32 = 0x08;
        const SPECULATIVE: i32 = 0x40;
        const EXTERNAL: i32 = 0x80;

        let page = super::page_size();
        assert!(range.start % page == 0 && range.end % page == 0);
        assert!(!buffer.is_empty());
        let mut start = range.start;
        while start < range.end {
            let pages = ((range.end - start) / page).min(buffer.len());
            let mut count = pages as u64;
            // SAFETY: faixa alinhada pertencente ao chamador e saída válida
            // para `count` elementos, conforme o ABI Mach.
            let status = unsafe {
                mach_vm_page_range_query(
                    mach_task_self_,
                    start as u64,
                    (pages * page) as u64,
                    buffer.as_mut_ptr() as u64,
                    &mut count,
                )
            };
            if status != 0 || count != pages as u64 {
                return Err(io::Error::other(format!(
                    "consulta Mach incompleta: status {status}, {count}/{pages} páginas"
                )));
            }
            for &flags in &buffer[..pages] {
                if flags & (PRESENT | FICTITIOUS | SPECULATIVE) != PRESENT {
                    continue;
                }
                if flags & EXTERNAL != 0 {
                    self.external += 1;
                } else {
                    self.internal += 1;
                    self.internal_dirty += usize::from(flags & DIRTY != 0);
                }
            }
            start += pages * page;
        }
        Ok(())
    }
}

unsafe extern "C" {
    static mach_task_self_: libc::mach_port_t;
    fn mach_vm_page_range_query(
        map: libc::mach_port_t,
        address: u64,
        size: u64,
        dispositions: u64,
        count: *mut u64,
    ) -> libc::c_int;
}
