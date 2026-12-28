//! Servers that live inside the app. Nothing listens on the Mac: a connection
//! to a place that this process holds is a pair of private sockets, so other
//! processes and devices never reach it.
use super::Endpoint;
use crate::platforms::fd_events::{self, Interest};
use std::{
    collections::VecDeque,
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    os::{
        fd::{AsFd, OwnedFd},
        unix::net::UnixStream,
    },
    sync::{
        Arc, Mutex, MutexGuard, OnceLock, Weak,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

const EACCES: i64 = 13;
const EAGAIN: i64 = 11;
const EINVAL: i64 = 22;
const EADDRINUSE: i64 = 98;
const EADDRNOTAVAIL: i64 = 99;
/// Each connection that waits holds two descriptors of the process.
const MAX_WAITING: usize = 1024;
/// `ip_unprivileged_port_start` and `ip_local_port_range`.
const FIRST_FREE_PORT: u16 = 1024;
const CHOSEN: std::ops::RangeInclusive<u16> = 32768..=60999;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Stream(SocketAddr),
    /// Only its port is of interest: nothing in the process can send to it.
    Datagram(SocketAddr),
    /// An abstract name, with its first zero.
    Name(Vec<u8>),
}

/// One side of a new connection.
pub(super) enum Arrival {
    /// And the address of the other side.
    Ip(OwnedFd, SocketAddr),
    Unix(Endpoint),
}

struct Queue {
    waiting: VecDeque<Arrival>,
    backlog: usize,
    closed: bool,
}

struct Listener {
    /// Readable while a connection waits, with one byte for each.
    ready: Arc<OwnedFd>,
    bell: OwnedFd,
    queue: Mutex<Queue>,
}

/// What `bind` gives a socket, until the socket closes.
pub(super) struct Bound {
    pub(super) place: Place,
    only_v6: bool,
    closed: AtomicBool,
    listener: OnceLock<Listener>,
}

static PLACES: Mutex<Vec<Weak<Bound>>> = Mutex::new(Vec::new());

fn places() -> MutexGuard<'static, Vec<Weak<Bound>>> {
    PLACES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether a socket at `own` hears what goes to `to`.
fn covers(own: IpAddr, only_v6: bool, to: IpAddr) -> bool {
    match own {
        IpAddr::V6(Ipv6Addr::UNSPECIFIED) => to.is_ipv6() || !only_v6,
        IpAddr::V4(Ipv4Addr::UNSPECIFIED) => to.is_ipv4(),
        own => own == to,
    }
}

impl Bound {
    fn overlaps(&self, other: &Bound) -> bool {
        match (&self.place, &other.place) {
            (Place::Name(one), Place::Name(other)) => one == other,
            (Place::Stream(one), Place::Stream(two))
            | (Place::Datagram(one), Place::Datagram(two)) => {
                one.port() == two.port()
                    && (covers(one.ip(), self.only_v6, two.ip())
                        || covers(two.ip(), other.only_v6, one.ip()))
            }
            _ => false,
        }
    }

    fn port(&mut self) -> Option<&mut SocketAddr> {
        match &mut self.place {
            Place::Stream(address) | Place::Datagram(address) => Some(address),
            Place::Name(_) => None,
        }
    }

    /// `listen`. A second one only changes how many may wait.
    pub(super) fn listen(&self, backlog: i32) -> io::Result<()> {
        // Linux admits one more than asked.
        let backlog = usize::try_from(backlog).unwrap_or(MAX_WAITING);
        let backlog = backlog.min(MAX_WAITING - 1) + 1;
        if let Some(listener) = self.listener.get() {
            listener.queue().backlog = backlog;
            return Ok(());
        }
        let (ready, bell) = UnixStream::pair()?;
        ready.set_nonblocking(true)?;
        bell.set_nonblocking(true)?;
        let _ = self.listener.set(Listener {
            ready: Arc::new(ready.into()),
            bell: bell.into(),
            queue: Mutex::new(Queue {
                waiting: VecDeque::new(),
                backlog,
                closed: false,
            }),
        });
        Ok(())
    }

    /// What says that a connection waits.
    pub(super) fn ready(&self) -> Option<Arc<OwnedFd>> {
        self.listener.get().map(|listener| listener.ready.clone())
    }

    /// False when the queue is full or gone.
    pub(super) fn offer(&self, arrival: Arrival) -> bool {
        let Some(listener) = self.listener.get() else {
            return false;
        };
        let mut queue = listener.queue();
        if queue.closed
            || queue.waiting.len() >= queue.backlog
            || fd_events::write_marker(listener.bell.as_fd()).is_err()
        {
            return false;
        }
        queue.waiting.push_back(arrival);
        true
    }

    pub(super) fn accept(&self, waits: bool, timeout: Option<Duration>) -> Result<Arrival, i64> {
        let listener = self.listener.get().ok_or(-EINVAL)?;
        let deadline = timeout.map(|timeout| Instant::now() + timeout);
        loop {
            {
                let mut queue = listener.queue();
                if queue.closed {
                    return Err(-EINVAL);
                }
                if let Some(arrival) = queue.waiting.pop_front() {
                    let _ = fd_events::read_marker(listener.ready.as_fd());
                    return Ok(arrival);
                }
            }
            let left = deadline.map(|at| at.saturating_duration_since(Instant::now()));
            if !waits || left.is_some_and(|left| left.is_zero()) {
                return Err(-EAGAIN);
            }
            let interest = Interest {
                fd: listener.ready.as_fd(),
                read: true,
                write: false,
            };
            fd_events::poll_one(interest, left)
                .map_err(|error| -crate::subsystems::linux::errno::of(&error))?;
        }
    }

    /// Frees the place, drops who waits in it and wakes who accepts.
    pub(super) fn close(&self) {
        self.closed.store(true, Relaxed);
        if let Some(listener) = self.listener.get() {
            let mut queue = listener.queue();
            queue.closed = true;
            queue.waiting.clear();
            let _ = fd_events::write_marker(listener.bell.as_fd());
        }
    }
}

impl Listener {
    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Take a place that nobody here has. Port zero is the choice of the system.
pub(super) fn bind(place: Place, only_v6: bool) -> Result<Arc<Bound>, i64> {
    let mut bound = Bound {
        place,
        only_v6,
        closed: AtomicBool::new(false),
        listener: OnceLock::new(),
    };
    let mut choose = false;
    if let Some(address) = bound.port() {
        let ip = address.ip();
        if !ip.is_unspecified() && !ip.is_loopback() {
            return Err(-EADDRNOTAVAIL);
        }
        choose = address.port() == 0;
        if !choose && address.port() < FIRST_FREE_PORT {
            return Err(-EACCES);
        }
    }
    let mut places = places();
    places.retain(|known| {
        known
            .upgrade()
            .is_some_and(|known| !known.closed.load(Relaxed))
    });
    let taken = |bound: &Bound| {
        (places.iter())
            .filter_map(Weak::upgrade)
            .any(|known| known.overlaps(bound))
    };
    if choose {
        let port = CHOSEN.cycle_from(next_port()).find(|port| {
            bound.port().expect("an address").set_port(*port);
            !taken(&bound)
        });
        port.ok_or(-EADDRINUSE)?;
    } else if taken(&bound) {
        return Err(-EADDRINUSE);
    }
    let bound = Arc::new(bound);
    places.push(Arc::downgrade(&bound));
    Ok(bound)
}

/// A port of a client, which no server can take meanwhile only by chance, as
/// nothing asks for it.
pub(super) fn next_port() -> u16 {
    static NEXT: Mutex<u16> = Mutex::new(0);
    let mut next = NEXT.lock().unwrap_or_else(|e| e.into_inner());
    if !CHOSEN.contains(&*next) {
        let mut seed = [0; 2];
        let _ = crate::platforms::process::entropy(&mut seed);
        let span = CHOSEN.end() - CHOSEN.start() + 1;
        *next = CHOSEN.start() + u16::from_le_bytes(seed) % span;
    }
    let port = *next;
    *next += 1;
    port
}

trait Cycle {
    fn cycle_from(self, first: u16) -> impl Iterator<Item = u16>;
}

impl Cycle for std::ops::RangeInclusive<u16> {
    /// Every port once.
    fn cycle_from(self, first: u16) -> impl Iterator<Item = u16> {
        (first..=*self.end()).chain(*self.start()..first)
    }
}

/// Who accepts connections at a place, if somebody here does.
pub(super) fn listening(to: &Place) -> Option<Arc<Bound>> {
    places().iter().filter_map(Weak::upgrade).find(|bound| {
        bound.listener.get().is_some()
            && !bound.closed.load(Relaxed)
            && match (&bound.place, to) {
                (Place::Name(own), Place::Name(to)) => own == to,
                (Place::Stream(own), Place::Stream(to)) => {
                    own.port() == to.port() && covers(own.ip(), bound.only_v6, to.ip())
                }
                _ => false,
            }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(address: &str) -> Place {
        Place::Stream(address.parse().unwrap())
    }

    fn port(bound: &Bound) -> u16 {
        match &bound.place {
            Place::Stream(address) | Place::Datagram(address) => address.port(),
            Place::Name(_) => 0,
        }
    }

    #[test]
    fn a_place_has_one_owner_until_it_closes() {
        let first = bind(stream("127.0.0.1:0"), false).unwrap();
        let port = port(&first);
        assert!(CHOSEN.contains(&port));
        let error = |place, only| bind(place, only).err();
        for (address, only, expected) in [
            (format!("127.0.0.1:{port}"), false, Some(-EADDRINUSE)),
            (format!("0.0.0.0:{port}"), false, Some(-EADDRINUSE)),
            (format!("[::]:{port}"), false, Some(-EADDRINUSE)),
            (format!("[::]:{port}"), true, None),
            (format!("[::1]:{port}"), false, None),
            ("127.0.0.1:80".into(), false, Some(-EACCES)),
            ("192.0.2.1:0".into(), false, Some(-EADDRNOTAVAIL)),
        ] {
            assert_eq!(error(stream(&address), only), expected, "{address}");
        }
        // Another kind of socket has its own ports.
        let datagram = Place::Datagram(format!("127.0.0.1:{port}").parse().unwrap());
        assert_eq!(error(datagram, false), None);
        first.close();
        assert_eq!(error(stream(&format!("127.0.0.1:{port}")), false), None);
    }

    #[test]
    fn a_queue_is_bounded_and_says_when_somebody_waits() {
        let name = Place::Name(b"\0aether.test.queue".to_vec());
        let bound = bind(name.clone(), false).unwrap();
        assert!(listening(&name).is_none(), "nobody listens yet");
        bound.listen(1).unwrap();
        let readable = || {
            let ready = bound.ready().unwrap();
            let fd = ready.as_fd();
            let interest = Interest {
                fd,
                read: true,
                write: false,
            };
            fd_events::poll(&[interest], Some(Duration::ZERO)).unwrap()[0].read
        };
        assert_eq!(bound.accept(false, None).err(), Some(-EAGAIN));
        let short = Some(Duration::from_millis(5));
        assert_eq!(bound.accept(true, short).err(), Some(-EAGAIN));
        let arrive = || Arrival::Unix(Endpoint::pair().unwrap().into_iter().next().unwrap());
        let found = listening(&name).unwrap();
        assert!(!readable());
        assert!(found.offer(arrive()) && found.offer(arrive()));
        assert!(!found.offer(arrive()), "one more than asked, as on Linux");
        assert!(readable() && bound.accept(true, None).is_ok());
        assert!(readable() && bound.accept(true, None).is_ok());
        assert!(!readable());

        let waiter = Arc::clone(&bound);
        let waiter = std::thread::spawn(move || waiter.accept(true, None).err());
        bound.close();
        assert_eq!(waiter.join().unwrap(), Some(-EINVAL));
        assert!(!found.offer(arrive()) && listening(&name).is_none());
    }
}
