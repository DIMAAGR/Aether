//! Keeps a socket open while a message carries it to another process.
//!
//! Darwin can end a socket whose only reference is a message on its way. A copy
//! here prevents that. A receipt, the write end of a pipe, travels with the
//! socket. The receiver closes it, or the kernel does when the message is lost,
//! and the copy goes with it.
use std::{
    collections::HashMap,
    fs::File,
    io,
    os::fd::{AsFd, BorrowedFd, OwnedFd},
    os::unix::fs::FileTypeExt,
    sync::{Mutex, OnceLock, PoisonError},
};

use super::fd_events::{self, ReadQueue};

struct Kept {
    /// Ends when nobody holds the receipt.
    _delivered: OwnedFd,
    _socket: OwnedFd,
}

struct Keeper {
    queue: ReadQueue,
    kept: Mutex<(usize, HashMap<usize, Kept>)>,
}

/// Both sides of a marked transfer already own the file. A temporary dup
/// here would reject a valid receipt when recvmsg used the last free slot.
/// Only keep() needs independent ownership until the receipt is closed.
pub(super) fn is_socket(file: &File) -> io::Result<bool> {
    Ok(file.metadata()?.file_type().is_socket())
}

pub(super) fn is_receipt(file: &File) -> io::Result<bool> {
    Ok(file.metadata()?.file_type().is_fifo())
}

fn keeper() -> io::Result<&'static Keeper> {
    static KEEPER: OnceLock<Result<Keeper, i32>> = OnceLock::new();
    static STARTED: OnceLock<bool> = OnceLock::new();
    let keeper = KEEPER
        .get_or_init(|| {
            Ok(Keeper {
                queue: ReadQueue::new().map_err(|e| e.raw_os_error().unwrap_or(libc::EIO))?,
                kept: Mutex::default(),
            })
        })
        .as_ref()
        .map_err(|&errno| io::Error::from_raw_os_error(errno))?;
    let started = *STARTED.get_or_init(|| {
        std::thread::Builder::new()
            .name("in-transit".into())
            .stack_size(64 * 1024)
            .spawn(|| keeper.release_delivered())
            .is_ok()
    });
    started
        .then_some(keeper)
        .ok_or_else(|| io::ErrorKind::OutOfMemory.into())
}

impl Keeper {
    fn release_delivered(&self) {
        loop {
            match self.queue.wait(16, None) {
                Ok(events) => {
                    let done: Vec<_> = {
                        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
                        (events.iter())
                            .filter_map(|event| kept.1.remove(&event.token))
                            .collect()
                    };
                    drop(done);
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => {
                    // The copies stay, so no connection is lost.
                    eprintln!("in-transit: the wait ended: {error}");
                    return;
                }
            }
        }
    }
}

/// Keep a copy of the socket and return the receipt that goes with it. Dropping
/// every receipt, also after a send that failed, drops the copy.
pub(super) fn keep(socket: BorrowedFd<'_>) -> io::Result<OwnedFd> {
    let keeper = keeper()?;
    let [delivered, receipt] = fd_events::pipe(false).map_err(io::Error::from)?;
    let copy = socket.try_clone_to_owned()?;
    let mut kept = keeper.kept.lock().unwrap_or_else(PoisonError::into_inner);
    kept.0 = kept.0.wrapping_add(1);
    let token = kept.0;
    keeper.queue.change(delivered.as_fd(), Some(token))?;
    let entry = Kept {
        _delivered: delivered,
        _socket: copy,
    };
    kept.1.insert(token, entry);
    Ok(receipt)
}

#[cfg(test)]
mod tests {
    use super::super::unix_rights::{receive_marked_descriptor, send_marked_file};
    use super::*;
    use std::{
        io::{Read, Write},
        os::unix::net::UnixStream,
        sync::atomic::{AtomicBool, Ordering::Relaxed},
        time::Duration,
    };

