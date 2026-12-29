//! Single private Health fixture slot. No Android session, external client or battery read.
#![allow(dead_code, unused_imports)]

use std::fs::{File, OpenOptions};
use std::os::{
    fd::{AsFd, AsRawFd, BorrowedFd},
    unix::fs::{MetadataExt, OpenOptionsExt},
};

include!("owner.rs");
#[cfg(feature = "tracking")]
mod alloc_profile;
mod digest;
#[cfg(feature = "tracking")]
#[global_allocator]
static ALLOC: alloc_profile::TrackingAlloc = alloc_profile::TrackingAlloc;

thread_local! { static READS: Cell<u8> = const { Cell::new(0) }; }

impl PowerSource {
    fn read() -> io::Result<Self> {
        READS.set(READS.get() + 1);
        Ok(Self::default())
    }
}

fn watch_power() -> io::Result<Notification> {
    Notification::subscribe(c"self.aether.health.cleanup")
}

#[derive(Default)]
struct Peer {
    calls: RefCell<Vec<(u32, Vec<u8>)>>,
    actions: RefCell<Vec<u8>>,
}

impl Peers for Peer {
    fn watch(&self, handle: u32) -> io::Result<()> {
        self.actions
            .borrow_mut()
            .extend([1, handle.try_into().unwrap()]);
        Ok(())
    }
    fn changed(&self, handle: u32, bytes: Vec<u8>) -> io::Result<()> {
        self.calls.borrow_mut().push((handle, bytes));
        Ok(())
    }
    fn forget(&self, handle: u32, died: bool) -> io::Result<()> {
        self.actions
            .borrow_mut()
            .extend([2, handle.try_into().unwrap(), died.into()]);
        Ok(())
    }
    fn acknowledge_late(&self, cookie: u64) -> io::Result<()> {
        self.actions
            .borrow_mut()
            .extend([3, cookie.try_into().unwrap()]);
        Ok(())
    }
}

// Construct the same Binder offsets as reconstrucao_health::call before the
// window. Retain replies until verification to consume every returned byte.
fn request(handle: u32) -> (Vec<u8>, [u64; 1]) {
    let mut w = Writer::default();
    w.interface(DESCRIPTOR);
    let offset = w.bytes.len() as u64;
    for word in [0x7368_2a85_u32 as i32, 0, handle as i32, 0, 0, 0, 12] {
        w.i32(word);
    }
    (w.bytes, [offset])
}

trait Owner: Service {
    fn health(&self) -> &Health<'_, Peer>;
}
impl Owner for Health<'_, Peer> {
    fn health(&self) -> &Health<'_, Peer> {
        self
    }
}
impl<F: FnMut(Observation)> Owner for Observed<'_, Peer, F> {
    fn health(&self) -> &Health<'_, Peer> {
        &self.health
    }
}

fn idle(owner: &impl Owner) -> bool {
    let h = owner.health();
    h.changes.is_none() && h.known.is_none() && h.callbacks.capacity() == 0
}

fn cycle(mut owner: impl Owner, requests: &[Call<'_>; 4]) -> ([Parcel; 4], bool) {
    let a = owner.answer(&requests[0]);
    let b = owner.answer(&requests[1]);
    owner.died(7);
    owner.died(7);
    owner.died(8);
    let released = idle(&owner);
    let c = owner.answer(&requests[2]);
    let d = owner.answer(&requests[3]);
    ([a, b, c, d], released && idle(&owner))
}

struct Sample {
    start: i64,
    end: i64,
    process: ChildUsage,
}

impl Sample {
    fn take() -> io::Result<Self> {
        let start = clock_ns(Clock::UptimeRaw)?;
        let process = current_usage()?;
        let end = clock_ns(Clock::UptimeRaw)?;
        Ok(Self {
            start,
            end,
            process,
        })
    }

    fn json(&self, pid: u32) -> String {
        let u = &self.process.usage;
        format!(
            concat!(
                "{{\"monotonic_ns\":{},\"sample_end_ns\":{},\"pid\":{},\"start_ticks\":{},",
                "\"timebase\":{:?},\"user_ticks\":{},\"system_ticks\":{},\"footprint_bytes\":{}}}"
            ),
            self.start,
            self.end,
            pid,
            u.ri_proc_start_abstime,
            self.process.timebase,
            u.ri_user_time,
            u.ri_system_time,
            u.ri_phys_footprint
        )
    }
}

struct Sink<W> {
    output: W,
    events: u32,
    written: usize,
    failed: bool,
}
impl<W: Write> Write for Sink<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let count = self.output.write(bytes)?;
        self.written += count;
        Ok(count)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.output.flush()
    }
}
impl<W: Write> Sink<W> {
    fn new(output: W) -> Self {
        Self {
            output,
            events: 0,
            written: 0,
            failed: false,
        }
    }
    fn publish(&mut self, event: Observation, pid: i32) {
        if self.failed {
            return;
        }
        match clock_ns(Clock::UptimeRaw).and_then(|ns| emit(self, event, ns as u64, pid)) {
            Ok(()) => self.events += 1,
            Err(_) => self.failed = true,
        }
    }
}

fn descriptor_count() -> io::Result<u32> {
    fd_count(std::process::id() as i32, 1024, &mut Vec::new()).ok_or(io::ErrorKind::Other.into())
}

