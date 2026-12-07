//! Binder Android. A descrição aberta pertence ao processo convidado.

pub(crate) const DEVICE: &[u8] = b"/dev/binder";
pub(crate) const VERSION: u32 = 8; // binder_uintptr_t de 64 bits.

#[derive(Default)]
pub(crate) struct OpenFile {
    max_threads: u32,
}

impl OpenFile {
    pub(crate) fn set_max_threads(&mut self, limit: u32) {
        self.max_threads = limit;
    }
}
