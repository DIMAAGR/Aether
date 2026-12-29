//! Real notification and IHealth dispatch, with only power readings and Binder peers supplied.
use super::inspection::Observed;
use super::*;
use std::cell::{Cell, RefCell};
use std::os::fd::AsRawFd;

#[derive(Default)]
pub(super) struct Clients {
    fail: Cell<bool>,
    watched: RefCell<Vec<u32>>,
    pub(super) released: RefCell<Vec<(u32, bool)>>,
    late_acks: RefCell<Vec<u64>>,
    notified: Cell<usize>,
}

impl Peers for Clients {
    fn watch(&self, handle: u32) -> io::Result<()> {
        if self.fail.get() {
            return Err(io::ErrorKind::OutOfMemory.into());
        }
        self.watched.borrow_mut().push(handle);
        Ok(())
    }

    fn forget(&self, handle: u32, died: bool) -> io::Result<()> {
        self.released.borrow_mut().push((handle, died));
        Ok(())
    }

    fn acknowledge_late(&self, cookie: u64) -> io::Result<()> {
        self.late_acks.borrow_mut().push(cookie);
        Ok(())
    }

    fn changed(&self, _: u32, _: Vec<u8>) -> io::Result<()> {
        self.notified.set(self.notified.get() + 1);
        Ok(())
    }
}

fn observed<F: FnMut(Observation)>(peers: &Clients, observe: F) -> Observed<'_, Clients, F> {
    let mut health = Health::new(peers);
    health.read = || Ok(PowerSource::default());
    Observed::new(health, observe)
}

fn state(consumers: usize, generation: u64) -> Observation {
    Observation {
        consumers,
        generation,
        resources: usize::from(consumers != 0),
    }
}

pub(super) fn call(service: &mut impl Service, code: u32, handle: Option<u32>) -> i32 {
    let mut parcel = Writer::default();
    parcel.interface(DESCRIPTOR);
    let offset = handle.map(|_| parcel.bytes.len() as u64);
    if let Some(handle) = handle {
        for word in [0x7368_2a85_u32 as i32, 0, handle as i32, 0, 0, 0, 12] {
            parcel.i32(word);
        }
    }
    let reply = service.answer(&Call {
        node: 1,
        pid: 1,
        security_context: &[],
        code,
        uid: 1000,
        parcel: &parcel.bytes,
        objects: offset.as_slice(),
    });
    i32::from_le_bytes(reply.bytes[..4].try_into().unwrap())
}

fn descriptor(service: &mut impl Service) -> i32 {
    let Some(HostEvent::Readable(fd)) = service.event_source().unwrap() else {
        panic!("missing power notification");
    };
    // Prove liveness without assuming the descriptor number stays unused after release.
    drop(fd.try_clone_to_owned().unwrap());
    fd.as_raw_fd()
}

fn empty(service: &mut Observed<'_, Clients, impl FnMut(Observation)>) {
    assert!(service.health.callbacks.is_empty());
    assert!(service.health.changes.is_none());
    assert!(service.health.known.is_none());
    assert!(service.event_source().unwrap().is_none());
}

#[test]
fn dormant_read() {
    let peers = Clients::default();
    let mut events = Vec::new();
    let mut service = observed(&peers, |event| events.push(event));
    service.health.read = || panic!("inspection sampled the host");
    for _ in 0..8 {
        assert_eq!(service.snapshot(), state(0, 0));
    }
    empty(&mut service);
    assert!(peers.watched.borrow().is_empty());
    assert_eq!(events, [state(0, 0)]);
}

#[test]
fn first_consumer() {
    let peers = Clients::default();
    let mut events = Vec::new();
    let mut service = observed(&peers, |event| events.push(event));
    assert_eq!(call(&mut service, 12, None), 0);
    assert_eq!(call(&mut service, 1, None), EX_BAD_PARCELABLE);
    empty(&mut service);
    assert_eq!(call(&mut service, 1, Some(7)), 0);
    descriptor(&mut service);
    assert_eq!(service.snapshot(), state(1, 1));
    assert_eq!(peers.notified.get(), 1);
    drop(service);
    assert_eq!(events, [state(0, 0), state(1, 1)]);
}