fn main() -> io::Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let [flag, id, pin, block, slot, mode, lane, build] = args.as_slice() else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    let hex = |x: &str, len| x.len() == len && x.bytes().all(|c| c.is_ascii_hexdigit());
    let block: u32 = block.parse().map_err(|_| io::ErrorKind::InvalidInput)?;
    let slot: u32 = slot.parse().map_err(|_| io::ErrorKind::InvalidInput)?;
    let tracking = cfg!(feature = "tracking");
    let cwd = std::fs::metadata(".")?;
    // SAFETY: geteuid has no parameters and returns this process's effective UID.
    if flag != "--slot"
        || !hex(id, 32)
        || !hex(pin, 64)
        || !hex(build, 64)
        || block >= 10000
        || slot >= 4
        || !matches!(mode.as_str(), "R" | "O1" | "O2" | "O3")
        || !matches!(lane.as_str(), "timing" | "memory" | "allocations")
        || tracking != (lane == "allocations")
        || cwd.mode() & 0o077 != 0
        || cwd.uid() != unsafe { libc::geteuid() }
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    #[cfg(feature = "tracking")]
    if std::env::var("AETHER_ALLOC_PROFILE").as_deref() != Ok("allocator.jsonl")
        || !std::fs::symlink_metadata("allocator.jsonl")
            .is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }

    let mut resolution = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: resolution is a live writable timespec.
    if unsafe { libc::clock_getres(libc::CLOCK_UPTIME_RAW, &mut resolution) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let clock = checked_clock_ns(resolution.tv_sec, resolution.tv_nsec)?;
    assert!(clock > 0);
    let pid = std::process::id();
    // Same private descriptor and reserved storage for every arm. O1 never
    // writes. O2 archives its exact memory prefix only after both samples.
    let baseline = descriptor_count()?;
    let mut sink = Sink::new(
        OpenOptions::new()
            .create_new(true)
            .append(true)
            .mode(0o600)
            .open("health.jsonl")?,
    );
    let mut storage = [0u8; 7 * 384];
    let mut memory = Sink::new(io::Cursor::new(&mut storage[..]));
    let mut states = [None; 7];
    let mut count = 0usize;
    let peer = Peer::default();
    peer.calls.borrow_mut().reserve_exact(3);
    peer.actions.borrow_mut().reserve_exact(17);
    let input = [7, 8, 9, 9].map(request);
    let calls = std::array::from_fn(|i| Call {
        node: 1,
        pid: 1,
        security_context: &[],
        uid: 1000,
        code: if i == 3 { 2 } else { 1 },
        parcel: &input[i].0,
        objects: &input[i].1,
    });
    READS.set(0);
    let before = descriptor_count()?;
    assert_eq!(before, baseline + 1);
    let first = Sample::take()?;
    #[cfg(feature = "tracking")]
    alloc_profile::init();
    let health = Health::new(&peer);
    let (replies, released) = match mode.as_str() {
        "O1" => cycle(
            Observed::new(health, |event| {
                if let Some(state) = states.get_mut(count) {
                    *state = Some((event.generation, event.consumers, event.resources));
                }
                count += 1;
            }),
            &calls,
        ),
        "O2" => cycle(
            Observed::new(health, |event| memory.publish(event, pid as i32)),
            &calls,
        ),
        "O3" => cycle(
            Observed::new(health, |event| sink.publish(event, pid as i32)),
            &calls,
        ),
        "R" => cycle(health, &calls),
        _ => unreachable!(),
    };
    #[cfg(feature = "tracking")]
    alloc_profile::finish();
    let last = Sample::take()?;

    // The raw allocation pair has its own nested lifetime. The coordinator
    // verifies that lifetime before selecting those endpoints for this lane.
    assert_eq!(descriptor_count()?, before);
    assert!(released && !sink.failed && !memory.failed);
    let (events, written) = match mode.as_str() {
        "O1" => {
            let expected = [
                (0, 0, 0),
                (1, 1, 1),
                (1, 2, 1),
                (1, 1, 1),
                (1, 0, 0),
                (2, 1, 1),
                (2, 0, 0),
            ];
            assert_eq!(states, expected.map(Some));
            assert_eq!(count, states.len());
            (count as u32, 0)
        }
        "O2" => {
            sink.output
                .write_all(&memory.output.get_ref()[..memory.written])?;
            (memory.events, memory.written)
        }
        _ => (sink.events, sink.written),
    };
    sink.flush()?;
    assert_eq!(sink.output.metadata()?.len(), written as u64);
    drop(sink);
    assert_eq!(descriptor_count()?, baseline);
    assert_eq!(READS.get(), 3);
    let bytes = Health::<Peer>::notification(&PowerSource::default());
    let notifications = peer.calls.into_inner();
    assert_eq!(notifications.len(), 3);
    for ((handle, payload), expected) in notifications.iter().zip([7, 8, 9]) {
        assert_eq!(*handle, expected);
        assert_eq!(payload, &bytes);
    }
    let mut result = peer.actions.into_inner();
    for reply in replies {
        assert_eq!(reply.bytes, [0; 4]);
        result.extend(reply.bytes);
    }
    let result = digest::sha256_hex(&result);
    let (start, end) = if lane == "memory" {
        (first.start, last.end)
    } else {
        (first.end, last.start)
    };
    println!(
        concat!(
            "{{\"run\":{{\"intent\":\"{}\",\"id\":\"{}\",\"block\":{},\"slot\":{},",
            "\"mode\":\"{}\",\"lane\":\"{}\",\"build\":\"{}\",\"pid\":{},",
            "\"start_ticks\":{},\"started\":{},\"ended\":{},\"unit\":\"uptime_ns\",",
            "\"clock\":{},\"completed\":1,\"result\":\"{}\",\"events\":{},",
            "\"written\":{},\"lost\":0}},\"samples\":[{},{}]}}"
        ),
        pin,
        id,
        block,
        slot,
        mode,
        lane,
        build,
        pid,
        first.process.usage.ri_proc_start_abstime,
        start,
        end,
        clock,
        result,
        events,
        written,
        first.json(pid),
        last.json(pid)
    );
    Ok(())
}
