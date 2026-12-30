//! Each endpoint serializes its own transitions. A shared append descriptor
//! orders complete rows across endpoints and the other session producers.
use super::{Observation, append};
use std::{
    io::{self, Write},
    sync::atomic::{AtomicBool, Ordering::Relaxed},
};

pub(super) struct Delivery {
    launch: u64,
    pid: i32,
    lost: AtomicBool,
}

impl Delivery {
    pub(super) fn new(launch: u64, pid: i32) -> Self {
        Self {
            launch,
            pid,
            lost: AtomicBool::new(false),
        }
    }

    pub(super) fn report(
        &self,
        out: &mut impl Write,
        endpoint: usize,
        sequence: u64,
        event: Observation,
        clock: impl FnOnce() -> io::Result<i64>,
    ) {
        // Loss is advisory. Another endpoint already writing may still
        // finish its row. No lock here can delay the broker's policy path.
        if self.lost.load(Relaxed) {
            return;
        }
        let result = clock().and_then(|at| {
            let at = u64::try_from(at).map_err(|_| io::ErrorKind::InvalidData)?;
            let endpoint = u32::try_from(endpoint).map_err(|_| io::ErrorKind::InvalidData)?;
            emit(out, self.launch, self.pid, endpoint, sequence, at, event)
        });
        if let Err(error) = result
            && !self.lost.swap(true, Relaxed)
        {
            let _ = writeln!(io::stderr(), "broker: qgk trace lost: {error}");
        }
    }
}

pub(super) fn emit(
    out: &mut impl Write,
    launch: u64,
    pid: i32,
    endpoint: u32,
    sequence: u64,
    at: u64,
    event: Observation,
) -> io::Result<()> {
    let Observation {
        consumers,
        resources,
        generation,
        closed,
    } = event;
    if launch == 0 || pid <= 0 || endpoint == 0 || sequence == 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let (state, reason) = match (closed, generation, consumers, resources) {
        (true, _, 0, 0) => ("closed", "endpoint_closed"),
        (false, 0, 0, 0) => ("dormant", "never_requested"),
        (false, 1.., 1..=64, 1) => ("active", "live_blockers"),
        (false, 1.., 0, 0) => ("released", "last_consumer_left"),
        _ => return Err(io::ErrorKind::InvalidData.into()),
    };
    let mut storage = [0u8; 512];
    use crate::core::constants::gates::{POLICY, SUSPEND_ID, SUSPEND_RESOURCE};
    let mut line = io::Cursor::new(&mut storage[..]);
    write!(
        line,
        "{{\"event\":\"qgk.snapshot\",\"schema\":2,\"monotonic_ns\":{at},\"pid\":{pid},\
        \"gate\":\"{SUSPEND_ID}\",\"state\":\"{state}\",\"consumers\":{consumers},\
        \"generation\":{generation},\"policy\":\"{POLICY}\",\"resource\":\"{SUSPEND_RESOURCE}\",\
        \"reason\":\"{reason}\",\"resources\":{resources},\"launch\":{launch},\
        \"endpoint\":{endpoint},\"sequence\":{sequence}}}\n"
    )?;
    let len = line.position() as usize;
    append(out, &storage[..len])
}
