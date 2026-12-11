//! Packets over a connected Unix stream. Darwin has no `SOCK_SEQPACKET` for
//! Unix sockets, and its datagram pair does not report the end of the other
//! side to `kevent`. Both ends are Aether code, which frames each packet with
//! its length.
use super::{fd_events, unix_stream::Connected};
use std::{
    io,
    os::{
        fd::{AsFd, BorrowedFd},
        unix::net::UnixStream,
    },
    sync::Mutex,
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

pub(crate) struct PacketStream {
    stream: Connected,
    // A packet goes out, and comes in, whole.
    sending: Mutex<()>,
    receiving: Mutex<()>,
}

impl PacketStream {
    pub(crate) fn new(stream: UnixStream) -> io::Result<Self> {
        Ok(Self {
            stream: Connected::new(stream)?,
            sending: Mutex::new(()),
            receiving: Mutex::new(()),
        })
    }

    pub(crate) fn send(&self, packet: &[u8]) -> io::Result<usize> {
        if packet.len() > MAX_PACKET {
            return Err(io::Error::from_raw_os_error(libc::EMSGSIZE));
        }
        let mut frame = Vec::with_capacity(HEADER + packet.len());
        frame.extend_from_slice(&(packet.len() as u32).to_le_bytes());
        frame.extend_from_slice(packet);
        let _turn = self.sending.lock().unwrap_or_else(|e| e.into_inner());
        // Until the first byte leaves, the packet can still be refused.
        let mut sent = self.stream.send(&frame)?;
        let deadline = Instant::now() + PARTIAL_SEND;
        while sent < frame.len() {
            match self.stream.send(&frame[sent..]) {
                Ok(count) => sent += count,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        // The rest can no longer be told from a new packet.
                        self.stream.shutdown(std::net::Shutdown::Both)?;
                        return Err(io::ErrorKind::BrokenPipe.into());
                    }
                    fd_events::poll(
                        &[fd_events::Interest {
                            fd: self.as_fd(),
                            read: false,
                            write: true,
                        }],
                        Some(left),
                    )?;
                }
                Err(error) => return Err(error),
            }
        }
        Ok(packet.len())
    }

    /// Take one packet, or `None` once the other side is gone. What does not
    /// fit the buffer is lost, as in a Linux packet socket.
    pub(crate) fn receive(&self, buffer: &mut [u8], peek: bool) -> io::Result<Option<Packet>> {
        let _turn = self.receiving.lock().unwrap_or_else(|e| e.into_inner());
        let mut frame = vec![0; HEADER + MAX_PACKET];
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
        if !peek {
            let taken = self
                .stream
                .receive(&mut frame[..HEADER + size], false, false)?;
            if taken.count != HEADER + size {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
        let count = size.min(buffer.len());
        buffer[..count].copy_from_slice(&frame[HEADER..HEADER + count]);
        Ok(Some(Packet { count, size }))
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
        assert_eq!(right.receive(&mut buffer, false).unwrap(), None);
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
}