    #[test]
    fn a_socket_arrives_open_after_its_sender_closed_it() {
        let stop = AtomicBool::new(false);
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    while !stop.load(Relaxed) {
                        drop(UnixStream::pair());
                    }
                });
            }
            let (sender, receiver) = UnixStream::pair().unwrap();
            let mut cut = 0;
            for _ in 0..10_000 {
                let (_peer, sent) = UnixStream::pair().unwrap();
                send_marked_file(sender.as_fd(), &File::from(OwnedFd::from(sent))).unwrap();
                let got = receive_marked_descriptor(receiver.as_fd()).unwrap();
                let got = UnixStream::from(OwnedFd::from(got));
                got.set_nonblocking(true).unwrap();
                cut += usize::from((&got).read(&mut [0]).is_ok());
            }
            stop.store(true, Relaxed);
            assert_eq!(cut, 0);
        });
    }

    /// The peer sees the end only when no copy is left.
    fn ends(mut peer: UnixStream) {
        assert_eq!(peer.read(&mut [0]).unwrap(), 0);
    }

    #[test]
    fn the_copy_goes_after_delivery_and_after_a_loss() {
        let (sender, receiver) = UnixStream::pair().unwrap();
        let send = || {
            let (peer, sent) = UnixStream::pair().unwrap();
            // Darwin refuses this once the other end is gone.
            peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let sent = File::from(OwnedFd::from(sent));
            (peer, send_marked_file(sender.as_fd(), &sent))
        };
        let (mut peer, sent) = send();
        sent.unwrap();
        peer.set_nonblocking(true).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        let early = peer.read(&mut [0]).unwrap_err();
        assert_eq!(early.kind(), io::ErrorKind::WouldBlock);
        peer.set_nonblocking(false).unwrap();
        let mut got = receive_marked_descriptor(receiver.as_fd()).unwrap();
        got.write_all(&[7]).unwrap();
        let mut byte = [0];
        peer.read_exact(&mut byte).unwrap();
        assert_eq!(byte, [7]);
        drop(got);
        ends(peer);
        // Sent and never read.
        let (peer, sent) = send();
        sent.unwrap();
        drop(receiver);
        ends(peer);
        // Refused.
        let (peer, sent) = send();
        assert!(sent.is_err());
        ends(peer);
    }

    #[test]
    fn only_a_receipt_may_come_with_a_socket() {
        let (sender, receiver) = UnixStream::pair().unwrap();
        let (_peer, socket) = UnixStream::pair().unwrap();
        let file = File::open("/dev/null").unwrap();
        for second in [socket.as_fd(), file.as_fd()] {
            let sent =
                super::super::unix_rights::send(sender.as_fd(), &[1], &[socket.as_fd(), second]);
            assert_eq!(sent.unwrap(), 1);
            assert!(receive_marked_descriptor(receiver.as_fd()).is_err());
        }
        // A file has no receipt.
        let receipt = keep(socket.as_fd()).unwrap();
        let sent =
            super::super::unix_rights::send(sender.as_fd(), &[1], &[file.as_fd(), receipt.as_fd()]);
        assert_eq!(sent.unwrap(), 1);
        assert!(receive_marked_descriptor(receiver.as_fd()).is_err());
    }

    #[test]
    #[ignore = "measures the cost of a receipt"]
    fn cost_of_a_receipt() {
        let (sender, receiver) = UnixStream::pair().unwrap();
        let (_peer, socket) = UnixStream::pair().unwrap();
        let socket = File::from(OwnedFd::from(socket));
        for round in 0..5 {
            for receipt in [false, true] {
                let start = std::time::Instant::now();
                for _ in 0..20_000 {
                    if receipt {
                        send_marked_file(sender.as_fd(), &socket).unwrap();
                    } else {
                        super::super::unix_rights::send(sender.as_fd(), &[1], &[socket.as_fd()])
                            .unwrap();
                    }
                    receive_marked_descriptor(receiver.as_fd()).unwrap();
                }
                let each = start.elapsed().as_nanos() / 20_000;
                eprintln!("round {round} receipt {receipt}: {each} ns");
            }
        }
    }
}
