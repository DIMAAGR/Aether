//! Per-operation concurrency. Callers choose the tasks, bounds and order,
//! and release writers before a join that depends on EOF.
mod observation;
pub(in crate::core) use observation::ObservedChild;

use std::io;

/// Join every started supervisor explicitly, including after a panic.
/// A panic prevents certification of the operation. Otherwise keep its
/// first I/O failure, followed by observer errors in the caller's order.
pub(in crate::core) fn collect_scoped<'scope>(
    mut operation: io::Result<()>,
    monitors: impl IntoIterator<
        Item = (
            &'static str,
            std::thread::ScopedJoinHandle<'scope, io::Result<()>>,
        ),
    >,
) -> io::Result<()> {
    let mut panic = None;
    for (name, monitor) in monitors {
        match monitor.join() {
            Ok(result) => operation = operation.and(result),
            Err(_) => {
                panic.get_or_insert(name);
            }
        }
    }
    match panic {
        Some(name) => Err(io::Error::other(name)),
        None => operation,
    }
}
