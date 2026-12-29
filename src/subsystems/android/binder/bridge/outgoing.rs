//! Translate objects on the original thread pair through callbacks and replies.
use super::*;

impl Bridge {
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
    pub(super) fn start(&self, tid: i64, stream: &UnixStream) -> io::Result<()> {
        let base = (tid as u32 - 1) * DEPTH;
        loop {
            self.forward(tid, stream, base, 0, None)?;
        }
    }

    /// Wait for calls of the other side.
    pub(super) fn answer(&self, tid: i64, stream: &UnixStream) -> io::Result<()> {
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
