//! Binder Android. A descrição aberta pertence ao processo convidado.

mod context_transport;
mod domain;
mod policy;

pub(crate) use context_transport::supervise;
use domain::Lease;
pub(crate) use domain::{ContextError, ContextNode, Domain};
pub use policy::FixturePrincipal;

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
    oneway_spam_detection: bool,
    loopers: BTreeMap<i64, Looper>,
    receiver_mapped: bool,
    context_manager: Option<Lease>,
}

impl OpenFile {
    pub(crate) fn hold_context(&mut self, manager: Lease) {
        self.context_manager = Some(manager);
    }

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

    pub(crate) fn receiver_mapped(&self) -> bool {
        self.receiver_mapped
    }

    pub(crate) fn register_receiver_mapping(&mut self) {
        self.receiver_mapped = true;
    }

    pub(crate) fn set_oneway_spam_detection(&mut self, enabled: bool) {
        self.oneway_spam_detection = enabled;
    }

    pub(crate) fn set_max_threads(&mut self, limit: u32) {
        self.max_threads = limit;
    }
}
