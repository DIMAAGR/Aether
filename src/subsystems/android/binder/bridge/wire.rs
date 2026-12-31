//! A frame binds its lengths and descriptor marker to this exact byte sequence.
use super::*;

impl Frame {
    pub(super) fn plain(kind: u8, target: u32, code: u32) -> Self {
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

    pub(super) fn status(status: i32) -> Self {
        Self {
            flags: STATUS_CODE,
            bytes: status.to_le_bytes().to_vec(),
            ..Self::plain(REPLY, 0, 0)
        }
    }

    /// Whether it carries an object back to its own side.
    pub(super) fn returns(&self) -> bool {
        self.offsets.iter().any(|&offset| {
            (self.bytes.get(offset as usize..))
                .is_some_and(|object| object.first_chunk() == Some(&TYPE_HANDLE.to_le_bytes()))
        })
    }

    /// Each pair has one writer per direction. The control stream instead
    /// relies on the lock in tell. Keep that ownership across short writes
    /// so a rights marker can never overtake the last byte of its frame.
    pub(super) fn write(&self, stream: &UnixStream) -> io::Result<()> {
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
        write_parts(stream, &mut parts)?;
        match &self.file {
            Some(file) => unix_rights::send_marked_file(stream.as_fd(), file),
            None => Ok(()),
        }
    }

    pub(super) fn read(mut stream: &UnixStream) -> io::Result<Self> {
        use crate::shared::codecs::binary::little_endian::u32_at;
        let mut head = [0; HEADER];
        stream.read_exact(&mut head)?;
        let word = |at| u32_at(&head, at);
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

/// Read and rewrite one object. The other side submits the result as it is.
pub(super) fn object(bytes: &mut [u8], offset: u64) -> io::Result<&mut [u8]> {
    usize::try_from(offset)
        .ok()
        .and_then(|at| bytes.get_mut(at..at.checked_add(OBJECT)?))
        .ok_or(ErrorKind::InvalidData.into())
}
