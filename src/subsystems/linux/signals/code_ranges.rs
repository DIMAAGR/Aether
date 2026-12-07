use super::SIGNAL_WORKER;
use crate::subsystems::linux::Pending;
use std::{
    ops::Range,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

const MAX_CODE_RANGES: usize = 128;
static EXECUTABLE: [(AtomicUsize, AtomicUsize); MAX_CODE_RANGES] =
    [const { (AtomicUsize::new(0), AtomicUsize::new(0)) }; MAX_CODE_RANGES];

pub(in crate::subsystems::linux) fn add_code(range: Range<usize>) -> Result<(), Pending> {
    if !SIGNAL_WORKER.load(Relaxed) {
        return Ok(());
    }
    for (start, end) in &EXECUTABLE {
        if start.load(Relaxed) == 0 {
            end.store(range.end, Relaxed);
            start.store(range.start, std::sync::atomic::Ordering::Release);
            return Ok(());
        }
    }
    Err(Pending("limite de janelas executáveis para sinais"))
}

pub(in crate::subsystems::linux) fn remove_code(range: &Range<usize>) {
    for (start, end) in &EXECUTABLE {
        if start.load(Relaxed) < range.end && end.load(Relaxed) > range.start {
            start.store(0, std::sync::atomic::Ordering::Release);
        }
    }
}

pub(super) fn code_range(pc: usize) -> Option<Range<usize>> {
    EXECUTABLE.iter().find_map(|(start, end)| {
        let start = start.load(std::sync::atomic::Ordering::Acquire);
        let end = end.load(Relaxed);
        (start != 0 && (start..end).contains(&pc)).then_some(start..end)
    })
}
