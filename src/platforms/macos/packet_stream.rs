//! Packets over a connected Unix stream. Darwin has no `SOCK_SEQPACKET` for
//! Unix sockets, and its datagram pair does not report the end of the other
//! side to `kevent`. Both ends are Aether code, which frames each packet with
//! its length.
use super::{fd_events, unix_stream::Connected};
use std::{
    fs::File,
    io,
    os::{
        fd::{AsFd, BorrowedFd},
        unix::net::UnixStream,
    },
    sync::{
        Arc, Mutex,
        atomic::{AtomicI32, AtomicU8, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

const HEADER: usize = 4;
pub(crate) const MAX_PACKET: usize = 4096;
/// How long a packet may wait for room once part of it was delivered.
const PARTIAL_SEND: Duration = Duration::from_secs(2);

/// One received packet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Packet {
    /// What the buffer got.
    pub(crate) count: usize,
    /// How long the packet was. What did not fit the buffer is lost.
    pub(crate) size: usize,
}

// The first rights transfer permanently excludes exporting either end.
// Conversely, an exported pair must never become an SCM_RIGHTS side channel.
const PRIVATE: u8 = 0;
const WITH_RIGHTS: u8 = 1;
const EXPORTED: u8 = 2;

pub(crate) struct PacketStream {
    stream: Connected,
    // A packet goes out, and comes in, whole.
    sending: Mutex<()>,
    /// The turn of the reader and the frame that it reuses. Empty until the
    /// first receive, so an end that only sends keeps no buffer.
    receiving: Mutex<Vec<u8>>,
    send_buffer: AtomicI32,
    receive_buffer: AtomicI32,
    pair: Option<Arc<AtomicU8>>,
}

impl PacketStream {
    pub(crate) fn new(stream: UnixStream) -> io::Result<Self> {
        Ok(Self {
            stream: Connected::new(stream)?,
            sending: Mutex::new(()),
            receiving: Mutex::new(Vec::new()),
            send_buffer: AtomicI32::new(212_992),
            receive_buffer: AtomicI32::new(212_992),
            pair: None,
        })
    }

    pub(crate) fn pair() -> io::Result<[Self; 2]> {
        let (left, right) = UnixStream::pair()?;
        let mut pair = [Self::new(left)?, Self::new(right)?];
        let state = Arc::new(AtomicU8::new(PRIVATE));
        for socket in &mut pair {
            socket
                .stream
                .set_send_low_water((HEADER + MAX_PACKET) as i32)?;
            socket.pair = Some(state.clone());
        }
        Ok(pair)
    }

    /// The peer belongs to the same guest descriptor table, with no
    /// independently admitted process on the other end.
    pub(crate) fn local(&self) -> bool {
        self.pair
            .as_ref()
            .is_some_and(|state| state.load(Relaxed) != EXPORTED)
    }

    pub(crate) fn export_channel(&self) -> io::Result<File> {
        let state = self.pair.as_ref().ok_or(io::ErrorKind::PermissionDenied)?;
        let fd = self.as_fd().try_clone_to_owned()?;
        // Only this atomic state is shared, with no dependent data to publish.
        state
            .compare_exchange(PRIVATE, EXPORTED, Relaxed, Relaxed)
            .map_err(|_| io::ErrorKind::PermissionDenied)?;
        Ok(fd.into())
    }

    pub(crate) fn shutdown(&self, direction: std::net::Shutdown) -> io::Result<()> {
        self.stream.shutdown(direction)
    }

    pub(crate) fn buffer(&self, send: bool) -> i32 {
        self.buffer_setting(send).load(Relaxed)
    }

    pub(crate) fn set_buffer(&self, send: bool, requested: i32) -> io::Result<()> {
        // Android's Unix sockets report the doubled Linux accounting value.
        let capacity =
            requested
                .clamp(0, 212_992)
                .saturating_mul(2)
                .max(if send { 2048 } else { 256 });
        // Linux exposes SO_RCVBUF but uses SO_SNDBUF to bound Unix traffic.
        if send {
            let _turn = self.sending.lock().unwrap_or_else(|e| e.into_inner());
            self.stream
                .set_buffer(true, capacity.max((HEADER + MAX_PACKET) as i32))?;
            self.send_buffer.store(capacity, Relaxed);
        } else {
            self.receive_buffer.store(capacity, Relaxed);
        }
        Ok(())
    }

    fn buffer_setting(&self, send: bool) -> &AtomicI32 {
        if send {
            &self.send_buffer
        } else {
            &self.receive_buffer
        }
    }

    pub(crate) fn send(&self, packet: &[u8]) -> io::Result<usize> {
        self.send_files(packet, &[])
    }

    pub(crate) fn send_files(&self, packet: &[u8], files: &[BorrowedFd<'_>]) -> io::Result<usize> {
        self.send_record(packet, files, self.pair.is_some())
    }

    /// A producer holding a revocable display grant must never wait for
    /// space after a partial write. Fail closed instead of splitting records
    /// with another holder of the sender descriptor.
    pub(crate) fn try_send_record(&self, packet: &[u8]) -> io::Result<usize> {
        self.send_record(packet, &[], true)
    }

    fn send_record(
        &self,
        packet: &[u8],
        files: &[BorrowedFd<'_>],
        atomic: bool,
    ) -> io::Result<usize> {
        if packet.len() > MAX_PACKET {
            return Err(io::Error::from_raw_os_error(libc::EMSGSIZE));
        }
        if !files.is_empty() {
            let state = self.pair.as_ref().ok_or(io::ErrorKind::PermissionDenied)?;
            if state.compare_exchange(PRIVATE, WITH_RIGHTS, Relaxed, Relaxed) == Err(EXPORTED) {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
        }
        // Keep common frames (including a 216-byte vsync) in one small
        // slice without reserving MAX_PACKET on a guest thread's stack.
        let header = (packet.len() as u32).to_le_bytes();
        let len = HEADER + packet.len();
        let mut small = [0u8; 256];
        let mut large;
        let frame = if len <= small.len() {
            small[..HEADER].copy_from_slice(&header);
            small[HEADER..len].copy_from_slice(packet);
            &small[..len]
        } else {
            large = Vec::with_capacity(len);
            large.extend_from_slice(&header);
            large.extend_from_slice(packet);
            &large[..]
        };
        let _turn = self.sending.lock().unwrap_or_else(|e| e.into_inner());
        // Until the first byte leaves, the packet can still be refused.
        let mut sent = self.stream.send_files(frame, files)?;
        if sent == frame.len() {
            return Ok(packet.len());
        }
        if sent == 0 {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        // After a prefix, no new record may follow a failed suffix. Keep
        // the original transport error even if shutdown itself fails.
        let abort = |error| {
            let _ = self.stream.shutdown(std::net::Shutdown::Both);
            Err(error)
        };
        if atomic {
            // Never wait in a nonblocking guest send or expose an incomplete
            // record if the host violated the configured send low-water mark.
            return abort(io::ErrorKind::BrokenPipe.into());
        }
        let deadline = Instant::now() + PARTIAL_SEND;
        while sent < frame.len() {
            match self.stream.send(&frame[sent..]) {
                Ok(0) => return abort(io::ErrorKind::BrokenPipe.into()),
                Ok(count) => sent += count,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        // The rest can no longer be told from a new packet.
                        self.stream.shutdown(std::net::Shutdown::Both)?;
                        return Err(io::ErrorKind::BrokenPipe.into());
                    }
                    if let Err(error) = fd_events::poll_one(
                        fd_events::Interest {
                            fd: self.as_fd(),
                            read: false,
                            write: true,
                        },
                        Some(left),
                    ) {
                        return abort(error);
                    }
                }
                Err(error) => return abort(error),
            }
        }
        Ok(packet.len())
    }

    /// Take one packet, or `None` once the other side is gone. What does not
    /// fit the buffer is lost, as in a Linux packet socket.
    pub(crate) fn receive(&self, buffer: &mut [u8], peek: bool) -> io::Result<Option<Packet>> {
        self.receive_record(buffer, peek, false)
            .map(|record| record.map(|(packet, _, _)| packet))
    }

    pub(crate) fn receive_record(
        &self,
        buffer: &mut [u8],
        peek: bool,
        rights: bool,
    ) -> io::Result<Option<(Packet, Vec<File>, bool)>> {
        let mut frame = self.receiving.lock().unwrap_or_else(|e| e.into_inner());
        // Nothing after `seen` belongs to this packet: an earlier one may have
        // left bytes there.
        frame.resize(HEADER + MAX_PACKET, 0);
        let seen = self.stream.receive(&mut frame, true, false)?.count;
        if seen == 0 {
            return Ok(None);
        }
        if seen < HEADER {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let size = u32::from_le_bytes(frame[..HEADER].try_into().expect("header")) as usize;
        if size > MAX_PACKET {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if seen < HEADER + size {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let (files, truncated) = if !peek {
            let taken =
                self.stream
                    .receive(&mut frame[..HEADER + size], false, rights && self.local())?;
            if taken.count != HEADER + size {
                return Err(io::ErrorKind::InvalidData.into());
            }
            (taken.files, taken.control_truncated)
        } else {
            (Vec::new(), false)
        };
        let count = size.min(buffer.len());
        buffer[..count].copy_from_slice(&frame[HEADER..HEADER + count]);
        Ok(Some((Packet { count, size }, files, truncated)))
    }
}

impl AsFd for PacketStream {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.stream.as_fd()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> (PacketStream, PacketStream) {
        let (left, right) = UnixStream::pair().unwrap();
        (
            PacketStream::new(left).unwrap(),
            PacketStream::new(right).unwrap(),
        )
    }

    fn packet(count: usize, size: usize) -> Option<Packet> {
        Some(Packet { count, size })
    }

    // Dropping the peer does not guarantee that a nonblocking read already
    // observes EOF. Wait for readiness, then still require an actual EOF.
    fn assert_peer_closed(stream: &PacketStream) {
        let interest = fd_events::Interest {
            fd: stream.as_fd(),
            read: true,
            write: false,
        };
        fd_events::poll(&[interest], Some(Duration::from_secs(2))).unwrap();
        assert_eq!(stream.receive(&mut [0; 4], false).unwrap(), None);
    }

    #[test]
    fn channel_export_excludes_file_rights_on_both_ends() {
        use std::os::fd::OwnedFd;
        let [server, client] = PacketStream::pair().unwrap();
        let exported = client.export_channel().unwrap();
        assert!(!server.local() && !client.local());
        assert!(server.export_channel().is_err());
        assert!(client.export_channel().is_err());
        let file = File::open("/dev/null").unwrap();
        assert!(server.send_files(b"x", &[file.as_fd()]).is_err());
        drop(client);
        let endpoint = PacketStream::new(OwnedFd::from(exported).into()).unwrap();
        let mut data = [0; 4];
        server.send(b"test").unwrap();
        assert_eq!(endpoint.receive(&mut data, false).unwrap(), packet(4, 4));
        assert_eq!(&data, b"test");
        endpoint.send(b"ack").unwrap();
        assert_eq!(server.receive(&mut data, false).unwrap(), packet(3, 3));
        assert_eq!(&data[..3], b"ack");
        drop(endpoint);
        assert_peer_closed(&server);

        let [a, b] = PacketStream::pair().unwrap();
        a.send_files(b"x", &[file.as_fd()]).unwrap();
        assert!(b.export_channel().is_err());
        assert!(a.export_channel().is_err());
    }

    #[test]
    fn packets_keep_their_boundaries() {
        let (left, right) = pair();
        let mut buffer = [0; 8];
        let empty = right.receive(&mut buffer, false).unwrap_err();
        assert_eq!(empty.kind(), io::ErrorKind::WouldBlock);
        left.send(b"one").unwrap();
        left.send(b"longer than the buffer").unwrap();
        left.send(b"two").unwrap();
        assert_eq!(right.receive(&mut buffer, true).unwrap(), packet(3, 3));
        assert_eq!(right.receive(&mut buffer, false).unwrap(), packet(3, 3));
        assert_eq!(&buffer[..3], b"one");
        assert_eq!(right.receive(&mut buffer, false).unwrap(), packet(8, 22));
        assert_eq!(&buffer, b"longer t");
        assert_eq!(right.receive(&mut buffer, false).unwrap(), packet(3, 3));
        assert_eq!(&buffer[..3], b"two");
    }

    #[test]
    fn packets_outlive_their_sender() {
        let (left, right) = pair();
        left.send(b"last").unwrap();
        drop(left);
        let mut buffer = [0; 8];
        assert_eq!(right.receive(&mut buffer, false).unwrap(), packet(4, 4));
        assert_peer_closed(&right);
        let error = right.send(b"late").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
    }

    #[test]
    fn a_full_socket_keeps_packets_whole() {
        const PACKETS: usize = 2000;
        let (left, right) = pair();
        let sender = std::thread::spawn(move || {
            let mut refused = 0;
            for index in 0..PACKETS {
                // Sizes that leave the socket full in the middle of a frame.
                let packet = vec![index as u8; 1 + index % 211];
                while let Err(error) = left.send(&packet) {
                    assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
                    refused += 1;
                    std::thread::yield_now();
                }
            }
            refused
        });
        // Let the socket fill before reading from it.
        std::thread::sleep(Duration::from_millis(50));
        let mut buffer = [0; 256];
        for index in 0..PACKETS {
            let count = loop {
                match right.receive(&mut buffer, false) {
                    Ok(packet) => break packet.unwrap().count,
                    Err(error) => assert_eq!(error.kind(), io::ErrorKind::WouldBlock),
                }
                std::thread::yield_now();
            };
            assert_eq!(count, 1 + index % 211);
            assert!(buffer[..count].iter().all(|byte| *byte == index as u8));
        }
        assert!(sender.join().unwrap() > 0);
    }

    #[test]
    fn local_pair_rejects_whole_records_under_backpressure() {
        let [sender, receiver] = PacketStream::pair().unwrap();
        let bytes = [0x5a; 1024];
        let mut queued = 0;
        loop {
            match sender.send(&bytes) {
                Ok(count) => {
                    assert_eq!(count, bytes.len());
                    queued += 1;
                    assert!(queued < 4096, "the host did not bound its socket buffer");
                }
                Err(error) => {
                    assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
                    break;
                }
            }
        }
        assert_ne!(queued, 0);
        let mut output = [0; 1024];
        for _ in 0..queued {
            assert_eq!(
                receiver.receive(&mut output, false).unwrap(),
                packet(1024, 1024)
            );
            assert_eq!(output, bytes);
        }
        assert_eq!(
            receiver.receive(&mut output, false).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        assert_eq!(sender.send(b"after drain").unwrap(), 11);
        assert_eq!(
            receiver.receive(&mut output, false).unwrap(),
            packet(11, 11)
        );
    }
}
