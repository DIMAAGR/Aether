//! Aether Traces for the IHealth notification gate. The session owner
//! grants one append-only output at worker startup. The reader has no route
//! back into IHealth and no way to register a callback through this journal.
use super::*;
use crate::android::health::{self, Observation};
use crate::core::constants::logs as log_files;

/// Bind the trace to the existing session file before spawn. In particular
/// the worker never resolves a path supplied by a caller or by an APK.
pub(super) fn destination(logs: &Path) -> io::Result<File> {
    let directory = private_files::open_search_root(logs)?;
    let file = private_files::open_for_append(&directory, log_files::ACTIVATION.as_bytes(), false)?;
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.nlink() != 1
        || metadata.uid() != directory.metadata()?.uid()
        || metadata.mode() & 0o022 != 0
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(file)
}

/// The callback set and notification belong to the same thread. Reject
/// impossible combinations instead of publishing a believable partial row.
/// The vocabulary is closed. No callback identity or battery data is logged.
fn emit(out: &mut impl Write, observation: Observation, at: u64, pid: i32) -> io::Result<()> {
    let Observation {
        consumers,
        generation,
        resources,
    } = observation;
    let (state, reason) = match (generation, consumers, resources) {
        (0, 0, 0) => ("dormant", "never_requested"),
        (1.., 1.., 1) => ("active", "live_callbacks"),
        (1.., 0, 0) => ("released", "last_consumer_left"),
        _ => return Err(io::ErrorKind::InvalidData.into()),
    };
    // Fixed keys, a closed reason vocabulary and four bounded counters.
    // Even maximum-width fields fit. If the schema grows beyond this
    // buffer, formatting fails before a single byte reaches the journal.
    let mut storage = [0u8; 384];
    use crate::core::constants::gates::{HEALTH_ID, HEALTH_RESOURCE, POLICY};
    let mut line = io::Cursor::new(&mut storage[..]);
    write!(
        line,
        "{{\"event\":\"qgk.snapshot\",\"schema\":1,\"monotonic_ns\":{at},\"pid\":{pid},\
        \"gate\":\"{HEALTH_ID}\",\"state\":\"{state}\",\"consumers\":{consumers},\
        \"generation\":{generation},\"policy\":\"{POLICY}\",\"resource\":\"{HEALTH_RESOURCE}\",\
        \"reason\":\"{reason}\",\"resources\":{resources}}}\n"
    )?;
    let len = line.position() as usize;
    append(out, &storage[..len])
}

/// Traces from Health and the broker share one append-only journal with
/// the supervisor. A retry of the suffix could splice two producers' rows.
pub(super) fn append(out: &mut impl Write, row: &[u8]) -> io::Result<()> {
    if out.write(row)? != row.len() {
        return Err(io::ErrorKind::WriteZero.into());
    }
    Ok(())
}

/// Private entry point for a hosted worker with a session-scoped output.
/// A failed trace is diagnostic only. Detach it after the first loss and
/// keep serving the callbacks already held by the Android service.
#[doc(hidden)]
pub fn traced_health(channel: UnixStream, output: File) -> io::Result<()> {
    let mut output = Some(output);
    let pid = process::pid();
    health::serve_observed(channel, move |event| {
        let Some(file) = &mut output else { return };
        if let Err(error) = uptime_ns().and_then(|at| {
            let at = u64::try_from(at).map_err(|_| io::ErrorKind::InvalidData)?;
            emit(file, event, at, pid)
        }) {
            // Drop the journal before reporting. stderr can fail in the
            // same teardown, and a panic here would terminate IHealth.
            output = None;
            let _ = writeln!(io::stderr(), "health: qgk trace lost: {error}");
        }
    })
}

#[cfg(test)]
mod reconstrucao_trace;