#[test]
fn duplicate_consumer() {
    let peers = Clients::default();
    let mut events = Vec::new();
    let mut service = observed(&peers, |event| events.push(event));
    assert_eq!(call(&mut service, 1, Some(7)), 0);
    let fd = descriptor(&mut service);
    for handle in [7, 8] {
        assert_eq!(call(&mut service, 1, Some(handle)), 0);
        assert_eq!(descriptor(&mut service), fd);
    }
    assert_eq!(*peers.watched.borrow(), [7, 8]);
    assert_eq!(peers.notified.get(), 3);
    assert_eq!(events, [state(0, 0), state(1, 1), state(2, 1)]);
}

#[test]
fn failed_watch() {
    let peers = Clients::default();
    let mut events = Vec::new();
    let mut service = observed(&peers, |event| events.push(event));
    peers.fail.set(true);
    assert_eq!(call(&mut service, 1, Some(7)), EX_SERVICE_SPECIFIC);
    empty(&mut service);
    peers.fail.set(false);
    service.health.read = || Err(io::ErrorKind::Other.into());
    assert_eq!(call(&mut service, 1, Some(7)), EX_SERVICE_SPECIFIC);
    empty(&mut service);
    service.health.read = || Ok(PowerSource::default());
    assert_eq!(call(&mut service, 1, Some(7)), 0);
    let fd = descriptor(&mut service);
    peers.fail.set(true);
    assert_eq!(call(&mut service, 1, Some(8)), EX_SERVICE_SPECIFIC);
    assert_eq!(descriptor(&mut service), fd);
    assert_eq!(*peers.watched.borrow(), [7]);
    assert_eq!(events, [state(0, 0), state(1, 1)]);
}

#[test]
fn refuse_live_trim() {
    let peers = Clients::default();
    let mut events = Vec::new();
    let mut service = observed(&peers, |event| events.push(event));
    assert_eq!(call(&mut service, 1, Some(7)), 0);
    let fd = descriptor(&mut service);
    assert!(!service.health.trim());
    assert_eq!(descriptor(&mut service), fd);
    assert!(service.health.known.is_some());
    assert_eq!(call(&mut service, 2, Some(7)), 0);
    assert!(service.health.trim());
    empty(&mut service);
    assert_eq!(events, [state(0, 0), state(1, 1), state(0, 1)]);
}

pub(crate) fn exercise_notifications(observe: impl FnMut(Observation)) {
    let peers = Clients::default();
    let mut service = observed(&peers, observe);
    assert_eq!(call(&mut service, 1, Some(7)), 0);
    let fd = descriptor(&mut service);
    assert_eq!(call(&mut service, 1, Some(8)), 0);
    service.died(7);
    service.died(7);
    assert_eq!(descriptor(&mut service), fd);
    service.died(8);
    empty(&mut service);
    assert_eq!(call(&mut service, 1, Some(9)), 0);
    descriptor(&mut service);
    assert_eq!(call(&mut service, 2, Some(9)), 0);
    empty(&mut service);
    assert_eq!(*peers.released.borrow(), [(7, true), (8, true), (9, false)]);
    assert_eq!(*peers.late_acks.borrow(), [7]);
}

#[test]
fn death_and_reactivation() {
    let mut events = Vec::new();
    exercise_notifications(|event| events.push(event));
    assert_eq!(
        events,
        [
            state(0, 0),
            state(1, 1),
            state(2, 1),
            state(1, 1),
            state(0, 1),
            state(1, 2),
            state(0, 2)
        ]
    );
}

#[test]
fn last_release() {
    let peers = Clients::default();
    let mut events = Vec::new();
    let mut service = observed(&peers, |event| events.push(event));
    assert_eq!(call(&mut service, 1, Some(7)), 0);
    assert_eq!(call(&mut service, 1, Some(8)), 0);
    let fd = descriptor(&mut service);
    assert_eq!(call(&mut service, 2, Some(7)), 0);
    assert_eq!(call(&mut service, 2, Some(7)), EX_ILLEGAL_ARGUMENT);
    assert_eq!(descriptor(&mut service), fd);
    assert_eq!(call(&mut service, 2, Some(8)), 0);
    empty(&mut service);
    assert_eq!(*peers.released.borrow(), [(7, false), (8, false)]);
    assert_eq!(
        events,
        [
            state(0, 0),
            state(1, 1),
            state(2, 1),
            state(1, 1),
            state(0, 1)
        ]
    );
}

