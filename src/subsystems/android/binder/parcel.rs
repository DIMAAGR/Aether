//! Payloads da primeira transação síncrona, sem objetos ou FDs no parcel.

use super::{ContextNode, FixturePrincipal};
use crate::platforms::fd_events::{read_marker, write_marker};
use std::{
    collections::{BTreeMap, VecDeque},
    io::{self, Read, Write},
    os::fd::{AsFd, OwnedFd},
    sync::{Arc, Condvar, Mutex, Weak},
    time::Duration,
};

pub(crate) const MAX_PARCEL: usize = 1024;
const TYPE_BINDER: u32 = 0x73622a85;
const TYPE_HANDLE: u32 = 0x73682a85;
const MAX_OBJECTS: usize = 1024;

pub(crate) struct Parcel {
    pub bytes: Vec<u8>,
    pub object: Option<u64>,
    pub reference: Option<u32>,
}

pub(super) struct Object {
    pub owner: Weak<Endpoint>,
    pub node: ContextNode,
}

#[derive(Default)]
struct Objects {
    exported: BTreeMap<u64, Arc<Object>>,
    imported: BTreeMap<u32, Reference>,
    last_handle: u32,
}

struct Reference {
    object: Arc<Object>,
    parcels: u32,
    strong: u32,
    weak: u32,
}

