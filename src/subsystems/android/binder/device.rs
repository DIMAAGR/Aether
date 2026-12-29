//! State of one open Binder description. Each thread owns its submission
//! queue, while the looper budget and mapped arena belong to the open file.
use super::{Receiver, domain::Lease};
use std::{
    collections::{BTreeMap, VecDeque},
    fs::File,
    io::Write as _,
    sync::Arc,
};

pub(crate) const DEVICE: &[u8] = b"/dev/binder";
pub(crate) const HW_DEVICE: &[u8] = b"/dev/hwbinder";
pub(crate) const VERSION: u32 = 8; // binder_uintptr_t de 64 bits.

#[derive(Default)]
struct Looper {
    entered: bool,
    registered: bool,
    waiting: bool,
    exited: bool,
}

pub(crate) enum LooperCommand {
    Register,
    Enter,
    Exit,
}

/// Outcome of a transaction a thread submitted.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Submission {
    Complete,
    /// The target died first: no reply will come.
    TargetDied,
    /// The call goes nowhere, and its thread learns it as from the kernel.
    Refused,
}

/// A pool thread slower than this to register is reported.
const SLOW_SPAWN: std::time::Duration = std::time::Duration::from_millis(50);

#[derive(Default)]
pub(crate) struct OpenFile {
    hardware: bool,
    max_threads: u32,
    spawn_pending: bool,
    // When the outstanding BR_SPAWN_LOOPER was handed out.
    spawn_requested: Option<std::time::Instant>,
    oneway_spam_detection: bool,
    loopers: BTreeMap<i64, Looper>,
    receiver: Option<Receiver>,
    // What each thread reads about its own submissions, in order.
    pub(crate) submissions: BTreeMap<i64, VecDeque<Submission>>,
    context_manager: Option<Lease>,
}

impl OpenFile {
    pub(crate) fn hardware() -> Self {
        Self {
            hardware: true,
            ..Self::default()
        }
    }

    pub(crate) fn device(&self) -> &'static [u8] {
        if self.hardware { HW_DEVICE } else { DEVICE }
    }

    pub(crate) fn hold_context(&mut self, manager: Lease) {
        self.context_manager = Some(manager);
    }

    pub(crate) fn looper_command(&mut self, tid: i64, command: LooperCommand) {
        let looper = self.loopers.entry(tid).or_default();
        match command {
            LooperCommand::Register => {
                if self.spawn_pending && !looper.entered && !looper.registered && !looper.exited {
                    self.spawn_pending = false;
                    looper.registered = true;
                    // Includes the runtime's own thread setup (JavaVM attach in
                    // Java processes). Reported only when it delays the pool.
                    if let Some(delay) = self.spawn_requested.take().map(|asked| asked.elapsed())
                        && delay >= SLOW_SPAWN
                    {
                        let _ = writeln!(
                            std::io::stderr(),
                            "binder: thread do pool registrada {} ms depois do pedido tid={tid}",
                            delay.as_millis()
                        );
                    }
                }
            }
            LooperCommand::Enter if !looper.registered => looper.entered = true,
            LooperCommand::Enter => (),
            LooperCommand::Exit => looper.exited = true,
        }
    }

    pub(crate) fn waiting(&mut self, tid: i64, waiting: bool) {
        if let Some(looper) = self.loopers.get_mut(&tid) {
            looper.waiting = waiting;
        }
    }

    // The initial BC_ENTER_LOOPER thread is not charged against max_threads.
    // One BR_SPAWN_LOOPER remains outstanding until BC_REGISTER_LOOPER.
    pub(crate) fn request_looper(&mut self, tid: i64) -> bool {
        if self.spawn_pending
            || !self
                .loopers
                .get(&tid)
                .is_some_and(|l| (l.entered || l.registered) && !l.exited)
            || self.max_threads == 0
        {
            return false;
        }
        // A registered thread still counts against the limit after Exit
        // until thread_exit removes it. An exited waiter cannot serve work.
        let mut registered = 0;
        for looper in self.loopers.values() {
            if looper.waiting && !looper.exited && (looper.entered || looper.registered) {
                return false;
            }
            registered += u32::from(looper.registered);
            if registered >= self.max_threads {
                return false;
            }
        }
        self.spawn_pending = true;
        self.spawn_requested = Some(std::time::Instant::now());
        true
    }

    pub(crate) fn cancel_spawn(&mut self) {
        self.spawn_pending = false;
        self.spawn_requested = None;
    }

    pub(crate) fn thread_exit(&mut self, tid: i64) {
        self.loopers.remove(&tid);
        self.submissions.remove(&tid);
    }

    pub(crate) fn receiver_mapped(&self) -> bool {
        self.receiver.is_some()
    }

    pub(crate) fn register_receiver_mapping(&mut self, base: usize, len: usize, file: Arc<File>) {
        self.receiver = Some(Receiver::new(base, len, file));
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
