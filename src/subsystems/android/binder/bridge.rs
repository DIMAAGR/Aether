//! Two sessions, one app calling the other. In each session the other app is
//! a participant of its own, with its own UID, and this module moves what
//! reaches one participant to the other.
//!
//! A conversation keeps to one pair of threads, one on each side, joined by a
//! stream. A call back in the middle of another call therefore returns by the
//! same pair, as the Binder driver returns it to the thread that waits.
//!
//! An object of one side is a node of the participant on the other side:
//! `FIRST_NODE` plus the reference that the first side holds. References are
//! never issued twice, so neither are the nodes.
use super::{
    Delivery, Domain, Parcel, STRONG, WEAK,
    host_service::HostEvent,
    parcel::{
        ACCEPT_FDS, FAILED_TRANSACTION, MAX_OFFSETS, MAX_PARCEL, ONE_WAY, ReceivedParcel,
        STATUS_CODE, TYPE_FD,
    },
};
use crate::platforms::unix_rights;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, ErrorKind, IoSlice, Read, Write},
    net::Shutdown,
    os::{fd::AsFd, unix::net::UnixStream},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
};

/// The node that stands for the root of the other side.
pub(crate) const ROOT_NODE: u64 = 1;
const FIRST_NODE: u64 = 1 << 40;
/// The root of the receiving side, where a reference is expected.
const ROOT: u32 = 0;
/// Pairs that start in each direction.
const PAIRS: usize = 3;
/// How far calls nest inside one pair. The broker has 32 buffers.
const DEPTH: u32 = 5;
/// Twice what `android_util_Binder.GC_INTERVAL` lets the framework of the other
/// side create before it asks for a collection, which lets go of the unused.
const MAX_PINS: usize = 2048;
/// One stream for each pair and one for what belongs to no conversation.
pub(crate) const STREAMS: usize = 2 * PAIRS + 1;

const TYPE_BINDER: u32 = 0x7362_2a85;
const TYPE_HANDLE: u32 = 0x7368_2a85;
const ACCEPTS_FDS: u32 = 0x100;
const OBJECT: usize = 24;
const PROVIDER: &str = "android.content.IContentProvider";
const RETAIN: u8 = 2;
const RELEASE: u8 = 3;
const DEAD_OBJECT: i32 = -32;

const CALL: u8 = 1;
const REPLY: u8 = 2;
/// A one-way call reached its queue, or did not. Also follows a reply that
/// returns objects to their own side: until then the sender keeps them alive.
const TAKEN: u8 = 3;
const RELEASED: u8 = 4;
const DIED: u8 = 5;

const HEADER: usize = 22;

struct Frame {
    kind: u8,
    /// The object called, or the reference released or dead.
    target: u32,
    /// The code of a call, or how many times a reference had arrived.
    code: u32,
    flags: u32,
    bytes: Vec<u8>,
    offsets: Vec<u64>,
    file: Option<Arc<File>>,
}

impl Frame {
    fn plain(kind: u8, target: u32, code: u32) -> Self {
        Self {
            kind,
            target,
            code,
            flags: 0,
            bytes: Vec::new(),
            offsets: Vec::new(),
            file: None,
        }
    }

    fn status(status: i32) -> Self {
        Self {
            flags: STATUS_CODE,
            bytes: status.to_le_bytes().to_vec(),
            ..Self::plain(REPLY, 0, 0)
        }
    }

    /// Whether it carries an object back to its own side.
    fn returns(&self) -> bool {
        self.offsets.iter().any(|&offset| {
            (self.bytes.get(offset as usize..))
                .is_some_and(|object| object.first_chunk() == Some(&TYPE_HANDLE.to_le_bytes()))
        })
    }