impl Parcel {
    pub(super) fn transfer(
        &mut self,
        sender: &Arc<Endpoint>,
        recipient: &Arc<Endpoint>,
        authorize: impl FnOnce() -> io::Result<bool>,
    ) -> io::Result<()> {
        use io::ErrorKind;
        let Some(offset) = self.object else {
            return Ok(());
        };
        let offset = usize::try_from(offset).map_err(|_| ErrorKind::InvalidInput)?;
        let end = offset.checked_add(24).ok_or(ErrorKind::InvalidInput)?;
        if offset % 4 != 0 {
            return Err(ErrorKind::InvalidInput.into());
        }
        let data = self
            .bytes
            .get_mut(offset..end)
            .ok_or(ErrorKind::InvalidInput)?;
        let word = |at| u32::from_le_bytes(data[at..at + 4].try_into().expect("palavra do objeto"));
        let long =
            |at| u64::from_le_bytes(data[at..at + 8].try_into().expect("ponteiro do objeto"));
        let kind = word(0);
        if kind == TYPE_BINDER && long(8) == 0 && long(16) == 0 {
            return Ok(());
        }
        if !authorize()? {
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
        let (kind, address, cookie) = if Arc::ptr_eq(&owner, recipient) {
            (TYPE_BINDER, object.node.binder, object.node.cookie)
        } else {
            let handle = recipient.import(object)?;
            self.reference = Some(handle);
            (TYPE_HANDLE, u64::from(handle), 0)
        };
        data[..4].copy_from_slice(&kind.to_le_bytes());
        data[8..16].copy_from_slice(&address.to_le_bytes());
        data[16..].copy_from_slice(&cookie.to_le_bytes());
        Ok(())
    }
}

pub(super) struct Incoming {
    pub code: u32,
    pub flags: u32,
    pub parcel: Parcel,
    pub target: ContextNode,
    pub reply: Arc<Endpoint>,
    pub reentrant: bool,
}

pub(super) enum Message {
    Call(Incoming),
    Reply {
        sender: Arc<Endpoint>,
        parcel: Parcel,
    },
    Dead(Arc<Endpoint>),
}

struct Inbox {
    alive: bool,
    messages: VecDeque<Message>,
}

pub(super) struct Endpoint {
    pub pid: u32,
    pub principal: FixturePrincipal,
    inbox: Mutex<Inbox>,
    changed: Condvar,
    notification: Option<[OwnedFd; 2]>,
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
                alive: true,
                messages: VecDeque::new(),
            }),
            changed: Condvar::new(),
            notification,
            objects: Mutex::new(Objects::default()),
        })
    }

    fn export(self: &Arc<Self>, node: ContextNode) -> io::Result<Arc<Object>> {
        use io::ErrorKind;
        if node.binder == 0 {
            return Err(ErrorKind::InvalidInput.into());
        }
        let mut objects = self.objects.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(object) = objects.exported.get(&node.binder) {
            if object.node.cookie != node.cookie {
                return Err(ErrorKind::InvalidInput.into());
            }
            return Ok(Arc::clone(object));
        }
        if objects.exported.len() >= MAX_OBJECTS {
            return Err(ErrorKind::WouldBlock.into());
        }
        let object = Arc::new(Object {
            owner: Arc::downgrade(self),
            node,
        });
        objects.exported.insert(node.binder, Arc::clone(&object));
        Ok(object)
    }

    fn import(&self, object: Arc<Object>) -> io::Result<u32> {
        let mut objects = self.objects.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((&handle, reference)) = objects
            .imported
            .iter_mut()
            .find(|(_, old)| Arc::ptr_eq(&old.object, &object))
        {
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

    pub(super) fn drop_buffer_reference(&self, handle: Option<u32>) {
        if let Some(handle) = handle {
            let _ = self.update(handle, |reference| {
                reference.parcels = reference
                    .parcels
                    .checked_sub(1)
                    .ok_or(io::ErrorKind::InvalidInput)?;
                Ok(())
            });
        }
    }

    pub(super) fn change_reference(&self, handle: u32, operation: u8) -> io::Result<()> {
        if handle == 0 {
            return Ok(()); // The context reference is bound to the domain.
        }
        self.update(handle, |reference| {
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
        if reference.strong == 0 && reference.weak == 0 && reference.parcels == 0 {
            objects.imported.remove(&handle);
        }
        Ok(())
    }

    pub fn post(&self, message: Message) -> io::Result<()> {
        let mut inbox = self.inbox.lock().unwrap_or_else(|e| e.into_inner());
        if !inbox.alive {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        let ordinary = matches!(&message, Message::Call(call) if !call.reentrant);
        if inbox.messages.len() >= if ordinary { 8 } else { 24 } {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        if inbox.messages.is_empty()
            && let Some([_, write]) = &self.notification
        {
            write_marker(write.as_fd())?;
        }
        inbox.messages.push_back(message);
        self.changed.notify_one();
        Ok(())
    }

    pub fn take(&self, eligible: impl Fn(&Message) -> bool) -> io::Result<Option<Message>> {
        let inbox = self.inbox.lock().unwrap_or_else(|e| e.into_inner());
        let (mut inbox, _) = self
            .changed
            .wait_timeout_while(inbox, Duration::from_millis(500), |state| {
                state.alive && !state.messages.iter().any(&eligible)
            })
            .unwrap_or_else(|e| e.into_inner());
        let message = inbox
            .messages
            .iter()
            .position(eligible)
            .and_then(|index| inbox.messages.remove(index));
        if message.is_some()
            && inbox.messages.is_empty()
            && let Some([read, _]) = &self.notification
        {
            read_marker(read.as_fd())?;
        }
        Ok(message)
    }

    pub fn drain(&self, closing: bool) -> VecDeque<Message> {
        let mut inbox = self.inbox.lock().unwrap_or_else(|e| e.into_inner());
        if closing {
            inbox.alive = false;
            self.changed.notify_all();
        }
        if !inbox.messages.is_empty()
            && let Some([read, _]) = &self.notification
        {
            let _ = read_marker(read.as_fd());
        }
        std::mem::take(&mut inbox.messages)
    }
}

pub(crate) const ONE_WAY: u32 = 0x01;
pub(crate) const ACCEPT_FDS: u32 = 0x10;

pub(crate) struct ReceivedParcel {
    pub binder: u64,
    pub cookie: u64,
    pub code: u32,
    pub flags: u32,
    pub pid: u32,
    pub uid: u32,
    pub reply: bool,
    pub dead: bool,
    pub parcel: Parcel,
    pub security_context: Vec<u8>,
}

pub(super) fn read_payload(mut stream: impl Read) -> io::Result<Vec<u8>> {
    let mut size = [0; 2];
    stream.read_exact(&mut size)?;
    let size = usize::from(u16::from_le_bytes(size));
    if size > MAX_PARCEL {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; size];
    stream.read_exact(&mut bytes)?;
    Ok(bytes)
}

pub(super) fn write_payload(mut stream: impl Write, bytes: &[u8]) -> io::Result<()> {
    stream.write_all(&(bytes.len() as u16).to_le_bytes())?;
    stream.write_all(bytes)
}

pub(super) fn read_parcel(mut stream: impl Read) -> io::Result<Parcel> {
    let mut offset = [0; 8];
    stream.read_exact(&mut offset)?;
    let offset = u64::from_le_bytes(offset);
    Ok(Parcel {
        bytes: read_payload(stream)?,
        object: (offset != u64::MAX).then_some(offset),
        reference: None,
    })
}

pub(super) fn write_parcel(mut stream: impl Write, parcel: &Parcel) -> io::Result<()> {
    stream.write_all(&parcel.object.unwrap_or(u64::MAX).to_le_bytes())?;
    write_payload(stream, &parcel.bytes)
}