/// Inspect the isolated child's open slots, including sparse high numbers.
/// Enumerate first so the directory iterator closes its own descriptor before
/// the probes. Never borrow, duplicate or close a descriptor by its old number.
fn open_slots() -> std::collections::BTreeSet<i32> {
    let slots: Vec<i32> = std::fs::read_dir("/dev/fd")
        .unwrap()
        .map(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_str()
                .unwrap()
                .parse()
                .unwrap()
        })
        .collect();
    slots
        .into_iter()
        .filter(|&number| {
            loop {
                // SAFETY: Darwin F_GETFD takes only two integers. It queries flags
                // without changing ownership, and EBADF is valid for a closed slot.
                if unsafe { libc::fcntl(number, libc::F_GETFD) } != -1 {
                    break true;
                }
                let error = io::Error::last_os_error();
                match error.raw_os_error() {
                    Some(libc::EBADF) => break false,
                    Some(libc::EINTR) => continue,
                    _ => panic!("F_GETFD {number}: {error}"),
                }
            }
        })
        .collect()
}

#[test]
fn no_residual_descriptors() {
    crate::shared::testing::isolated(module_path!(), "no_residual_descriptors", || {
        // Exclude one-time libnotify setup, without keeping a token alive.
        drop(watch_power().unwrap());
        let idle = open_slots();
        let peers = Clients::default();
        let mut service = observed(&peers, |_| {});
        peers.fail.set(true);
        assert_eq!(call(&mut service, 1, Some(7)), EX_SERVICE_SPECIFIC);
        empty(&mut service);
        assert_eq!(open_slots(), idle);
        peers.fail.set(false);
        for died in [true, false] {
            assert_eq!(call(&mut service, 1, Some(7)), 0);
            let reader = service.health.changes.as_ref().unwrap().as_fd().as_raw_fd();
            let active = open_slots();
            assert!(!idle.contains(&reader) && active.contains(&reader));
            for handle in [7, 8] {
                assert_eq!(call(&mut service, 1, Some(handle)), 0);
                assert_eq!(open_slots(), active);
            }
            assert_eq!(call(&mut service, 2, Some(7)), 0);
            assert_eq!(open_slots(), active);
            if died {
                service.died(8);
            } else {
                assert_eq!(call(&mut service, 2, Some(8)), 0);
            }
            empty(&mut service);
            assert_eq!(open_slots(), idle);
        }
        assert_eq!(call(&mut service, 1, Some(9)), 0);
        assert_ne!(open_slots(), idle);
        drop(service);
        assert_eq!(open_slots(), idle);
    });
}

/// An unavailable diagnostic pipe cannot veto registration or retirement.
/// Use a separate process so the runner and unrelated tests keep their stderr.
#[test]
fn closed_diagnostics() {
    use std::{io::Write, os::fd::OwnedFd, process::Stdio};
    const CHILD: &str = "AETHER_HEALTH_CLOSED_DIAGNOSTICS";
    if std::env::var_os(CHILD).is_none() {
        let path = module_path!().split_once("::").unwrap().1;
        let case = format!("{path}::closed_diagnostics");
        let (reader, writer) = UnixStream::pair().unwrap();
        drop(reader);
        let result = crate::platforms::process::sealed(std::env::current_exe().unwrap())
            .args([case.as_str(), "--exact", "--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            .stderr(Stdio::from(OwnedFd::from(writer)))
            .output()
            .unwrap();
        let report = String::from_utf8(result.stdout).unwrap();
        assert!(result.status.success(), "{} {report}", result.status);
        assert!(report.contains("test result: ok. 1 passed"), "{report}");
        return;
    }

    assert!(writeln!(io::stderr(), "probe").is_err());
    let peers = Clients::default();
    let mut events = Vec::new();
    let mut service = observed(&peers, |event| events.push(event));
    service.health.read = || Err(io::ErrorKind::Other.into());
    assert_eq!(call(&mut service, 1, Some(7)), EX_SERVICE_SPECIFIC);
    empty(&mut service);
    service.health.read = || Ok(PowerSource::default());
    assert_eq!(call(&mut service, 1, Some(7)), 0);
    assert_eq!(call(&mut service, 1, Some(8)), 0);
    service.died(7);
    assert_eq!(call(&mut service, 2, Some(8)), 0);
    empty(&mut service);
    assert_eq!(*peers.released.borrow(), [(7, true), (8, false)]);
    assert_eq!(
        events,
        [
            state(0, 0),
            state(1, 1),
            state(2, 1),
            state(1, 1),
            state(0, 1)
        ]
    );
}