    /// Each pair has one writer per direction. The control stream instead
    /// relies on the lock in tell. Keep that ownership across short writes
    /// so a rights marker can never overtake the last byte of its frame.
    fn write(&self, mut stream: &UnixStream) -> io::Result<()> {
        if self.bytes.len() > MAX_PARCEL || self.offsets.len() > MAX_OFFSETS {
            return Err(ErrorKind::InvalidInput.into());
        }
        let mut head = [0; HEADER];
        head[0] = self.kind;
        head[1] = u8::from(self.file.is_some());
        let words = [
            self.target,
            self.code,
            self.flags,
            self.bytes.len() as u32,
            self.offsets.len() as u32,
        ];
        for (slot, word) in head[2..].chunks_exact_mut(4).zip(words) {
            slot.copy_from_slice(&word.to_le_bytes());
        }
        let mut table = [[0; 8]; MAX_OFFSETS];
        let table = &mut table[..self.offsets.len()];
        for (slot, offset) in table.iter_mut().zip(&self.offsets) {
            *slot = offset.to_le_bytes();
        }
        let mut parts = [
            IoSlice::new(&head),
            IoSlice::new(&self.bytes),
            IoSlice::new(table.as_flattened()),
        ];
        let mut remaining = &mut parts[..];
        while !remaining.is_empty() {
            match stream.write_vectored(remaining) {
                Ok(0) => return Err(ErrorKind::WriteZero.into()),
                Ok(n) => IoSlice::advance_slices(&mut remaining, n),
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
        match &self.file {
            Some(file) => unix_rights::send_marked_file(stream.as_fd(), file),
            None => Ok(()),
        }
    }

    fn read(mut stream: &UnixStream) -> io::Result<Self> {
        let mut head = [0; HEADER];
        stream.read_exact(&mut head)?;
        let word = |at: usize| u32::from_le_bytes(head[at..at + 4].try_into().unwrap());
        let (bytes, offsets) = (word(14) as usize, word(18) as usize);
        if bytes > MAX_PARCEL || offsets > MAX_OFFSETS || head[1] > 1 {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut frame = Self {
            flags: word(10),
            bytes: vec![0; bytes],
            ..Self::plain(head[0], word(2), word(6))
        };
        stream.read_exact(&mut frame.bytes)?;
        // Read exactly the announced table, without buffering a subsequent
        // SCM_RIGHTS marker in an ordinary read and losing its descriptor.
        if offsets != 0 {
            let mut table = [[0; 8]; MAX_OFFSETS];
            let table = &mut table[..offsets];
            stream.read_exact(table.as_flattened_mut())?;
            frame.offsets = table.iter().copied().map(u64::from_le_bytes).collect();
        }
        if head[1] == 1 {
            let file = unix_rights::receive_marked_descriptor(stream.as_fd())?;
            frame.file = Some(Arc::new(file));
        }
        Ok(frame)
    }
}

#[derive(Default)]
struct Table {
    /// References of this side that the other one holds, and how many times
    /// each was sent.
    pinned: BTreeMap<u32, u32>,
    /// The nodes here that stand for references of the other side, and how
    /// many times each arrived.
    arrived: BTreeMap<u32, u32>,
}

pub(crate) struct Bridge {
    domain: Domain,
    /// What the other side reaches without having received it.
    root: Option<u32>,
    streams: Vec<UnixStream>,
    table: Mutex<Table>,
    control: Mutex<()>,
    ended: AtomicBool,
    /// Closes with the bridge and wakes who waits for the broker.
    stop: (UnixStream, UnixStream),
}

/// Read and rewrite one object. The other side submits the result as it is.
fn object(bytes: &mut [u8], offset: u64) -> io::Result<&mut [u8]> {
    usize::try_from(offset)
        .ok()
        .and_then(|at| bytes.get_mut(at..at.checked_add(OBJECT)?))
        .ok_or(ErrorKind::InvalidData.into())
}

/// Name the caller of a content provider as this session knows it, as the
/// driver translates the identity it reports between namespaces. The provider
/// refuses an attribution that is not of its caller. No other call names it.
fn present(bytes: &mut [u8], uid: u32) {
    let mut request = super::wire::Reader::new(bytes);
    if request.interface(PROVIDER).is_err() {
        return;
    }
    let at = bytes.len() - request.remaining();
    // `AttributionSourceState`: its size, the PID and the UID. A call without
    // one starts with the type of a `Uri`, which is less than any size.
    let word = |at: usize| (bytes.get(at..at + 4)?.try_into().ok()).map(i32::from_le_bytes);
    if word(at).is_none_or(|size| size < 12) || word(at + 8).is_none() {
        return;
    }
    bytes[at + 4..at + 8].copy_from_slice(&(-1i32).to_le_bytes());
    bytes[at + 8..at + 12].copy_from_slice(&uid.to_le_bytes());
}

/// The thread that speaks before the bridge runs.
const FIRST_THREAD: i64 = 1;

/// Give the root of the other side to a service of this one.
pub(crate) fn offer(domain: &Domain, service: u32, interface: &str, code: u32) -> io::Result<()> {
    let (mut writer, mut offsets) = (super::wire::Writer::default(), Vec::new());
    writer.interface(interface);
    super::host_service::push_binder(&mut writer, &mut offsets, ROOT_NODE);
    let parcel = Parcel::new(writer.bytes, offsets);
    domain.submit_parcel(FIRST_THREAD, false, service, code, ONE_WAY, &parcel)?;
    // Only the thread that exported it hears of the first reference.
    while let Some(delivery) = domain.receive_parcel(FIRST_THREAD, 0, true)? {
        if let Delivery::Node {
            binder,
            cookie,
            acquire,
            ..
        } = delivery
        {
            for kind in [WEAK, STRONG] {
                if acquire & kind != 0 {
                    domain.acknowledge(binder, cookie, kind)?;
                }
            }
        }
    }
    Ok(())
}

impl Bridge {
    /// `domain` is the participant that stands for the other app here.
    /// `first` is the side whose streams start in the opening order.
    pub(crate) fn new(
        domain: Domain,
        root: Option<u32>,
        mut streams: Vec<UnixStream>,
        first: bool,
    ) -> io::Result<Self> {
        if streams.len() != STREAMS {
            return Err(ErrorKind::InvalidInput.into());
        }
        // A pair starts on one side and is answered on the other.
        if !first {
            streams[..2 * PAIRS].rotate_left(PAIRS);
        }
        // Do not advertise a looper until its cancellation channel exists.
        let stop = UnixStream::pair()?;
        domain.transport_looper_entered()?;
        Ok(Self {
            domain,
            root,
            streams,
            table: Mutex::default(),
            control: Mutex::default(),
            ended: AtomicBool::new(false),
            stop,
        })
    }

    /// Move calls until one side leaves.
    pub(crate) fn run(&self) {
        std::thread::scope(|scope| {
            for (index, stream) in self.streams[..2 * PAIRS].iter().enumerate() {
                let tid = index as i64 + 1;
                let worker = std::thread::Builder::new().spawn_scoped(scope, move || {
                    let result = if index < PAIRS {
                        self.start(tid, stream)
                    } else {
                        self.answer(tid, stream)
                    };
                    self.end(result);
                });
                // A scoped join alone cannot wake a thread waiting on the
                // peer. Signal the partial group before leaving this scope.
                if let Err(error) = worker {
                    self.end(Err(error));
                    return;
                }
            }
            self.end(self.notices());
        });
        self.domain.disconnect();
    }

    fn end(&self, result: io::Result<()>) {
        if self.ended.swap(true, Ordering::AcqRel) {
            return;
        }
        // The diagnostic sink may be closed or slow during session teardown.
        // Release all readers before attempting to report the first failure.
        for stream in &self.streams {
            let _ = stream.shutdown(Shutdown::Both);
        }
        let _ = self.stop.0.shutdown(Shutdown::Both);
        if let Err(error) = result
            && !matches!(
                error.kind(),
                ErrorKind::UnexpectedEof
                    | ErrorKind::BrokenPipe
                    | ErrorKind::ConnectionReset
                    | ErrorKind::NotConnected
            )
        {
            let _ = writeln!(io::stderr(), "binder bridge: {error}");
        }
    }

    /// End the bridge from outside. Everything it stood for dies.
    pub(crate) fn close(&self) {
        self.end(Ok(()));
    }

    fn table(&self) -> MutexGuard<'_, Table> {
        self.table.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn tell(&self, kind: u8, target: u32, count: u32) -> io::Result<()> {
        let _turn = self.control.lock().unwrap_or_else(|e| e.into_inner());
        Frame::plain(kind, target, count).write(&self.streams[2 * PAIRS])
    }

    /// What this side holds for the other, and what died there.
    fn notices(&self) -> io::Result<()> {
        loop {
            let notice = Frame::read(&self.streams[2 * PAIRS])?;
            match notice.kind {
                RELEASED => {
                    let mut table = self.table();
                    let Some(sent) = table.pinned.get_mut(&notice.target) else {
                        continue; // It died meanwhile.
                    };
                    *sent = (sent.checked_sub(notice.code)).ok_or(ErrorKind::InvalidData)?;
                    if *sent == 0 {
                        table.pinned.remove(&notice.target);
                        self.unpin(notice.target, false)?;
                    }
                }
                DIED => {
                    let mut table = self.table();
                    if table.arrived.remove(&notice.target).is_some() {
                        self.domain
                            .retire(FIRST_NODE + u64::from(notice.target), true)?;
                    }
                }
                _ => return Err(ErrorKind::InvalidData.into()),
            }
        }
    }

    fn unpin(&self, handle: u32, died: bool) -> io::Result<()> {
        let cookie = u64::from(handle);
        if died {
            self.domain.death_notification(false, None, cookie)?;
        }
        self.domain
            .death_notification(false, Some(handle), cookie)?;
        self.domain.change_reference(handle, RELEASE)
    }

    fn pin(&self, table: &mut Table, handle: u32) -> io::Result<()> {
        if let Some(sent) = table.pinned.get_mut(&handle) {
            *sent = sent.checked_add(1).ok_or(ErrorKind::WouldBlock)?;
            return Ok(());
        }
        if table.pinned.len() >= MAX_PINS {
            let reason = format!("the other app holds {MAX_PINS} objects");
            return Err(io::Error::new(ErrorKind::WouldBlock, reason));
        }
        self.domain.change_reference(handle, RETAIN)?;
        let watched = (self.domain).death_notification(true, Some(handle), u64::from(handle));
        if watched.is_err() {
            self.domain.change_reference(handle, RELEASE)?;
            return watched;
        }
        table.pinned.insert(handle, 1);
        Ok(())
    }

    /// Write for the other side a parcel that arrived at this participant.
    /// Both callers drop the delivery immediately after translation. Move
    /// its buffers, leaving references on the original parcel to be released
    /// before waiting for the peer. Sensitive input stays with Parcel::drop
    /// for its mandatory wipe, even if object translation fails midway.
    fn outgoing(&self, mut frame: Frame, parcel: &mut Parcel) -> io::Result<Frame> {
        if parcel.region.is_some()
            || parcel.tube.is_some()
            || parcel.input_channel
            || parcel.file.is_some() != parcel.shared
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        frame.bytes = if parcel.clear {
            parcel.bytes.clone()
        } else {
            std::mem::take(&mut parcel.bytes)
        };
        frame.offsets = std::mem::take(&mut parcel.offsets);
        frame.file = parcel.file.take();
        if frame.offsets.is_empty() {
            return Ok(frame);
        }
        let mut table = self.table();
        for &offset in &frame.offsets {
            let object = object(&mut frame.bytes, offset)?;
            let kind = u32::from_le_bytes(object[..4].try_into().unwrap());
            let flags = u32::from_le_bytes(object[4..8].try_into().unwrap());
            let node = u64::from_le_bytes(object[8..16].try_into().unwrap());
            match kind {
                TYPE_FD => {}
                TYPE_HANDLE => {
                    let handle = node as u32;
                    if handle == 0 {
                        return Err(ErrorKind::PermissionDenied.into());
                    }
                    self.pin(&mut table, handle)?;
                    let node = (FIRST_NODE + u64::from(handle)).to_le_bytes();
                    object[..4].copy_from_slice(&TYPE_BINDER.to_le_bytes());
                    object[4..8].copy_from_slice(&(flags | ACCEPTS_FDS).to_le_bytes());
                    object[8..16].copy_from_slice(&node);
                    object[16..].copy_from_slice(&node);
                }
                // An object of the other side goes home.
                TYPE_BINDER => {
                    let handle = (node.checked_sub(FIRST_NODE))
                        .and_then(|handle| u32::try_from(handle).ok())
                        .ok_or(ErrorKind::PermissionDenied)?;
                    object[..4].copy_from_slice(&TYPE_HANDLE.to_le_bytes());
                    object[8..16].copy_from_slice(&u64::from(handle).to_le_bytes());
                    object[16..].fill(0);
                }
                _ => return Err(ErrorKind::Unsupported.into()),
            }
        }
        Ok(frame)
    }

    /// Submit here what the other side wrote. It can only name what this side
    /// sent to it and still holds.
    fn submit(&self, tid: i64, reply: bool, frame: Frame) -> io::Result<()> {
        let Frame {
            target,
            code,
            flags,
            mut bytes,
            offsets,
            file,
            ..
        } = frame;
        let mut table = self.table();
        let handle = match target {
            _ if reply => 0,
            ROOT => self.root.ok_or(ErrorKind::PermissionDenied)?,
            handle if table.pinned.contains_key(&handle) => handle,
            _ => return Err(ErrorKind::NotConnected.into()),
        };
        let mut nodes = Vec::new();
        for &offset in &offsets {
            let object = object(&mut bytes, offset)?;
            let value = u64::from_le_bytes(object[8..16].try_into().unwrap());
            match u32::from_le_bytes(object[..4].try_into().unwrap()) {
                TYPE_FD if file.is_some() => {}
                TYPE_HANDLE => {
                    let known = u32::try_from(value).is_ok_and(|h| table.pinned.contains_key(&h));
                    if !known {
                        return Err(ErrorKind::NotConnected.into());
                    }
                }
                TYPE_BINDER => {
                    let node = (value.checked_sub(FIRST_NODE))
                        .and_then(|node| u32::try_from(node).ok())
                        .ok_or(ErrorKind::InvalidData)?;
                    nodes.push(node);
                }
                _ => return Err(ErrorKind::InvalidData.into()),
            }
        }
        // Counted before the broker learns of them, under the lock that also
        // covers their retirement.
        for node in &nodes {
            *table.arrived.entry(*node).or_default() += 1;
        }
        let mut parcel = Parcel::new(bytes, offsets);
        parcel.shared = file.is_some();
        parcel.file = file;
        let allowed = if reply {
            STATUS_CODE
        } else {
            ONE_WAY | ACCEPT_FDS
        };
        let result =
            (self.domain).submit_parcel(tid, reply, handle, code, flags & allowed, &parcel);
        if nodes.is_empty() {
            return result;
        }
        if result.is_err() {
            for node in nodes {
                self.retire(&mut table, node)?;
            }
            return result;
        }
        drop(table);
        // The broker tells the thread that exported a node, and only it, of
        // the first reference. This thread may not listen again for long.
        while let Some(delivery) = self.domain.receive_parcel(tid, 0, true)? {
            self.node(delivery)?;
        }
        Ok(())
    }

    /// Give a reference back once nothing here uses its node.
    fn retire(&self, table: &mut Table, node: u32) -> io::Result<()> {
        if table.arrived.contains_key(&node)
            && self.domain.retire(FIRST_NODE + u64::from(node), false)?
            && let Some(count) = table.arrived.remove(&node)
        {
            self.tell(RELEASED, node, count)?;
        }
        Ok(())
    }

    /// A change in who holds a node of this participant.
    fn node(&self, work: Delivery) -> io::Result<()> {
        let Delivery::Node {
            binder,
            cookie,
            acquire,
            release,
        } = work
        else {
            return Err(ErrorKind::InvalidData.into());
        };
        for kind in [WEAK, STRONG] {
            if acquire & kind != 0 {
                self.domain.acknowledge(binder, cookie, kind)?;
            }
        }
        // Without an acquisition nobody holds it: either it was let go, or it
        // never got past a call that failed.
        if acquire != 0 {
            return Ok(());
        }
        if binder == ROOT_NODE {
            if release & STRONG != 0 {
                // Nobody here reaches the other app any more.
                self.close();
                return Err(ErrorKind::NotConnected.into());
            }
        } else if let Some(node) =
            (binder.checked_sub(FIRST_NODE)).and_then(|node| u32::try_from(node).ok())
        {
            self.retire(&mut self.table(), node)?;
        }
        Ok(())
    }

    /// The next message of a thread. What belongs to the whole participant
    /// is dealt with here, whoever receives it.
    fn next(&self, tid: i64, slot: u32) -> io::Result<Delivery> {
        loop {
            let stop = HostEvent::Disconnect(self.stop.1.as_fd());
            let Some(delivery) = self.domain.receive_native(tid, slot, Some(stop))? else {
                if self.ended.load(Ordering::Acquire) {
                    return Err(ErrorKind::NotConnected.into());
                }
                continue;
            };
            match delivery {
                work @ Delivery::Node { .. } => self.node(work)?,
                Delivery::Death(cookie) => {
                    let handle = u32::try_from(cookie).map_err(|_| ErrorKind::InvalidData)?;
                    let mut table = self.table();
                    if table.pinned.remove(&handle).is_some() {
                        self.unpin(handle, true)?;
                        self.tell(DIED, handle, 0)?;
                    } else {
                        // Its release was already on the way.
                        self.domain.death_notification(false, None, cookie)?;
                    }
                }
                Delivery::DeathCleared(_) | Delivery::Wait(_) => {}
                other => return Ok(other),
            }
        }
    }

    /// Wait for calls to this participant.
    fn start(&self, tid: i64, stream: &UnixStream) -> io::Result<()> {
        let base = (tid as u32 - 1) * DEPTH;
        loop {
            self.forward(tid, stream, base, 0, None)?;
        }
    }

    /// Wait for calls of the other side.
    fn answer(&self, tid: i64, stream: &UnixStream) -> io::Result<()> {
        let base = (tid as u32 - 1) * DEPTH;
        loop {
            let call = Frame::read(stream)?;
            if call.kind != CALL {
                return Err(ErrorKind::InvalidData.into());
            }
            self.deliver(tid, stream, base, 0, call)?;
        }
    }

    /// Take one call of this side, or the one given, to the other.
    fn forward(
        &self,
        tid: i64,
        stream: &UnixStream,
        base: u32,
        depth: u32,
        call: Option<ReceivedParcel>,
    ) -> io::Result<()> {
        let slot = base + depth;
        let mut call = match call {
            Some(call) => call,
            None => match self.next(tid, slot)? {
                Delivery::Parcel(call) if !call.reply => call,
                _ => return Err(ErrorKind::InvalidData.into()),
            },
        };
        let oneway = call.flags & ONE_WAY != 0;
        let target = if call.binder == ROOT_NODE {
            Some(ROOT)
        } else {
            (call.binder.checked_sub(FIRST_NODE)).and_then(|node| u32::try_from(node).ok())
        };
        let (code, size) = (call.code, call.parcel.bytes.len());
        let frame = target
            .ok_or(ErrorKind::PermissionDenied.into())
            .and_then(|target| {
                let mut frame = Frame::plain(CALL, target, call.code);
                frame.flags = call.flags;
                self.outgoing(frame, &mut call.parcel)
            });
        drop(call);
        // The buffer goes back when the other side is done. That keeps the
        // order of one-way calls and the life of an object that goes home.
        let answer = match frame {
            Err(error) => {
                let _ = writeln!(
                    io::stderr(),
                    "binder bridge: refused parcel code={code} bytes={size}: {error}"
                );
                Frame::status(FAILED_TRANSACTION)
            }
            Ok(frame) => {
                frame.write(stream)?;
                loop {
                    let frame = Frame::read(stream)?;
                    match frame.kind {
                        CALL if !oneway && depth + 1 < DEPTH => {
                            self.deliver(tid, stream, base, depth + 1, frame)?;
                        }
                        CALL => Frame::status(FAILED_TRANSACTION).write(stream)?,
                        REPLY if !oneway => break frame,
                        TAKEN if oneway => break frame,
                        _ => return Err(ErrorKind::InvalidData.into()),
                    }
                }
            }
        };
        self.domain.free_buffer(slot)?;
        if oneway {
            return Ok(());
        }
        let returns = answer.returns();
        self.reply(tid, answer)?;
        if returns {
            Frame::plain(TAKEN, 0, 0).write(stream)?;
        }
        Ok(())
    }

    fn reply(&self, tid: i64, answer: Frame) -> io::Result<()> {
        match self.submit(tid, true, answer) {
            Ok(()) => Ok(()),
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::PermissionDenied
                        | ErrorKind::InvalidInput
                        | ErrorKind::InvalidData
                        | ErrorKind::WouldBlock
                        | ErrorKind::NotConnected
                ) =>
            {
                // The caller still waits. It learns that the call failed.
                self.submit(tid, true, Frame::status(FAILED_TRANSACTION))
            }
            Err(error) => Err(error),
        }
    }

    /// Make here a call of the other side and return what it answers.
    fn deliver(
        &self,
        tid: i64,
        stream: &UnixStream,
        base: u32,
        depth: u32,
        mut call: Frame,
    ) -> io::Result<()> {
        let oneway = call.flags & ONE_WAY != 0;
        present(&mut call.bytes, self.domain.uid());
        let sent = self.submit(tid, false, call);
        if oneway {
            if let Err(error) = sent {
                let _ = writeln!(io::stderr(), "binder bridge: one-way call: {error}");
            }
            return Frame::plain(TAKEN, 0, 0).write(stream);
        }
        if let Err(error) = sent {
            return Frame::status(match error.kind() {
                ErrorKind::NotConnected => DEAD_OBJECT,
                _ => FAILED_TRANSACTION,
            })
            .write(stream);
        }
        let slot = base + depth;
        loop {
            match self.next(tid, slot)? {
                Delivery::Parcel(mut reply) if reply.reply => {
                    let mut frame = Frame::plain(REPLY, 0, 0);
                    frame.flags = reply.flags & STATUS_CODE;
                    let frame = self.outgoing(frame, &mut reply.parcel);
                    drop(reply);
                    let frame = frame.unwrap_or_else(|error| {
                        let _ = writeln!(io::stderr(), "binder bridge: refused reply: {error}");
                        Frame::status(FAILED_TRANSACTION)
                    });
                    frame.write(stream)?;
                    if frame.returns() && Frame::read(stream)?.kind != TAKEN {
                        return Err(ErrorKind::InvalidData.into());
                    }
                    return self.domain.free_buffer(slot);
                }
                Delivery::Parcel(nested) => {
                    self.forward(tid, stream, base, depth, Some(nested))?;
                }
                Delivery::DeadReply => return Frame::status(DEAD_OBJECT).write(stream),
                _ => return Err(ErrorKind::InvalidData.into()),
            }
        }
    }
}

#[cfg(test)]
mod tests;
