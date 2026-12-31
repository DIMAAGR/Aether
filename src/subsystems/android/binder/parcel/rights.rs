//! Authorize the descriptor before translating any object, regardless of its offset.
use super::*;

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

    pub(in super::super) fn has_reply_objects(&self) -> bool {
        !self.offsets.is_empty()
            || self.file.is_some()
            || self.region.is_some()
            || self.tube.is_some()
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

    pub(in super::super) fn pin_target(&mut self, object: &Arc<Object>) -> io::Result<()> {
        self.references.push(BufferReference::Local {
            _hold: object.hold(STRONG, None)?,
        });
        Ok(())
    }

    // IWindowSession.addToDisplayAsUser: no exception, add result, typed
    // InputChannel, initialization marker, then the inline InputChannelCore.
    // Validate before object translation. A name alone conveys no authority.
    pub(crate) fn window_channel(&self) -> io::Result<bool> {
        let mut r = super::super::wire::Reader::new(&self.bytes);
        if r.i32()? != 0 || r.i32()? < 0 || r.i32()? != 1 || r.i32()? != 1 {
            return Ok(false);
        }
        let size = usize::try_from(r.i32()?).map_err(|_| io::ErrorKind::InvalidData)?;
        let mut core = super::super::wire::Reader::new(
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

    pub(in super::super) fn local_export(&self, offset: u64) -> bool {
        self.bytes
            .get(offset as usize..)
            .is_some_and(|bytes| bytes.starts_with(&TYPE_BINDER.to_le_bytes()))
    }

    /// A reference of the sender to an object of `recipient`, which gets its
    /// own object back.
    pub(in super::super) fn returns(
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
        use crate::shared::codecs::binary::little_endian::u32_at;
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
            let kind = u32_at(data, 0);
            match kind {
                TYPE_FD if file.is_none() => file = Some(offset),
                TYPE_BINDER | TYPE_HANDLE => {}
                _ => return Err(io::ErrorKind::Unsupported.into()),
            }
        }
        Ok(file)
    }

    pub(in super::super) fn transfer(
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
        use crate::shared::codecs::binary::little_endian::{u32_at, u64_at};
        let word = |at| u32_at(data, at);
        let long = |at| u64_at(data, at);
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
