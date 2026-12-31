//! Parcels, referências e filas de entrega do domínio Binder experimental.

use crate::core::constants::android::binder::{OBJECT_SIZE, TYPE_BINDER, TYPE_HANDLE};
use crate::core::constants::android::memory::SHM_ALIGNMENT;
use crate::core::constants::units::KIB;

mod codec;
mod inbox;
mod lifetime;
mod rights;

pub(crate) use codec::valid_transaction_flags;
#[cfg(test)]
use codec::write_body;
pub(super) use codec::{
    encode_offsets, encode_parcel, payload_len, read_offsets, read_parcel, read_payload,
    with_layout, write_parts,
};
pub(super) use lifetime::wipe;

use super::{
    ContextNode, FixturePrincipal,
    node_refs::{NodeHold, NodeRefs, STRONG, WEAK},
};
use crate::platforms::{
    fd_events::{read_marker, write_marker},
    unix_rights,
};
use std::{
    collections::{BTreeMap, VecDeque},
    fs::File,
    io::{self, Read, Write},
    os::fd::{AsFd, OwnedFd},
    os::unix::net::UnixStream,
    sync::{
        Arc, Condvar, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

pub(crate) const MAX_PARCEL: usize = 256 * KIB as usize;
const _: () = assert!(MAX_PARCEL <= ASYNC_SPACE);
pub(crate) const MAX_OFFSETS: usize = 64;
// binder_alloc.c gives one-way calls half of the buffer a process maps, and
// ProcessState r1 maps 1 MiB less two pages of 16 KiB. The numbers bound our own work
// and descriptors, which the kernel charges elsewhere.
const ASYNC_SPACE: usize = super::RECEIVER_BYTES / 2;
const MAX_ASYNC: usize = 256;
const MAX_ASYNC_FILES: usize = 8;
pub(super) use crate::core::constants::android::binder::FLAT_BINDER_FLAG_ACCEPTS_FDS;
pub(crate) use crate::core::constants::android::binder::TYPE_FD;
/// Of one process. Android sets no limit here: its framework collects the ones
/// nobody uses after each 1000 it creates, so a process may hold more than that.
const MAX_OBJECTS: usize = 4096;

pub(crate) const CLEAR_BUF: u32 = 0x20;

#[derive(Clone, Copy)]
pub(crate) enum SharedRegion {
    Graphics(u64),
    Drawing(u64, u32),
    Fonts(u64),
    Settings([u8; 36]),
    Profile(u32),
}

impl SharedRegion {
    /// Both the host sender and the wire receiver require a bounded,
    /// read-only view covering precisely the rounded font map.
    pub(crate) fn fonts(memory: &File, length: u64) -> io::Result<Self> {
        if !(1..=1 << 30).contains(&length)
            || !crate::platforms::memory::file::readonly_shm(
                memory,
                length.next_multiple_of(SHM_ALIGNMENT),
            )?
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self::Fonts(length))
    }
}

pub(crate) struct Parcel {
    pub(crate) clear: bool,
    pub bytes: Vec<u8>,
    pub offsets: Vec<u64>,
    pub(super) references: Vec<BufferReference>,
    pub file: Option<Arc<File>>,
    pub(crate) region: Option<SharedRegion>,
    // Companion read description retained by the runtime, never installed
    // into the producer's descriptor table.
    pub(crate) graphics_reader: Option<File>,
    // Private lifetime witness. Never flattened into an Android parcel.
    pub(crate) graphics_credit: Option<Arc<File>>,
    pub(crate) input_channel: bool,
    /// A file of the host that the user chose, with the access of its open.
    pub(crate) document: bool,
    /// The guest opened that document for writing alone. The host opens it for
    /// reading too, because macOS denies fstat to a confined process that
    /// holds a write-only descriptor.
    pub(crate) write_only: bool,
    /// A file of the app itself, open for reading alone, which its provider
    /// returned. Only the authority of that app may receive it.
    pub(crate) provided: bool,
    /// The end of the app of a socket through which the authority writes a
    /// file that the app must not hold.
    pub(crate) bridge: bool,
    /// An open file or pipe that one app gives to another, or to another
    /// process of its own, with the access of its open.
    pub(crate) shared: bool,
    /// Bitmaps of the sender were left out. Only a facade, which does not
    /// look at pixels, may receive the rest of the request.
    pub(crate) withheld: bool,
    // Only the typed SurfaceFlinger stealReceiveChannel reply may hold a BitTube.
    pub(crate) tube: Option<[File; 2]>,
}

pub(super) struct Object {
    pub owner: Weak<Endpoint>,
    pub node: ContextNode,
    pub(super) refs: Mutex<NodeRefs>,
    death: Mutex<ObjectDeath>,
}

#[derive(Default)]
struct ObjectDeath {
    dead: bool,
    subscriptions: Vec<Weak<DeathSubscription>>,
}

#[derive(Clone, Copy)]
enum DeathState {
    Watching,
    Delivered { clearing: bool },
    Acknowledged,
    Cleared,
}

struct DeathSubscription {
    subscriber: Weak<Endpoint>,
    handle: u32,
    cookie: u64,
    state: Mutex<DeathState>,
}

#[derive(Default)]
struct Objects {
    exported: BTreeMap<u64, Arc<Object>>,
    imported: BTreeMap<u32, Reference>,
    /// The handle of each imported object, by its address. The reference
    /// owns the object, so an address here never names another one.
    handles: BTreeMap<usize, u32>,
    last_handle: u32,
    subscriptions: BTreeMap<u64, Arc<DeathSubscription>>,
}

pub(super) enum BufferReference {
    Imported(Weak<Endpoint>, u32),
    Local { _hold: NodeHold },
}

struct Reference {
    _weak_hold: NodeHold,
    strong_hold: Option<NodeHold>,
    object: Arc<Object>,
    parcels: u32,
    strong: u32,
    weak: u32,
}

#[derive(Clone)]
pub(super) struct Caller {
    pub endpoint: Arc<Endpoint>,
    pub tid: i64,
    pub transaction: Weak<()>,
    pub profile_request: bool,
    pub settings_read: bool,
    pub window_add: bool,
    pub provider_file: bool,
    pub allocate_graphics: bool,
    // A Service Manager lookup observed by the on-demand count (AET-169).
    pub lookup: Option<String>,
    // A reference capture id (AET-169 G5), written again with the reply.
    pub capture: Option<u64>,
}

pub(super) struct Incoming {
    pub code: u32,
    pub flags: u32,
    pub parcel: Parcel,
    pub target: ContextNode,
    pub reply: Caller,
    pub return_to: Option<Weak<()>>,
    // When the call entered the target's inbox. Only a late pickup is reported.
    pub queued: std::time::Instant,
}

pub(super) enum Message {
    NodeWork(Arc<Object>, Option<i64>),
    Call(Incoming),
    Reply {
        sender: Arc<Endpoint>,
        destination: Weak<()>,
        flags: u32,
        parcel: Parcel,
    },
    Dead(Arc<Endpoint>, Weak<()>),
    Death(u64),
    DeathCleared(u64),
}

struct Inbox {
    // One read end shared by the current cohort. Dropping the sole writer
    // signals EOF to every reader, even if it has not started waiting yet.
    wake: Option<(Arc<File>, OwnedFd)>,
    alive: bool,
    messages: VecDeque<Message>,
}

pub(super) struct Endpoint {
    pub pid: u32,
    pub principal: FixturePrincipal,
    inbox: Mutex<Inbox>,
    changed: Condvar,
    notification: Option<[OwnedFd; 2]>,
    looper: AtomicBool,
    objects: Mutex<Objects>,
}

// Keep the test entry at its original module depth.
impl Endpoint {
    #[cfg(test)]
    fn take(&self, wait: bool, eligible: impl Fn(&Message) -> bool) -> io::Result<Option<Message>> {
        self.receive(wait, None, eligible)
    }
}

pub(crate) const ONE_WAY: u32 = 0x01;
pub(crate) const STATUS_CODE: u32 = 0x08;
/// `android::FAILED_TRANSACTION`, for the client of a call or reply that failed.
pub(crate) const FAILED_TRANSACTION: i32 = i32::MIN + 2;
pub(crate) const ACCEPT_FDS: u32 = 0x10;

pub(crate) struct ReceivedParcel {
    pub binder: u64,
    pub cookie: u64,
    pub code: u32,
    pub flags: u32,
    pub pid: u32,
    pub uid: u32,
    pub reply: bool,
    pub parcel: Parcel,
    pub security_context: Vec<u8>,
}

pub(crate) enum Delivery {
    Wait(File),
    Node {
        binder: u64,
        cookie: u64,
        acquire: u8,
        release: u8,
    },
    Parcel(ReceivedParcel),
    DeadReply,
    Death(u64),
    DeathCleared(u64),
}

#[cfg(test)]
pub(super) fn write_payload(stream: impl Write, bytes: &[u8]) -> io::Result<()> {
    write_body(stream, bytes, payload_len(bytes)?)
}

#[cfg(test)]
pub(super) fn write_parcel(stream: impl Write, parcel: &Parcel) -> io::Result<()> {
    encode_parcel(parcel, |_| stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_withheld_bitmap_leaves_no_object_behind() {
        let object =
            |kind: u32, value: u32| [kind, 0, value, 0, 0, 0].map(u32::to_le_bytes).concat();
        let mut parcel = Parcel::new(
            [
                object(TYPE_BINDER, 7),
                object(TYPE_FD, 4),
                object(TYPE_FD, 5),
                object(TYPE_FD, 4),
            ]
            .concat(),
            vec![0, 24, 48, 72],
        );
        parcel.withhold(|fd| fd == 9);
        assert!(!parcel.withheld && parcel.offsets.len() == 4);
        parcel.withhold(|fd| fd == 4);
        assert!(parcel.withheld);
        assert_eq!(parcel.offsets, [0, 48]);
        assert_eq!(parcel.bytes[24..48], [0; 24]);
        assert_eq!(parcel.bytes[72..], [0; 24]);
        assert_eq!(parcel.bytes[48..72], object(TYPE_FD, 5));
        // Another descriptor cannot travel under the marker.
        let (writer, reader) = UnixStream::pair().unwrap();
        write_parcel(&writer, &parcel).unwrap();
        assert!(read_parcel(&reader, 0).is_err());
        parcel.withhold(|_| true);
        let (writer, reader) = UnixStream::pair().unwrap();
        write_parcel(&writer, &parcel).unwrap();
        let received = read_parcel(&reader, 0).unwrap();
        assert!(received.withheld && received.offsets == [0]);
    }

    #[test]
    fn cancelled_readers_reuse_one_pipe_until_wake_or_close() {
        let endpoint = Endpoint::new(7, FixturePrincipal::Health, None);
        let subscribe = || {
            let mut reader = None;
            assert!(
                endpoint
                    .receive(true, Some(&mut reader), |_| true)
                    .unwrap()
                    .is_none()
            );
            reader.unwrap()
        };
        let initial = subscribe();
        let retained = Arc::downgrade(&initial);
        drop(initial);
        for _ in 0..1024 {
            let reader = subscribe();
            assert!(retained.ptr_eq(&Arc::downgrade(&reader)));
        }
        assert_eq!(retained.strong_count(), 1);
        endpoint.wake_readers();
        assert!(retained.upgrade().is_none());
        let last = Arc::downgrade(&subscribe());
        assert_eq!(last.strong_count(), 1);
        endpoint.drain(true);
        assert!(last.upgrade().is_none());
        assert!(endpoint.inbox.lock().unwrap().wake.is_none());
    }

    #[test]
    fn cancelling_one_wait_preserves_the_other_and_close_rejects_reacquisition() {
        let endpoint = Endpoint::new(7, FixturePrincipal::Health, None);
        let mut first = None;
        let mut second = None;
        for waiter in [&mut first, &mut second] {
            assert!(
                endpoint
                    .receive(true, Some(waiter), |_| true)
                    .unwrap()
                    .is_none()
            );
        }
        drop(first);
        assert!(endpoint.take(false, |_| true).unwrap().is_none());
        endpoint.post(Message::Death(9)).unwrap();
        assert_eq!(second.unwrap().as_ref().read(&mut [0]).unwrap(), 0);
        assert!(matches!(
            endpoint.take(false, |_| true).unwrap(),
            Some(Message::Death(9))
        ));
        assert!(endpoint.take(false, |_| true).unwrap().is_none());
        endpoint.drain(true);
        assert!(endpoint.receive(true, Some(&mut None), |_| true).is_err());
        assert!(endpoint.post(Message::Death(10)).is_err());
    }

    #[test]
    fn queued_work_and_close_signal_all_idle_readers_without_losing_the_message() {
        let endpoint = Endpoint::new(7, FixturePrincipal::SystemServer, None);
        let wait = || {
            let mut reader = None;
            assert!(
                endpoint
                    .receive(true, Some(&mut reader), |_| false)
                    .unwrap()
                    .is_none()
            );
            reader.unwrap()
        };
        let first = wait();
        let second = wait();
        assert!(Arc::ptr_eq(&first, &second));
        endpoint.post(Message::Death(3)).unwrap();
        // Wakeup precedes read. EOF must remain observable on both copies.
        for signal in [first, second] {
            assert_eq!(signal.as_ref().read(&mut [0]).unwrap(), 0);
        }
        let third = wait();
        assert!(matches!(
            endpoint.take(false, |_| true).unwrap(),
            Some(Message::Death(3))
        ));
        endpoint.wake_readers();
        assert_eq!(third.as_ref().read(&mut [0]).unwrap(), 0);
        let fourth = wait();
        endpoint.drain(true);
        assert_eq!(fourth.as_ref().read(&mut [0]).unwrap(), 0);
        assert!(endpoint.receive(true, Some(&mut None), |_| true).is_err());
    }

    #[test]
    fn graphics_drawing_transports_only_the_read_view_and_producer() {
        use crate::platforms::memory::file;
        let (memory, reader) = file::shared_memory(16384, true).unwrap();
        let reader = reader.unwrap();
        let transfer = |fd: &File, size| {
            let mut bytes = vec![0; OBJECT_SIZE];
            bytes[..4].copy_from_slice(&TYPE_FD.to_le_bytes());
            let mut msg = Parcel::new(bytes, vec![0]);
            msg.file = Some(Arc::new(fd.try_clone().unwrap()));
            msg.region = Some(SharedRegion::Drawing(size, 987));
            let (sender, receiver) = UnixStream::pair().unwrap();
            write_parcel(&sender, &msg).unwrap();
            unix_rights::send_marked_file(sender.as_fd(), fd).unwrap();
            drop(sender);
            read_parcel(&receiver, ONE_WAY)
        };
        assert!(transfer(&memory, 3536).is_err());
        assert!(transfer(&reader, 16385).is_err());
        let delivered = transfer(&reader, 3536).unwrap();
        drop((reader, memory));
        assert!(matches!(
            delivered.region,
            Some(SharedRegion::Drawing(3536, 987))
        ));
        assert!(file::readonly_shm(delivered.file.as_deref().unwrap(), 16384).unwrap());
        assert!(delivered.graphics_reader.is_none());
    }

    /// A guest may ask for writing alone, as `openOutputStream(uri)` does.
    #[test]
    fn a_document_travels_in_every_access_mode() {
        let path = std::env::temp_dir().join(format!("document-{}", std::process::id()));
        std::fs::write(&path, b"").unwrap();
        for (write, write_only) in [(false, false), (true, true), (true, false)] {
            let file = File::options().read(true).write(write).open(&path).unwrap();
            let mut bytes = vec![0; 12 + OBJECT_SIZE];
            bytes[4] = 1;
            bytes[12..16].copy_from_slice(&TYPE_FD.to_le_bytes());
            let mut msg = Parcel::new(bytes, vec![12]);
            msg.file = Some(Arc::new(file));
            msg.document = true;
            msg.write_only = write_only;
            let (sender, receiver) = UnixStream::pair().unwrap();
            write_parcel(&sender, &msg).unwrap();
            unix_rights::send_marked_file(sender.as_fd(), msg.file.as_ref().unwrap()).unwrap();
            let delivered = read_parcel(&receiver, 0);
            assert!(delivered.is_ok_and(|p| p.document && p.write_only == write_only));
        }
        std::fs::remove_file(path).unwrap();
    }

    /// What the provider of the app opened arrives marked, and only for
    /// reading.
    #[test]
    fn a_provided_file_travels_marked_and_read_only() {
        let path = std::env::temp_dir().join(format!("provided-{}", std::process::id()));
        std::fs::write(&path, b"").unwrap();
        for (write, descriptor) in [(false, true), (true, true), (false, false)] {
            let file = File::options().read(true).write(write).open(&path).unwrap();
            let mut bytes = vec![0; 12 + OBJECT_SIZE];
            bytes[4] = 1;
            let mut offsets = Vec::new();
            if descriptor {
                bytes[12..16].copy_from_slice(&TYPE_FD.to_le_bytes());
                offsets.push(12);
            }
            let mut msg = Parcel::new(bytes, offsets);
            msg.file = Some(Arc::new(file));
            msg.provided = true;
            let (sender, receiver) = UnixStream::pair().unwrap();
            write_parcel(&sender, &msg).unwrap();
            unix_rights::send_marked_file(sender.as_fd(), msg.file.as_ref().unwrap()).unwrap();
            let delivered = read_parcel(&receiver, 0).is_ok_and(|p| p.provided && !p.document);
            assert_eq!(delivered, !write && descriptor);
        }
        std::fs::remove_file(path).unwrap();
        let mut empty = Parcel::new(vec![0; 12], Vec::new());
        empty.provided = true;
        let (sender, _receiver) = UnixStream::pair().unwrap();
        assert!(write_parcel(&sender, &empty).is_err());
    }

    #[test]
    fn profile_reply_requires_writable_page_and_successful_parcel_file_descriptor() {
        use crate::platforms::memory::file;
        let (memory, reader) = file::shared_memory(16384, true).unwrap();
        let transfer = |source: &File, pid, exception| {
            let mut bytes = vec![0; 12 + OBJECT_SIZE];
            bytes[0] = exception;
            bytes[4] = 1;
            bytes[12..16].copy_from_slice(&TYPE_FD.to_le_bytes());
            let mut msg = Parcel::new(bytes, vec![12]);
            msg.file = Some(Arc::new(source.try_clone().unwrap()));
            msg.region = Some(SharedRegion::Profile(pid));
            let (sender, receiver) = UnixStream::pair().unwrap();
            write_parcel(&sender, &msg).unwrap();
            unix_rights::send_marked_file(sender.as_fd(), source).unwrap();
            read_parcel(&receiver, 0)
        };
        assert!(transfer(&memory, 0, 0).is_err());
        assert!(transfer(&memory, 1, 1).is_err());
        assert!(transfer(&reader.unwrap(), 1, 0).is_err());
        assert!(matches!(
            transfer(&memory, 87, 0).unwrap().region,
            Some(SharedRegion::Profile(87))
        ));
    }

    #[test]
    fn graphics_region_requires_writable_private_pages_of_the_declared_size() {
        use crate::platforms::memory::file;
        let (memory, reader) = file::shared_memory(16384, true).unwrap();
        let reader = reader.unwrap();
        let transfer = |memory: File, size| {
            let mut bytes = vec![0; OBJECT_SIZE];
            bytes[..4].copy_from_slice(&TYPE_FD.to_le_bytes());
            let mut msg = Parcel::new(bytes, vec![0]);
            msg.file = Some(Arc::new(memory));
            msg.region = Some(SharedRegion::Graphics(size));
            msg.graphics_reader = Some(reader.try_clone().unwrap());
            let (sender, receiver) = UnixStream::pair().unwrap();
            write_parcel(&sender, &msg).unwrap();
            unix_rights::send_marked_file(sender.as_fd(), msg.file.as_ref().unwrap()).unwrap();
            unix_rights::send_marked_file(sender.as_fd(), &reader).unwrap();
            drop(msg);
            read_parcel(&receiver, 0)
        };
        assert!(transfer(reader.try_clone().unwrap(), 3536).is_err());
        assert!(transfer(memory.try_clone().unwrap(), 16385).is_err());
        assert!(transfer(memory.try_clone().unwrap(), 0).is_err());
        let received = transfer(memory, 3536).unwrap();
        assert!(matches!(
            received.region,
            Some(SharedRegion::Graphics(3536))
        ));
        assert!(file::writable_shm(received.file.as_deref().unwrap(), 16384).unwrap());
    }

    #[test]
    fn input_channel_requires_client_fd_and_connection_token() {
        use super::super::wire::Writer;
        use crate::platforms::packet_stream::PacketStream;
        let mut w = Writer::default();
        w.i32(0).i32(3).i32(1).parcelable(|core| {
            core.string("window (client)").i32(1).i32(0);
            core.i32(TYPE_FD as i32).i32(0).i64(7).i64(1);
            core.i32(TYPE_BINDER as i32).i32(0).i64(11).i64(9).i32(12);
        });
        let at = w.bytes.len() - 52;
        let offsets = vec![at as u64, (at + 24) as u64];
        for n in 0..w.bytes.len() {
            let truncated = Parcel::new(w.bytes[..n].to_vec(), offsets.clone());
            assert!(!truncated.window_channel().unwrap_or(false));
        }
        let mut msg = Parcel::new(w.bytes, offsets);
        assert!(msg.window_channel().unwrap());
        for offset in [0, 8, 12, 16, at - 4, at, at + 24] {
            msg.bytes[offset] ^= 1;
            assert!(!msg.window_channel().unwrap_or(false));
            msg.bytes[offset] ^= 1;
        }
        msg.offsets.pop();
        assert!(!msg.window_channel().unwrap());
        msg.offsets.push((at + 24) as u64);
        let [server, client] = PacketStream::pair().unwrap();
        msg.file = Some(Arc::new(client.export_channel().unwrap()));
        msg.input_channel = true;
        let (sender, receiver) = UnixStream::pair().unwrap();
        write_parcel(&sender, &msg).unwrap();
        unix_rights::send_marked_file(sender.as_fd(), msg.file.as_ref().unwrap()).unwrap();
        let received = read_parcel(&receiver, 0).unwrap();
        assert!(received.input_channel && received.window_channel().unwrap());
        drop(msg);
        drop(client);
        assert_eq!(
            server.receive(&mut [0; 8], false).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        drop(received);
        crate::shared::testing::eventually(|| match server.receive(&mut [0; 8], false) {
            Ok(None) => true,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => false,
            other => panic!("{other:?}"),
        });
    }

    #[test]
    fn tube_requires_two_exact_socket_objects() {
        use std::os::fd::OwnedFd;
        let (a, b) = UnixStream::pair().unwrap();
        let mut msg = Parcel::bit_tube([a, b].map(|s| File::from(OwnedFd::from(s))));
        let (sender, receiver) = UnixStream::pair().unwrap();
        write_parcel(&sender, &msg).unwrap();
        for file in msg.tube.as_ref().unwrap() {
            unix_rights::send_marked_file(sender.as_fd(), file).unwrap();
        }
        let received = read_parcel(&receiver, 0).unwrap();
        assert!(received.tube.is_some());
        assert!(received.file_offset().is_err());
        for i in [0, 4, 8, 16, 32, 40, 55] {
            msg.bytes[i] ^= 1;
            assert!(msg.check_tube().is_err());
            msg.bytes[i] ^= 1;
        }
        msg.offsets.reverse();
        assert!(msg.check_tube().is_err());
    }

    #[test]
    fn payload_framing_preserves_boundaries_and_rejects_truncation() {
        let mut wire = Vec::new();
        let sizes = [0, 60 * 1024, 65_535, 65_536, 65_537, 128 * 1024, MAX_PARCEL];
        for size in sizes {
            let start = wire.len();
            write_payload(&mut wire, &vec![0xa5; size]).unwrap();
            assert_eq!(wire[start..start + 4], (size as u32).to_le_bytes());
        }
        let mut input = wire.as_slice();
        for size in sizes {
            assert_eq!(read_payload(&mut input).unwrap(), vec![0xa5; size]);
        }
        assert!(input.is_empty());
        for truncated in [&[1, 0, 0][..], &[2, 0, 0, 0, 1][..]] {
            assert_eq!(
                read_payload(truncated).unwrap_err().kind(),
                io::ErrorKind::UnexpectedEof
            );
        }
        let mut output = Vec::new();
        assert!(write_payload(&mut output, &vec![0; MAX_PARCEL + 1]).is_err());
        assert!(output.is_empty());
    }

    #[test]
    fn two_page_transport_checks_both_limits_before_writing() {
        let (sender, receiver) = UnixStream::pair().unwrap();
        for (bytes, count) in [(6332, 21), (21272, 42), (MAX_PARCEL, MAX_OFFSETS)] {
            let msg = Parcel::new(
                vec![0xa5; bytes],
                (0..count).map(|i| (i * 32) as u64).collect(),
            );
            std::thread::scope(|scope| {
                scope.spawn(|| write_parcel(&sender, &msg).unwrap());
                let received = read_parcel(&receiver, 0).unwrap();
                assert_eq!(received.bytes, msg.bytes);
                assert_eq!(received.offsets, msg.offsets);
            });
        }
        for (bytes, count) in [(MAX_PARCEL + 1, 0), (0, MAX_OFFSETS + 1)] {
            let mut buf = Vec::new();
            assert!(write_parcel(&mut buf, &Parcel::new(vec![0; bytes], vec![0; count])).is_err());
            assert!(buf.is_empty());
        }
        assert!(read_payload(&(u32::MAX.to_le_bytes())[..]).is_err());
        assert!(read_payload(&(((MAX_PARCEL + 1) as u32).to_le_bytes())[..]).is_err());
    }

    #[test]
    fn sensitive_reply_survives_both_private_hops_without_guest_flags() {
        let mut payload = Parcel::new(vec![7; 17], Vec::new());
        payload.clear = true;
        for _ in 0..2 {
            let (mut sender, receiver) = UnixStream::pair().unwrap();
            write_parcel(&mut sender, &payload).unwrap();
            payload = read_parcel(&receiver, 0).unwrap();
            assert!(payload.clear);
            assert_eq!(payload.bytes, [7; 17]);
            assert!(payload.file.is_none() && payload.offsets.is_empty());
        }
        assert!(!valid_transaction_flags(CLEAR_BUF, true));
    }

    #[test]
    fn sensitive_request_preserves_clear_flag_and_erases_transport_bytes() {
        let (mut sender, receiver) = UnixStream::pair().unwrap();
        let payload = Parcel::new(vec![0x57; 64], vec![]);
        write_parcel(&mut sender, &payload).unwrap();
        let mut copy = read_parcel(&receiver, CLEAR_BUF | ACCEPT_FDS).unwrap();
        assert!(copy.clear);
        assert_eq!(copy.bytes, payload.bytes);
        wipe(&mut copy.bytes);
        assert_eq!(copy.bytes, [0; 64]);
        assert!(valid_transaction_flags(CLEAR_BUF | ACCEPT_FDS, false));
        assert!(!valid_transaction_flags(CLEAR_BUF, true));
        assert!(!valid_transaction_flags(CLEAR_BUF | 0x8000, false));
    }

    fn parcel_with(kind: u32, address: u64, cookie: u64) -> Parcel {
        let mut bytes = vec![0; OBJECT_SIZE];
        bytes[..4].copy_from_slice(&kind.to_le_bytes());
        bytes[8..16].copy_from_slice(&address.to_le_bytes());
        bytes[16..].copy_from_slice(&cookie.to_le_bytes());
        Parcel::new(bytes, vec![0])
    }

    fn transitions(owner: &Endpoint) -> Option<(u8, u8)> {
        match owner.take(false, |_| true).unwrap()? {
            Message::NodeWork(node, _) => Some(node.take_transitions()),
            _ => panic!("unexpected Binder delivery"),
        }
    }

    #[test]
    fn app_identity_does_not_reuse_handles_callbacks_or_reply_files() {
        use std::io::Read;
        use std::os::fd::OwnedFd;
        use std::os::unix::net::UnixStream;
        let app = || Endpoint::new(7, FixturePrincipal::ActivityProbe, None);
        let first = app();
        let peer = app();
        let service = Endpoint::new(2, FixturePrincipal::SystemServer, None);
        let mut exported = parcel_with(TYPE_BINDER, 100, 200);
        exported
            .transfer(&service, 7, &first, |_| Ok(true))
            .unwrap();
        let handle = u32::from_le_bytes(exported.bytes[8..12].try_into().unwrap());
        assert!(first.object(handle).is_ok());
        assert!(peer.object(handle).is_err());
        assert!(peer.watch_death(handle, 1).is_err());

        let reply = |ticket: &Arc<()>| {
            let (sender, mut reader) = UnixStream::pair().unwrap();
            reader.set_nonblocking(true).unwrap();
            let mut parcel = Parcel::new(vec![], vec![]);
            parcel.file = Some(Arc::new(File::from(OwnedFd::from(sender))));
            let msg = Message::Reply {
                sender: service.clone(),
                destination: Arc::downgrade(ticket),
                flags: 0,
                parcel,
            };
            assert_eq!(
                reader.read(&mut [0]).unwrap_err().kind(),
                io::ErrorKind::WouldBlock
            );
            (msg, reader)
        };
        let pending = Arc::new(());
        let live = Arc::new(());
        let (cancelled, mut old_fd) = reply(&pending);
        let (delivered, mut live_fd) = reply(&live);
        let (late, mut late_fd) = reply(&pending);
        first.post(cancelled).unwrap();
        peer.post(delivered).unwrap();
        drop(pending);
        drop(first.cancel_thread(7).unwrap());
        assert_eq!(old_fd.read(&mut [0]).unwrap(), 0);
        drop(first.drain(true));
        let next = app();
        assert_eq!(
            first.post(late).unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
        assert_eq!(late_fd.read(&mut [0]).unwrap(), 0);
        assert!(next.take(false, |_| true).unwrap().is_none());
        assert!(next.object(handle).is_err());
        assert_eq!(
            live_fd.read(&mut [0]).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        let message = peer.take(false, |_| true).unwrap().unwrap();
        assert!(
            message
                .destination()
                .unwrap()
                .ptr_eq(&Arc::downgrade(&live))
        );
        drop(message);
        assert_eq!(live_fd.read(&mut [0]).unwrap(), 0);
    }

    #[test]
    fn one_way_calls_are_bounded_by_space_and_never_refuse_a_reply() {
        let client = Endpoint::new(1, FixturePrincipal::Shell, None);
        let call = |flags, bytes: usize, file: bool| {
            let mut parcel = Parcel::new(vec![0; bytes], vec![]);
            parcel.file = file.then(|| Arc::new(File::open("/dev/null").unwrap()));
            Message::Call(Incoming {
                code: 1,
                flags,
                parcel,
                target: ContextNode {
                    binder: 1,
                    cookie: 1,
                    flags: 0,
                },
                reply: Caller {
                    endpoint: client.clone(),
                    tid: 1,
                    transaction: Weak::new(),
                    profile_request: false,
                    settings_read: false,
                    window_add: false,
                    provider_file: false,
                    allocate_graphics: false,
                    lookup: None,
                    capture: None,
                },
                return_to: None,
                queued: std::time::Instant::now(),
            })
        };
        let filled = |flags, bytes, file| {
            let target = Endpoint::new(2, FixturePrincipal::SystemServer, None);
            let count = (0..2000)
                .take_while(|_| target.post(call(flags, bytes, file)).is_ok())
                .count();
            (target, count)
        };
        assert_eq!(filled(ONE_WAY, 100, false).1, MAX_ASYNC);
        assert_eq!(filled(ONE_WAY, 100, true).1, MAX_ASYNC_FILES);
        let (target, count) = filled(ONE_WAY, MAX_PARCEL, false);
        assert_eq!(count, ASYNC_SPACE / MAX_PARCEL);
        // Somebody waits for these, and the burst does not count against them.
        for _ in 0..8 {
            target.post(call(0, 0, false)).unwrap();
        }
        assert!(target.post(call(0, 0, false)).is_err());
        let live = Arc::new(());
        let reply = Message::Reply {
            sender: client.clone(),
            destination: Arc::downgrade(&live),
            flags: 0,
            parcel: Parcel::new(vec![], vec![]),
        };
        target.post(reply).unwrap();
        // Room returns when the process takes one.
        drop(target.take(false, |_| true).unwrap());
        target.post(call(ONE_WAY, MAX_PARCEL, false)).unwrap();
        assert!(target.post(call(ONE_WAY, MAX_PARCEL, false)).is_err());
    }

    #[test]
    fn abandoned_transaction_does_not_consume_a_successor_threads_reply() {
        let client = Endpoint::new(1, FixturePrincipal::Shell, None);
        let service = Endpoint::new(2, FixturePrincipal::SystemServer, None);
        let abandoned = Arc::new(());
        let next = Arc::new(());
        let reply = |ticket: &Arc<()>| Message::Reply {
            sender: service.clone(),
            destination: Arc::downgrade(ticket),
            flags: 0,
            parcel: Parcel::new(vec![], vec![]),
        };
        client.post(reply(&abandoned)).unwrap();
        let late = reply(&abandoned);
        client.post(reply(&next)).unwrap();
        drop(abandoned);
        assert_eq!(client.cancel_thread(7).unwrap().len(), 1);
        client.post(late).unwrap();
        let delivered = client.take(false, |_| true).unwrap().unwrap();
        assert!(
            delivered
                .destination()
                .unwrap()
                .ptr_eq(&Arc::downgrade(&next))
        );
        assert!(client.take(false, |_| true).unwrap().is_none());
    }

    #[test]
    fn local_return_stays_pinned_until_the_last_buffer_and_acknowledgement() {
        let owner = Endpoint::new(1, FixturePrincipal::SystemServer, None);
        let manager = Endpoint::new(2, FixturePrincipal::ServiceManager, None);
        let mut exported = parcel_with(TYPE_BINDER, 100, 200);
        exported
            .transfer(&owner, 7, &manager, |_| Ok(true))
            .unwrap();
        let handle = u32::from_le_bytes(exported.bytes[8..12].try_into().unwrap());
        assert!(owner.drain(false).is_empty());
        assert_eq!(transitions(&owner), Some((WEAK | STRONG, 0)));
        manager.change_reference(handle, 2).unwrap();
        drop(exported);

        let mut returned = parcel_with(TYPE_HANDLE, handle.into(), 0);
        returned
            .transfer(&manager, 4, &owner, |_| Ok(true))
            .unwrap();
        assert_eq!(returned.bytes, parcel_with(TYPE_BINDER, 100, 200).bytes);
        manager.change_reference(handle, 3).unwrap();
        assert!(manager.object(handle).is_err());
        assert!(manager.acknowledge(100, 200, STRONG).is_err());
        assert!(owner.acknowledge(100, 201, STRONG).is_err());
        owner.acknowledge(100, 200, WEAK).unwrap();
        assert!(owner.acknowledge(100, 200, WEAK).is_err());
        assert_eq!(transitions(&owner), None);
        drop(returned);
        assert_eq!(transitions(&owner), None);
        owner.acknowledge(100, 200, STRONG).unwrap();
        assert_eq!(transitions(&owner), Some((0, STRONG | WEAK)));

        let mut reused = parcel_with(TYPE_BINDER, 100, 300);
        reused.transfer(&owner, 8, &manager, |_| Ok(true)).unwrap();
        assert_ne!(reused.bytes[8..12], handle.to_le_bytes());
    }

    #[test]
    fn service_manager_watches_every_service_of_a_process() {
        let owner = Endpoint::new(1, FixturePrincipal::SystemServer, None);
        let manager = Endpoint::new(2, FixturePrincipal::ServiceManager, None);
        // The reference SystemServer registers far more than the first 32.
        const SERVICES: u64 = 300;
        for service in 1..=SERVICES {
            let mut parcel = parcel_with(TYPE_BINDER, service * 64, service);
            parcel.transfer(&owner, 5, &manager, |_| Ok(true)).unwrap();
            let handle = u32::from_le_bytes(parcel.bytes[8..12].try_into().unwrap());
            manager.change_reference(handle, 2).unwrap();
            manager.watch_death(handle, service).unwrap();
        }
        assert!(manager.watch_death(1, SERVICES).is_err());
        owner.revoke_exports();
        let mut deaths = std::collections::BTreeSet::new();
        while let Some(message) = manager.take(false, |_| true).unwrap() {
            if let Message::Death(cookie) = message {
                assert!(deaths.insert(cookie));
            }
        }
        assert_eq!(deaths, (1..=SERVICES).collect());
    }

    #[test]
    fn node_counts_track_clients_local_pins_and_pending_acknowledgements() {
        let owner = Endpoint::new(1, FixturePrincipal::Artd, None);
        let manager = Endpoint::new(2, FixturePrincipal::ServiceManager, None);
        let client = Endpoint::new(3, FixturePrincipal::SystemServer, None);
        let mut exported = parcel_with(TYPE_BINDER, 100, 200);
        exported
            .transfer(&owner, 7, &manager, |_| Ok(true))
            .unwrap();
        let handle = u32::from_le_bytes(exported.bytes[8..12].try_into().unwrap());
        let node = manager.object(handle).unwrap();
        assert_eq!(node.node_counts().unwrap(), (1, 0));
        assert_eq!(transitions(&owner), Some((WEAK | STRONG, 0)));
        assert_eq!(node.node_counts().unwrap(), (2, 1));
        owner.acknowledge(100, 200, WEAK).unwrap();
        owner.acknowledge(100, 200, STRONG).unwrap();
        manager.change_reference(handle, 2).unwrap();
        assert_eq!(node.node_counts().unwrap(), (1, 0));
        drop(exported);
        let mut first = parcel_with(TYPE_HANDLE, handle.into(), 0);
        let mut second = parcel_with(TYPE_HANDLE, handle.into(), 0);
        first.transfer(&manager, 8, &client, |_| Ok(true)).unwrap();
        second.transfer(&manager, 8, &client, |_| Ok(true)).unwrap();
        assert_eq!(node.node_counts().unwrap(), (2, 0));
        first.pin_target(&node).unwrap();
        assert_eq!(node.node_counts().unwrap(), (3, 0));
        drop(first);
        assert_eq!(node.node_counts().unwrap(), (2, 0));
        drop(second);
        assert_eq!(node.node_counts().unwrap(), (1, 0));
        manager.change_reference(handle, 3).unwrap();
        assert!(manager.object(handle).is_err());
        assert_eq!(node.node_counts().unwrap(), (0, 0));
    }

    #[test]
    fn imported_weak_reference_outlives_the_strong_one() {
        let owner = Endpoint::new(1, FixturePrincipal::SystemServer, None);
        let peer = Endpoint::new(2, FixturePrincipal::Shell, None);
        let mut parcel = parcel_with(TYPE_BINDER, 64, 128);
        parcel.transfer(&owner, 5, &peer, |_| Ok(true)).unwrap();
        let handle = u32::from_le_bytes(parcel.bytes[8..12].try_into().unwrap());
        assert_eq!(transitions(&owner), Some((WEAK | STRONG, 0)));
        owner.acknowledge(64, 128, WEAK).unwrap();
        owner.acknowledge(64, 128, STRONG).unwrap();
        peer.change_reference(handle, 1).unwrap();
        drop(parcel);
        assert_eq!(transitions(&owner), Some((0, STRONG)));
        assert!(peer.object(handle).is_err());
        peer.revoke_exports();
        assert_eq!(transitions(&owner), Some((0, WEAK)));
    }
    #[test]
    fn a_forwarded_handle_returns_only_to_its_owner() {
        let owner = Endpoint::new(1, FixturePrincipal::SystemServer, None);
        let peer = Endpoint::new(2, FixturePrincipal::Shell, None);
        let mut parcel = parcel_with(TYPE_BINDER, 64, 128);
        parcel.transfer(&owner, 5, &peer, |_| Ok(true)).unwrap();
        assert!(parcel.returns(0, &peer, &owner));
        assert!(!parcel.returns(0, &peer, &peer));
        assert!(
            !parcel.returns(0, &owner, &owner),
            "a handle of someone else"
        );
        assert!(!parcel.returns(4, &peer, &owner) && !parcel.returns(u64::MAX, &peer, &owner));
        assert!(!parcel_with(TYPE_BINDER, 64, 128).returns(0, &owner, &owner));
        assert!(!parcel_with(TYPE_FD, 0, 0).returns(0, &peer, &owner));
    }

    #[test]
    fn local_exports_exclude_forwarded_handles_and_descriptors() {
        let mut parcel = Parcel::new(vec![0; 48], vec![0, 24]);
        parcel.bytes[..4].copy_from_slice(&TYPE_BINDER.to_le_bytes());
        for kind in [TYPE_HANDLE, TYPE_FD, TYPE_BINDER] {
            parcel.bytes[24..28].copy_from_slice(&kind.to_le_bytes());
            assert!(parcel.local_export(parcel.offsets[0]));
            assert_eq!(parcel.local_export(parcel.offsets[1]), kind == TYPE_BINDER);
        }
        assert!(!parcel.local_export(u64::MAX));
    }
}
