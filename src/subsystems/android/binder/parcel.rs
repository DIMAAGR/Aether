//! Parcels, referências e filas de entrega do domínio Binder experimental.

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

pub(crate) const MAX_PARCEL: usize = 256 * 1024;
const _: () = assert!(MAX_PARCEL <= ASYNC_SPACE);
pub(crate) const MAX_OFFSETS: usize = 64;
// binder_alloc.c gives one-way calls half of the buffer a process maps, and
// ProcessState r1 maps 1 MiB less two pages of 16 KiB. The numbers bound our own work
// and descriptors, which the kernel charges elsewhere.
const ASYNC_SPACE: usize = super::RECEIVER_BYTES / 2;
const MAX_ASYNC: usize = 256;
const MAX_ASYNC_FILES: usize = 8;
const OBJECT_SIZE: usize = 24;
const TYPE_BINDER: u32 = 0x73622a85;
const TYPE_HANDLE: u32 = 0x73682a85;
pub(crate) const TYPE_FD: u32 = 0x66642a85;
pub(super) const FLAT_BINDER_FLAG_ACCEPTS_FDS: u32 = 0x100;
/// Of one process. Android sets no limit here: its framework collects the ones
/// nobody uses after each 1000 it creates, so a process may hold more than that.
const MAX_OBJECTS: usize = 4096;

pub(crate) const CLEAR_BUF: u32 = 0x20;

/// Clear private transport copies before the backing allocation can be reused.
pub(super) fn wipe(bytes: &mut [u8]) {
    for byte in bytes {
        // SAFETY: exclusive live u8 reference, aligned for this store. Volatile
        // keeps the compiler from eliding a final write before deallocation.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
}

impl Drop for Parcel {
    fn drop(&mut self) {
        if self.clear {
            wipe(&mut self.bytes);
        }
    }
}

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
                length.next_multiple_of(16384),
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

impl DeathSubscription {
    fn deliver(&self) -> io::Result<()> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let DeathState::Watching = *state
            && let Some(subscriber) = self.subscriber.upgrade()
        {
            subscriber.post(Message::Death(self.cookie))?;
            *state = DeathState::Delivered { clearing: false };
        }
        Ok(())
    }
}

impl Object {
    fn watch(&self, subscription: &Arc<DeathSubscription>) -> io::Result<()> {
        let mut death = self.death.lock().unwrap_or_else(|e| e.into_inner());
        if death.dead {
            return subscription.deliver();
        }
        death
            .subscriptions
            .retain(|watch| watch.strong_count() != 0);
        if death.subscriptions.len() >= MAX_OBJECTS {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        death.subscriptions.push(Arc::downgrade(subscription));
        Ok(())
    }

    fn mark_dead(&self) {
        let mut death = self.death.lock().unwrap_or_else(|e| e.into_inner());
        death.dead = true;
        for watch in death
            .subscriptions
            .drain(..)
            .filter_map(|watch| watch.upgrade())
        {
            let _ = watch.deliver();
        }
    }
}

#[derive(Default)]
struct Objects {
    exported: BTreeMap<u64, Arc<Object>>,
    imported: BTreeMap<u32, Reference>,
    last_handle: u32,
    subscriptions: BTreeMap<u64, Arc<DeathSubscription>>,
}

pub(super) enum BufferReference {
    Imported(Weak<Endpoint>, u32),
    Local { _hold: NodeHold },
}

impl Drop for BufferReference {
    fn drop(&mut self) {
        if let Self::Imported(receiver, handle) = self
            && let Some(receiver) = receiver.upgrade()
        {
            let _ = receiver.update(*handle, |reference| {
                reference.parcels = reference
                    .parcels
                    .checked_sub(1)
                    .ok_or(io::ErrorKind::InvalidInput)?;
                Ok(())
            });
        }
    }
}

struct Reference {
    _weak_hold: NodeHold,
    strong_hold: Option<NodeHold>,
    object: Arc<Object>,
    parcels: u32,
    strong: u32,
    weak: u32,
}

impl Parcel {
    pub(crate) fn new(bytes: Vec<u8>, offsets: Vec<u64>) -> Self {
        Self {
            clear: false,
            bytes,
            offsets,
            references: Vec::new(),
            file: None,
            region: None,
            graphics_reader: None,
            graphics_credit: None,
            input_channel: false,
            document: false,
            write_only: false,
            provided: false,
            bridge: false,
            shared: false,
            withheld: false,
            tube: None,
        }
    }

    pub(crate) fn bit_tube(pair: [File; 2]) -> Self {
        // binder::Status::ok(), non-null Parcelable, then two binder_fd_object.
        let mut bytes = vec![0; 8 + 2 * OBJECT_SIZE];
        bytes[4] = 1;
        for object in bytes[8..].chunks_exact_mut(OBJECT_SIZE) {
            object[..4].copy_from_slice(&TYPE_FD.to_le_bytes());
        }
        let mut parcel = Self::new(bytes, vec![8, 32]);
        parcel.tube = Some(pair);
        parcel
    }

    pub(crate) fn check_tube(&self) -> io::Result<()> {
        if self.offsets != [8, 32]
            || self.bytes.len() != 56
            || self.bytes[..8] != [0, 0, 0, 0, 1, 0, 0, 0]
            || self.bytes[8..]
                .chunks_exact(OBJECT_SIZE)
                .any(|o| o[..4] != TYPE_FD.to_le_bytes() || o[4..].iter().any(|&v| v != 0))
            || self.file.is_some()
            || self.region.is_some()
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(())
    }

