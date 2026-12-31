//! Per-operation concurrency. Callers choose the tasks, bounds and order,
//! and release writers before a join that depends on EOF.
mod observation;
pub(in crate::core) use observation::ObservedChild;

use std::io;

/// Join every started supervisor explicitly, including after a panic.
/// A panic prevents certification of the operation. Otherwise keep its
/// first I/O failure, followed by observer errors in the caller's order.
pub(in crate::core) fn collect_scoped<'scope>(
    operation: io::Result<()>,
    monitors: impl IntoIterator<
        Item = (
            &'static str,
            std::thread::ScopedJoinHandle<'scope, io::Result<()>>,
        ),
    >,
) -> io::Result<()> {
    let mut results = crate::core::contracts::completion::MonitorResults::new(operation);
    for (name, monitor) in monitors {
        results.record(name, monitor.join());
    }
    results.finish()
}
