//! Binder Android. A descrição aberta pertence ao processo convidado.

use std::collections::BTreeMap;

pub(crate) const DEVICE: &[u8] = b"/dev/binder";
pub(crate) const VERSION: u32 = 8; // binder_uintptr_t de 64 bits.

#[derive(Default)]
struct Looper {
    entered: bool,
    exited: bool,
}

pub(crate) enum LooperCommand {
    Enter,
    Exit,
}

#[derive(Default)]
pub(crate) struct OpenFile {
    max_threads: u32,
    loopers: BTreeMap<i64, Looper>,
}

impl OpenFile {
    pub(crate) fn looper_command(&mut self, tid: i64, command: LooperCommand) {
        let looper = self.loopers.entry(tid).or_default();
        match command {
            LooperCommand::Enter => looper.entered = true,
            LooperCommand::Exit => looper.exited = true,
        }
    }

    pub(crate) fn thread_exit(&mut self, tid: i64) {
        self.loopers.remove(&tid);
    }

    pub(crate) fn set_max_threads(&mut self, limit: u32) {
        self.max_threads = limit;
    }
}