    pub(super) fn pin_target(&mut self, object: &Arc<Object>) -> io::Result<()> {
        self.references.push(BufferReference::Local {
            _hold: object.hold(STRONG, None)?,
        });
        Ok(())
    }

    // IWindowSession.addToDisplayAsUser: no exception, add result, typed
    // InputChannel, initialization marker, then the inline InputChannelCore.
    // Validate before object translation. A name alone conveys no authority.
    pub(crate) fn window_channel(&self) -> io::Result<bool> {
        let mut r = super::wire::Reader::new(&self.bytes);
        if r.i32()? != 0 || r.i32()? < 0 || r.i32()? != 1 || r.i32()? != 1 {
            return Ok(false);
        }
        let size = usize::try_from(r.i32()?).map_err(|_| io::ErrorKind::InvalidData)?;
        let mut core = super::wire::Reader::new(
            r.take(size.checked_sub(4).ok_or(io::ErrorKind::InvalidData)?)?,
        );
        let name = core.string()?;
        if !name.ends_with(" (client)") || core.i32()? != 1 || core.i32()? != 0 {
            return Ok(false);
        }
        let fd_at = self.file_offset()?.ok_or(io::ErrorKind::InvalidData)?;
        if core.i32()? as u32 != TYPE_FD {
            return Ok(false);
        }
        core.take(20)?;
        let token = core.i32()? as u32;
        core.i32()?;
        let node = core.i64()?;
        core.i64()?;
        core.i32()?;
        Ok(core.is_empty()
            && token == TYPE_BINDER
            && node != 0
            && fd_at + 52 == 16 + size
            && self
                .offsets
                .starts_with(&[fd_at as u64, (fd_at + 24) as u64]))
    }

    /// Before translation a local binder is exported by the sender.
    /// A forwarded handle could refer to a different domain.
    /// Replace the descriptors that `chosen` accepts with zeros, so that they
    /// are no object of the transaction any more. Every other object stays.
    pub(crate) fn withhold(&mut self, mut chosen: impl FnMut(i32) -> bool) {
        let Self { bytes, offsets, .. } = self;
        let before = offsets.len();
        offsets.retain(|&offset| {
            let object = usize::try_from(offset)
                .ok()
                .and_then(|at| bytes.get_mut(at..at.checked_add(OBJECT_SIZE)?));
            let Some(object) = object else {
                return true;
            };
            let word = |at: usize| i32::from_le_bytes(object[at..at + 4].try_into().unwrap());
            if word(0) as u32 != TYPE_FD || !chosen(word(8)) {
                return true;
            }
            object.fill(0);
            false
        });
        self.withheld |= offsets.len() != before;
    }

    pub(super) fn local_export(&self, offset: u64) -> bool {
        self.bytes
            .get(offset as usize..)
            .is_some_and(|bytes| bytes.starts_with(&TYPE_BINDER.to_le_bytes()))
    }

    /// A reference of the sender to an object of `recipient`, which gets its
    /// own object back.
    pub(super) fn returns(
        &self,
        offset: u64,
        sender: &Endpoint,
        recipient: &Arc<Endpoint>,
    ) -> bool {
        let word = |at: usize| {
            let at = (offset as usize).checked_add(at)?;
            let bytes = self.bytes.get(at..at.checked_add(4)?)?;
            Some(u32::from_le_bytes(bytes.try_into().unwrap()))
        };
        word(0) == Some(TYPE_HANDLE)
            && word(8)
                .and_then(|handle| sender.object(handle).ok())
                .and_then(|object| object.owner.upgrade())
                .is_some_and(|owner| Arc::ptr_eq(&owner, recipient))
    }

