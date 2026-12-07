//! Binder Android. A descrição aberta pertence ao processo convidado.

mod context_transport;
mod domain;
mod parcel;
mod policy;

pub(crate) use context_transport::supervise;
use domain::Lease;
pub(crate) use domain::{ContextError, ContextNode, Domain};
pub(crate) use parcel::{ACCEPT_FDS, Delivery, MAX_OFFSETS, MAX_PARCEL, ONE_WAY, Parcel};
pub use policy::FixturePrincipal;

use std::{collections::BTreeMap, fs::File, io, os::unix::fs::FileExt, sync::Arc};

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

pub(crate) struct Receiver {
    pub(crate) base: usize,
    pub(crate) file: Arc<File>,
    active: bool,
}

impl Receiver {
    pub(crate) fn active(&self) -> bool {
        self.active
    }

    pub(crate) fn publish(&mut self, bytes: &[u8]) -> io::Result<()> {
        if self.active {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        self.file.write_all_at(bytes, 0)?;
        self.active = true;
        Ok(())
    }

    pub(crate) fn clear(&mut self) -> io::Result<()> {
        if !self.active {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.file.set_len(0)?;
        self.active = false;
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct OpenFile {
    max_threads: u32,
    oneway_spam_detection: bool,
    loopers: BTreeMap<i64, Looper>,
    receiver: Option<Receiver>,
    pub(crate) completions: BTreeMap<i64, usize>,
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
        self.completions.remove(&tid);
    }

    pub(crate) fn receiver_mapped(&self) -> bool {
        self.receiver.is_some()
    }

    pub(crate) fn register_receiver_mapping(&mut self, base: usize, file: Arc<File>) {
        self.receiver = Some(Receiver {
            base,
            file,
            active: false,
        });
    }

    pub(crate) fn receiver(&mut self) -> Option<&mut Receiver> {
        self.receiver.as_mut()
    }

    pub(crate) fn set_oneway_spam_detection(&mut self, enabled: bool) {
        self.oneway_spam_detection = enabled;
    }

    pub(crate) fn set_max_threads(&mut self, limit: u32) {
        self.max_threads = limit;
    }
}