    pub(crate) fn file_offset(&self) -> io::Result<Option<usize>> {
        let mut file = None;
        let mut end = 0;
        for &offset in &self.offsets {
            let offset = usize::try_from(offset).map_err(|_| io::ErrorKind::InvalidInput)?;
            if offset < end || offset % 4 != 0 {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            end = offset
                .checked_add(OBJECT_SIZE)
                .ok_or(io::ErrorKind::InvalidInput)?;
            let data = self
                .bytes
                .get(offset..end)
                .ok_or(io::ErrorKind::InvalidInput)?;
            let kind = u32::from_le_bytes(data[..4].try_into().unwrap());
            match kind {
                TYPE_FD if file.is_none() => file = Some(offset),
                TYPE_BINDER | TYPE_HANDLE => {}
                _ => return Err(io::ErrorKind::Unsupported.into()),
            }
        }
        Ok(file)
    }

    pub(super) fn transfer(
        &mut self,
        sender: &Arc<Endpoint>,
        tid: i64,
        recipient: &Arc<Endpoint>,
        mut authorize: impl FnMut(bool) -> io::Result<bool>,
    ) -> io::Result<()> {
        use io::ErrorKind;
        if self.tube.is_some() {
            self.check_tube()?;
            return if authorize(true)? {
                Ok(())
            } else {
                Err(ErrorKind::PermissionDenied.into())
            };
        }
        let file = self.file_offset()?;
        if file.is_some() != self.file.is_some() {
            return Err(ErrorKind::PermissionDenied.into());
        }
        if let Some(offset) = file {
            if !authorize(true)? {
                return Err(ErrorKind::PermissionDenied.into());
            }
            // Only the receiving worker can allocate a guest descriptor number.
            self.bytes[offset + 4..offset + OBJECT_SIZE].fill(0);
        }
        let result = self.offsets.iter().try_for_each(|&offset| {
            let at = offset as usize;
            let data = &mut self.bytes[at..at + OBJECT_SIZE];
            Self::translate_object(data, sender, tid, recipient, &mut authorize).map(|handle| {
                self.references.extend(handle);
            })
        });
        if result.is_err() {
            self.references.clear();
        }
        result
    }

    fn translate_object(
        data: &mut [u8],
        sender: &Arc<Endpoint>,
        tid: i64,
        recipient: &Arc<Endpoint>,
        authorize: &mut impl FnMut(bool) -> io::Result<bool>,
    ) -> io::Result<Option<BufferReference>> {
        use io::ErrorKind;
        let word = |at| u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
        let long = |at| u64::from_le_bytes(data[at..at + 8].try_into().unwrap());
        let kind = word(0);
        if kind == TYPE_FD || (kind == TYPE_BINDER && long(8) == 0 && long(16) == 0) {
            return Ok(None);
        }
        if !authorize(false)? {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let object = match kind {
            TYPE_BINDER => sender.export(ContextNode {
                flags: word(4),
                binder: long(8),
                cookie: long(16),
            })?,
            TYPE_HANDLE => sender.object(word(8))?,
            _ => return Err(ErrorKind::Unsupported.into()),
        };
        let owner = object.owner.upgrade().ok_or(ErrorKind::NotConnected)?;
        let (kind, address, cookie, reference) = if Arc::ptr_eq(&owner, recipient) {
            (
                TYPE_BINDER,
                object.node.binder,
                object.node.cookie,
                Some(BufferReference::Local {
                    _hold: object.hold(STRONG, (kind == TYPE_BINDER).then_some(tid))?,
                }),
            )
        } else {
            let handle = recipient.import(object, (kind == TYPE_BINDER).then_some(tid))?;
            (
                TYPE_HANDLE,
                u64::from(handle),
                0,
                Some(BufferReference::Imported(Arc::downgrade(recipient), handle)),
            )
        };
        data[..4].copy_from_slice(&kind.to_le_bytes());
        data[8..16].copy_from_slice(&address.to_le_bytes());
        data[16..].copy_from_slice(&cookie.to_le_bytes());
        Ok(reference)
    }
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

impl Message {
    fn destination(&self) -> Option<&Weak<()>> {
        match self {
            Self::Reply { destination, .. } | Self::Dead(_, destination) => Some(destination),
            Self::Call(call) => call.return_to.as_ref(),
            _ => None,
        }
    }
}

struct Inbox {
    // One read end shared by the current cohort. Dropping the sole writer
    // signals EOF to every reader, even if it has not started waiting yet.
    wake: Option<(Arc<File>, OwnedFd)>,
    alive: bool,
    messages: VecDeque<Message>,
}

impl Inbox {
    /// One-way calls have their own space, so a burst of them never refuses a
    /// reply or a call that somebody waits for.
    fn admits(&self, message: &Message) -> bool {
        let oneway = |item: &&Incoming| item.flags & ONE_WAY != 0;
        let control = |item: &Message| {
            matches!(
                item,
                Message::Death(_) | Message::DeathCleared(_) | Message::NodeWork(_, _)
            )
        };
        let nested = match message {
            _ if control(message) => return true,
            Message::Call(call) if oneway(&call) => {
                let size = |parcel: &Parcel| parcel.bytes.len() + 8 * parcel.offsets.len();
                let (mut count, mut files, mut bytes) = (1, 0, size(&call.parcel));
                files += usize::from(call.parcel.file.is_some());
                for item in &self.messages {
                    if let Message::Call(item) = item
                        && oneway(&item)
                    {
                        count += 1;
                        files += usize::from(item.parcel.file.is_some());
                        bytes += size(&item.parcel);
                    }
                }
                return count <= MAX_ASYNC
                    && bytes <= ASYNC_SPACE
                    && (call.parcel.file.is_none() || files <= MAX_ASYNC_FILES);
            }
            Message::Call(call) => call.return_to.is_some(),
            _ => true,
        };
        let waiting = self
            .messages
            .iter()
            .filter(|item| !control(item) && !matches!(item, Message::Call(call) if oneway(&call)))
            .count();
        waiting < if nested { 24 } else { 8 }
    }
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

impl Endpoint {
    pub fn new(
        pid: u32,
        principal: FixturePrincipal,
        notification: Option<[OwnedFd; 2]>,
    ) -> Arc<Self> {
        Arc::new(Self {
            pid,
            principal,
            inbox: Mutex::new(Inbox {
                wake: None,
                alive: true,
                messages: VecDeque::new(),
            }),
            changed: Condvar::new(),
            notification,
            looper: AtomicBool::new(false),
            objects: Mutex::new(Objects::default()),
        })
    }

    pub(super) fn mark_looper_entered(&self) {
        self.looper.store(true, Ordering::Release);
    }

    pub(super) fn has_active_looper(&self) -> bool {
        self.notification.is_some() && self.looper.load(Ordering::Acquire)
    }

    fn export(self: &Arc<Self>, node: ContextNode) -> io::Result<Arc<Object>> {
        use io::ErrorKind;
        if node.binder == 0 {
            return Err(ErrorKind::InvalidInput.into());
        }
        let mut objects = self.objects.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(object) = objects.exported.get(&node.binder)
            && !(Arc::strong_count(object) == 1
                && object.refs.lock().unwrap_or_else(|e| e.into_inner()).idle())
        {
            if object.node.cookie != node.cookie {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            return Ok(object.clone());
        }
        if objects.exported.len() >= MAX_OBJECTS {
            objects.exported.retain(|_, obj| {
                Arc::strong_count(obj) != 1
                    || !obj.refs.lock().unwrap_or_else(|e| e.into_inner()).idle()
            });
        }
        if objects.exported.len() >= MAX_OBJECTS {
            return Err(ErrorKind::WouldBlock.into());
        }
        let object = Arc::new(Object {
            owner: Arc::downgrade(self),
            node,
            death: Mutex::default(),
            refs: Mutex::default(),
        });
        objects.exported.insert(node.binder, Arc::clone(&object));
        Ok(object)
    }

    fn import(&self, object: Arc<Object>, tid: Option<i64>) -> io::Result<u32> {
        let mut objects = self.objects.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((&handle, reference)) = objects
            .imported
            .iter_mut()
            .find(|(_, old)| Arc::ptr_eq(&old.object, &object))
        {
            if reference.strong_hold.is_none() {
                reference.strong_hold = Some(object.hold(STRONG, tid)?);
            }
            reference.parcels = reference
                .parcels
                .checked_add(1)
                .ok_or(io::ErrorKind::WouldBlock)?;
            return Ok(handle);
        }
        if objects.imported.len() >= MAX_OBJECTS {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let handle = objects
            .last_handle
            .checked_add(1)
            .ok_or(io::ErrorKind::WouldBlock)?;
        objects.last_handle = handle;
        objects.imported.insert(
            handle,
            Reference {
                strong_hold: Some(object.hold(STRONG, tid)?),
                _weak_hold: object.hold(WEAK, tid)?,
                object,
                parcels: 1,
                strong: 0,
                weak: 0,
            },
        );
        Ok(handle)
    }

    pub(super) fn object(&self, handle: u32) -> io::Result<Arc<Object>> {
        self.objects
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .imported
            .get(&handle)
            .filter(|r| r.strong != 0 || r.parcels != 0)
            .map(|reference| Arc::clone(&reference.object))
            .ok_or(io::ErrorKind::InvalidInput.into())
    }

    /// Borrow the translated reference while the in-flight registration
    /// still owns its parcel. An extra strong reference, even a transient
    /// one, could change the result of export or retire on another thread.
    pub(super) fn offered_object(&self, parcel: &Parcel, offset: usize) -> Option<Weak<Object>> {
        let data = parcel.bytes.get(offset..)?.get(..OBJECT_SIZE)?;
        if !data.starts_with(&TYPE_HANDLE.to_le_bytes()) {
            return None;
        }
        let handle = u32::from_le_bytes(data[8..12].try_into().ok()?);
        let objects = self.objects.lock().ok()?;
        let reference = objects.imported.get(&handle)?;
        (reference.parcels != 0).then(|| Arc::downgrade(&reference.object))
    }

    /// Remove an export. Without `force` only one that nobody holds or is
    /// about to hold, so its owner can account for it. Its holders see it die.
    pub(super) fn retire(&self, binder: u64, force: bool) -> bool {
        let object = loop {
            let mut objects = self.objects.lock().unwrap_or_else(|e| e.into_inner());
            let Some(object) = objects.exported.get(&binder) else {
                return true;
            };
            if !force && !object.refs.lock().unwrap_or_else(|e| e.into_inner()).idle() {
                return false;
            }
            if force || Arc::strong_count(object) == 1 {
                break objects.exported.remove(&binder);
            }
            // Another thread is between finding the node and holding it, or
            // has just let it go. Neither lasts.
            drop(objects);
            std::thread::yield_now();
        };
        if let Some(object) = object {
            object.mark_dead();
        }
        true
    }

    pub(super) fn acknowledge(&self, binder: u64, cookie: u64, kind: u8) -> io::Result<()> {
        let objects = self.objects.lock().unwrap_or_else(|e| e.into_inner());
        objects
            .exported
            .get(&binder)
            .filter(|o| o.node.cookie == cookie)
            .ok_or(io::ErrorKind::InvalidInput)?
            .acknowledge(kind)
    }

    pub(super) fn change_reference(&self, handle: u32, operation: u8) -> io::Result<()> {
        if handle == 0 {
            return Ok(()); // The context reference is bound to the domain.
        }
        self.update(handle, |reference| {
            if operation == 2 && reference.strong_hold.is_none() {
                reference.strong_hold = Some(
                    reference
                        .object
                        .hold(STRONG, None)
                        .map_err(|error| error.kind())?,
                );
            }
            let value = match operation {
                1 | 4 => &mut reference.weak,
                2 | 3 => &mut reference.strong,
                _ => return Err(io::ErrorKind::InvalidInput),
            };
            *value = match operation {
                1 | 2 => value.checked_add(1),
                _ => value.checked_sub(1),
            }
            .ok_or(io::ErrorKind::InvalidInput)?;
            Ok(())
        })
    }

    pub(super) fn watch_death(self: &Arc<Self>, handle: u32, cookie: u64) -> io::Result<()> {
        let object = self.object(handle)?;
        let subscription = Arc::new(DeathSubscription {
            subscriber: Arc::downgrade(self),
            handle,
            cookie,
            state: Mutex::new(DeathState::Watching),
        });
        {
            let mut objects = self.objects.lock().unwrap_or_else(|e| e.into_inner());
            if objects.subscriptions.len() >= MAX_OBJECTS {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            if objects.subscriptions.contains_key(&cookie) {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            objects.subscriptions.insert(cookie, subscription.clone());
        }
        if let Err(error) = object.watch(&subscription) {
            self.forget_watch(cookie);
            return Err(error);
        }
        Ok(())
    }

    pub(super) fn update_watch(&self, handle: Option<u32>, cookie: u64) -> io::Result<()> {
        let subscription = self
            .objects
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .subscriptions
            .get(&cookie)
            .cloned()
            .ok_or(io::ErrorKind::InvalidInput)?;
        if handle.is_some_and(|handle| handle != subscription.handle) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut state = subscription.state.lock().unwrap_or_else(|e| e.into_inner());
        *state = match (handle, *state) {
            (Some(_), DeathState::Delivered { clearing: false }) => {
                DeathState::Delivered { clearing: true }
            }
            (None, DeathState::Delivered { clearing: false }) => DeathState::Acknowledged,
            (None, DeathState::Delivered { clearing: true })
            | (Some(_), DeathState::Watching | DeathState::Acknowledged) => {
                self.post(Message::DeathCleared(cookie))?;
                DeathState::Cleared
            }
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        };
        Ok(())
    }

    pub(super) fn forget_watch(&self, cookie: u64) {
        self.objects
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .subscriptions
            .remove(&cookie);
    }

    pub(super) fn revoke_exports(&self) {
        let exported = {
            let mut objects = self.objects.lock().unwrap_or_else(|e| e.into_inner());
            objects.subscriptions.clear();
            objects.imported.clear();
            std::mem::take(&mut objects.exported)
        };
        for object in exported.values() {
            object.mark_dead();
        }
    }

    fn update(
        &self,
        handle: u32,
        change: impl FnOnce(&mut Reference) -> Result<(), io::ErrorKind>,
    ) -> io::Result<()> {
        let mut objects = self.objects.lock().unwrap_or_else(|e| e.into_inner());
        let reference = objects
            .imported
            .get_mut(&handle)
            .ok_or(io::ErrorKind::InvalidInput)?;
        change(reference)?;
        if reference.strong == 0 && reference.parcels == 0 {
            reference.strong_hold = None;
        }
        if reference.strong == 0 && reference.weak == 0 && reference.parcels == 0 {
            objects.imported.remove(&handle);
        }
        Ok(())
    }

    // Remove replies already queued when their caller unwinds. Drop the Parcels
    // outside the inbox lock, as releasing their nodes can enqueue more work.
    pub(super) fn cancel_thread(&self, tid: i64) -> io::Result<Vec<Message>> {
        let mut inbox = self.inbox.lock().unwrap_or_else(|e| e.into_inner());
        let was_empty = inbox.messages.is_empty();
        let mut cancelled = Vec::new();
        let mut retained = VecDeque::new();
        while let Some(message) = inbox.messages.pop_front() {
            if message
                .destination()
                .is_some_and(|route| route.strong_count() == 0)
            {
                cancelled.push(message);
            } else {
                retained.push_back(message);
            }
        }
        inbox.messages = retained;
        if !was_empty
            && inbox.messages.is_empty()
            && let Some([read, _]) = &self.notification
            && let Err(error) = read_marker(read.as_fd())
        {
            drop(inbox);
            return Err(error);
        }
        // An exporter must process its first acquisition before discarding its
        // outgoing Parcel. Revoke the channel if that delivery was abandoned.
        if inbox
            .messages
            .iter()
            .any(|msg| matches!(msg, Message::NodeWork(_, Some(owner)) if *owner == tid))
        {
            drop(inbox);
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(cancelled)
    }

    pub fn post(&self, message: Message) -> io::Result<()> {
        let mut inbox = self.inbox.lock().unwrap_or_else(|e| e.into_inner());
        if !inbox.alive {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        if message
            .destination()
            .is_some_and(|route| route.strong_count() == 0)
        {
            if matches!(message, Message::Reply { .. } | Message::Dead(..)) {
                // A thread can exit while the reply's objects are being translated.
                // Consume the completed reply; no later thread can receive it.
                return Ok(());
            }
            return Err(io::ErrorKind::NotConnected.into());
        }
        if !inbox.admits(&message) {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        if inbox.messages.is_empty()
            && let Some([_, write]) = &self.notification
        {
            write_marker(write.as_fd())?;
        }
        inbox.messages.push_back(message);
        inbox.wake = None;
        self.changed.notify_one();
        Ok(())
    }

    pub(super) fn wake_readers(&self) {
        self.inbox.lock().unwrap_or_else(|e| e.into_inner()).wake = None;
    }

    #[cfg(test)]
    fn take(&self, wait: bool, eligible: impl Fn(&Message) -> bool) -> io::Result<Option<Message>> {
        self.receive(wait, None, eligible)
    }

    pub(super) fn receive(
        &self,
        wait: bool,
        external: Option<&mut Option<Arc<File>>>,
        eligible: impl Fn(&Message) -> bool,
    ) -> io::Result<Option<Message>> {
        let mut inbox = self.inbox.lock().unwrap_or_else(|e| e.into_inner());
        if wait {
            if external.is_none() {
                (inbox, _) = self
                    .changed
                    .wait_timeout_while(inbox, Duration::from_millis(5), |state| {
                        state.alive && !state.messages.iter().any(&eligible)
                    })
                    .unwrap_or_else(|e| e.into_inner());
            } else if !inbox.alive {
                return Err(io::ErrorKind::NotConnected.into());
            }
        }
        // Search only after any Condvar unlock. An external waiter can select
        // work or arm its wake descriptor under this same uninterrupted guard.
        let Some(index) = inbox.messages.iter().position(eligible) else {
            if wait && let Some(reader) = external {
                if inbox.wake.is_none() {
                    let [read, write] =
                        crate::platforms::fd_events::pipe(false).map_err(io::Error::from)?;
                    inbox.wake = Some((Arc::new(read.into()), write));
                }
                *reader = inbox.wake.as_ref().map(|(fd, _)| fd.clone());
            }
            return Ok(None);
        };
        let message = inbox.messages.remove(index);
        if inbox.messages.is_empty()
            && let Some([read, _]) = &self.notification
            && let Err(error) = read_marker(read.as_fd())
        {
            // Releasing a local pin can post NodeWork to this same inbox.
            drop(inbox);
            return Err(error);
        }
        Ok(message)
    }

    pub fn drain(&self, closing: bool) -> VecDeque<Message> {
        let mut inbox = self.inbox.lock().unwrap_or_else(|e| e.into_inner());
        let was_empty = inbox.messages.is_empty();
        inbox.wake = None;
        let mut drained = std::mem::take(&mut inbox.messages);
        if closing {
            inbox.alive = false;
            self.changed.notify_all();
        } else {
            // Releasing the context lease does not disconnect the exporting process.
            (inbox.messages, drained) = drained.into_iter().partition(|message| {
                matches!(
                    message,
                    Message::NodeWork(..) | Message::Death(_) | Message::DeathCleared(_)
                )
            });
        }
        if !was_empty
            && inbox.messages.is_empty()
            && let Some([read, _]) = &self.notification
        {
            let _ = read_marker(read.as_fd());
        }
        drained
    }
}

pub(crate) const ONE_WAY: u32 = 0x01;
pub(crate) const STATUS_CODE: u32 = 0x08;
/// `android::FAILED_TRANSACTION`, for the client of a call or reply that failed.
pub(crate) const FAILED_TRANSACTION: i32 = i32::MIN + 2;
pub(crate) const ACCEPT_FDS: u32 = 0x10;

pub(crate) fn valid_transaction_flags(flags: u32, reply: bool) -> bool {
    // The Android Java receiver interprets FLAG_COLLECT_NOTED_APP_OPS.
    // It travels with a request and never changes the authority checks.
    const COLLECT_NOTED_APP_OPS: u32 = 0x02;
    let allowed = if reply {
        ACCEPT_FDS | STATUS_CODE
    } else {
        ONE_WAY | COLLECT_NOTED_APP_OPS | ACCEPT_FDS | CLEAR_BUF
    };
    flags & !allowed == 0
}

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

pub(super) fn read_payload(mut stream: impl Read) -> io::Result<Vec<u8>> {
    let mut size = [0; 4];
    stream.read_exact(&mut size)?;
    let size = usize::try_from(u32::from_le_bytes(size)).map_err(|_| io::ErrorKind::InvalidData)?;
    if size > MAX_PARCEL {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; size];
    if let Err(error) = stream.read_exact(&mut bytes) {
        wipe(&mut bytes);
        return Err(error);
    }
    Ok(bytes)
}

pub(super) fn payload_len(bytes: &[u8]) -> io::Result<u32> {
    if bytes.len() > MAX_PARCEL {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    u32::try_from(bytes.len()).map_err(|_| io::ErrorKind::InvalidInput.into())
}

fn write_body(mut stream: impl Write, bytes: &[u8], len: u32) -> io::Result<()> {
    stream.write_all(&len.to_le_bytes())?;
    stream.write_all(bytes)
}

#[cfg(test)]
pub(super) fn write_payload(stream: impl Write, bytes: &[u8]) -> io::Result<()> {
    write_body(stream, bytes, payload_len(bytes)?)
}

pub(super) fn read_parcel(mut stream: &UnixStream, flags: u32) -> io::Result<Parcel> {
    let mut header = [0; 2];
    stream.read_exact(&mut header)?;
    let count = usize::from(header[0]);
    if count > MAX_OFFSETS {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut offsets = Vec::with_capacity(count);
    for _ in 0..count {
        let mut offset = [0; 8];
        stream.read_exact(&mut offset)?;
        offsets.push(u64::from_le_bytes(offset));
    }
    let mut parcel = Parcel::new(read_payload(stream)?, offsets);
    parcel.clear = flags & CLEAR_BUF != 0;
    parcel.file = match header[1] {
        9 => {
            let mut pid = [0; 4];
            stream.read_exact(&mut pid)?;
            let file = unix_rights::receive_marked_descriptor(stream.as_fd())?;
            if pid == [0; 4]
                || parcel.file_offset()? != Some(12)
                || parcel.bytes.len() != 36
                || parcel.bytes[..12] != [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]
                || !crate::platforms::memory::file::writable_shm(&file, 16384)?
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            parcel.region = Some(SharedRegion::Profile(u32::from_le_bytes(pid)));
            Some(Arc::new(file))
        }
        6 | 7 | 10 | 11 => {
            let mut size = [0; 8];
            stream.read_exact(&mut size)?;
            let size = u64::from_le_bytes(size);
            // SCM_RIGHTS follows the entire private envelope, including
            // the authenticated producer field in a drawing.
            let mut producer = [0; 4];
            if matches!(header[1], 7 | 11) {
                stream.read_exact(&mut producer)?;
            }
            let file = unix_rights::receive_marked_descriptor(stream.as_fd())?;
            if !crate::android::graphics_allocator::valid_buffer_size(size)
                || parcel.file_offset()?.is_none()
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            use crate::platforms::memory::file::{readonly_shm, writable_shm};
            let length = size.next_multiple_of(16384);
            if matches!(header[1], 6 | 10) {
                let reader = unix_rights::receive_marked_descriptor(stream.as_fd())?;
                if !writable_shm(&file, length)? || !readonly_shm(&reader, length)? {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                parcel.graphics_reader = Some(reader);
                parcel.region = Some(SharedRegion::Graphics(size));
            } else {
                if !readonly_shm(&file, length)? {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                parcel.region = Some(SharedRegion::Drawing(size, u32::from_le_bytes(producer)));
            }
            if matches!(header[1], 10 | 11) {
                use std::os::unix::fs::FileTypeExt;
                let credit = unix_rights::receive_marked_descriptor(stream.as_fd())?;
                if !credit.metadata()?.file_type().is_socket() {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                parcel.graphics_credit = Some(Arc::new(credit));
            }
            Some(Arc::new(file))
        }
        5 => {
            use std::os::unix::fs::FileTypeExt;
            let file = unix_rights::receive_marked_descriptor(stream.as_fd())?;
            if !file.metadata()?.file_type().is_socket() || parcel.file_offset()?.is_none() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            parcel.input_channel = true;
            Some(Arc::new(file))
        }
        12 | 14 => {
            let file = unix_rights::receive_marked_descriptor(stream.as_fd())?;
            if !file.metadata()?.is_file() || parcel.file_offset()?.is_none() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            parcel.document = true;
            parcel.write_only = header[1] == 14;
            Some(Arc::new(file))
        }
        15 => {
            let file = unix_rights::receive_marked_file(stream.as_fd())?;
            if parcel.file_offset()?.is_none() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            parcel.provided = true;
            Some(Arc::new(file))
        }
        16 => {
            use std::os::unix::fs::FileTypeExt;
            let file = unix_rights::receive_marked_descriptor(stream.as_fd())?;
            let kind = file.metadata()?.file_type();
            if !(kind.is_file() || kind.is_fifo()) || parcel.file_offset()?.is_none() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            parcel.shared = true;
            Some(Arc::new(file))
        }
        17 => {
            use std::os::unix::fs::FileTypeExt;
            let socket = unix_rights::receive_marked_descriptor(stream.as_fd())?;
            if !socket.metadata()?.file_type().is_socket() || parcel.file_offset()?.is_none() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            parcel.bridge = true;
            Some(Arc::new(socket))
        }
        13 if parcel.file_offset()?.is_none() => {
            parcel.withheld = true;
            None
        }
        3 => {
            use std::os::unix::fs::FileTypeExt;
            parcel.check_tube()?;
            let socket = || -> io::Result<File> {
                let file = unix_rights::receive_marked_descriptor(stream.as_fd())?;
                if !file.metadata()?.file_type().is_socket() {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                Ok(file)
            };
            parcel.tube = Some([socket()?, socket()?]);
            None
        }
        // Private transport only. A reply has no Linux TF_CLEAR_BUF flag.
        // This tag confers no authority and cannot carry objects or files.
        8 if count == 0 => {
            parcel.clear = true;
            None
        }
        0 => None,
        4 => {
            let mut name = [0; 36];
            stream.read_exact(&mut name)?;
            let memory = unix_rights::receive_marked_descriptor(stream.as_fd())?;
            if !crate::platforms::memory::file::readonly_shm(&memory, 16384)? {
                return Err(io::ErrorKind::InvalidData.into());
            }
            parcel.region = Some(SharedRegion::Settings(name));
            Some(Arc::new(memory))
        }
        2 => {
            let mut length = [0; 8];
            stream.read_exact(&mut length)?;
            let length = u64::from_le_bytes(length);
            let memory = unix_rights::receive_marked_descriptor(stream.as_fd())?;
            parcel.region = Some(SharedRegion::fonts(&memory, length)?);
            Some(Arc::new(memory))
        }
        1 => Some(Arc::new(
            unix_rights::receive_marked_file(stream.as_fd())
                .map_err(|_| io::ErrorKind::InvalidData)?,
        )),
        _ => return Err(io::ErrorKind::InvalidData.into()),
    };
    Ok(parcel)
}

#[cfg(test)]
pub(super) fn write_parcel(stream: impl Write, parcel: &Parcel) -> io::Result<()> {
    encode_parcel(parcel, |_| stream)
}

fn parcel_kind(parcel: &Parcel) -> io::Result<u8> {
    if matches!(parcel.region, Some(SharedRegion::Graphics(_))) != parcel.graphics_reader.is_some()
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if parcel.graphics_credit.is_some()
        && !matches!(
            parcel.region,
            Some(SharedRegion::Graphics(_) | SharedRegion::Drawing(..))
        )
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let file_kind = if parcel.input_channel {
        Some(5)
    } else if parcel.document {
        Some(if parcel.write_only { 14 } else { 12 })
    } else if parcel.provided {
        Some(15)
    } else if parcel.bridge {
        Some(17)
    } else if parcel.shared {
        Some(16)
    } else {
        None
    };
    let kind = if let Some(kind) = file_kind {
        if parcel.file.is_none() || parcel.region.is_some() || parcel.tube.is_some() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        kind
    } else if parcel.withheld {
        if parcel.file.is_some() || parcel.region.is_some() || parcel.tube.is_some() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        13
    } else if parcel.tube.is_some() {
        parcel.check_tube()?;
        3
    } else {
        match (parcel.file.is_some(), parcel.region) {
            (false, None) if parcel.clear && parcel.offsets.is_empty() => 8,
            (false, None) => 0,
            (true, None) => 1,
            (true, Some(SharedRegion::Graphics(_))) => {
                if parcel.graphics_credit.is_some() {
                    10
                } else {
                    6
                }
            }
            (true, Some(SharedRegion::Drawing(..))) => {
                if parcel.graphics_credit.is_some() {
                    11
                } else {
                    7
                }
            }
            (true, Some(SharedRegion::Fonts(_))) => 2,
            (true, Some(SharedRegion::Profile(_))) => 9,
            (true, Some(SharedRegion::Settings(_))) => 4,
            (false, Some(_)) => return Err(io::ErrorKind::InvalidInput.into()),
        }
    };
    Ok(kind)
}

/// Finish local validation before the consumer can emit even the outer
/// transaction header. Metadata stays on the stack for this one call.
pub(super) fn with_layout(
    parcel: &Parcel,
    emit: impl FnOnce(&[u8], u32, [&[u8]; 2]) -> io::Result<()>,
) -> io::Result<()> {
    let len = payload_len(&parcel.bytes)?;
    if parcel.offsets.len() > MAX_OFFSETS {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let header = [parcel.offsets.len() as u8, parcel_kind(parcel)?];
    // Count the same little-endian slices that will follow the payload.
    let wide;
    let word;
    let suffix: [&[u8]; 2] = match &parcel.region {
        Some(SharedRegion::Graphics(size) | SharedRegion::Fonts(size)) => {
            wide = size.to_le_bytes();
            [&wide, &[]]
        }
        Some(SharedRegion::Drawing(size, producer)) => {
            wide = size.to_le_bytes();
            word = producer.to_le_bytes();
            [&wide, &word]
        }
        Some(SharedRegion::Profile(pid)) => {
            word = pid.to_le_bytes();
            [&word, &[]]
        }
        Some(SharedRegion::Settings(name)) => [name, &[]],
        None => [&[], &[]],
    };
    if parcel.offsets.is_empty() {
        return emit(&header, len, suffix);
    }
    let mut table = [0; 2 + MAX_OFFSETS * size_of::<u64>()];
    let table = &mut table[..2 + parcel.offsets.len() * size_of::<u64>()];
    table[..2].copy_from_slice(&header);
    for (slot, offset) in table[2..].chunks_exact_mut(8).zip(&parcel.offsets) {
        slot.copy_from_slice(&offset.to_le_bytes());
    }
    emit(table, len, suffix)
}

/// Complete a frame fragment while its caller holds the stream direction.
/// Advancing by bytes, even across slice boundaries, prevents a short write
/// from duplicating data or letting a rights marker overtake the frame.
pub(super) fn write_parts(mut stream: impl Write, parts: &mut [io::IoSlice<'_>]) -> io::Result<()> {
    let mut remaining = parts;
    while !remaining.is_empty() {
        match stream.write_vectored(remaining) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => io::IoSlice::advance_slices(&mut remaining, n),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// The client reserves its exact frame before copying any bytes. The broker
/// uses the same layout but submits borrowed slices instead of building a Vec.
pub(super) fn encode_parcel<W: Write>(
    parcel: &Parcel,
    output: impl FnOnce(usize) -> W,
) -> io::Result<()> {
    with_layout(parcel, |header, len, suffix| {
        let size = header.len()
            + size_of::<u32>()
            + parcel.bytes.len()
            + suffix[0].len()
            + suffix[1].len();
        let mut stream = output(size);
        stream.write_all(header)?;
        write_body(&mut stream, &parcel.bytes, len)?;
        for part in suffix {
            if !part.is_empty() {
                stream.write_all(part)?;
            }
        }
        Ok(())
    })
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
