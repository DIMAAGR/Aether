//! Signal every peer before joining a partially started conversation.
use super::*;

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
            crate::platforms::unix_stream::retire(stream);
        }
        // Both ends of this pair stay here and neither is ever half closed.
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

    pub(super) fn table(&self) -> MutexGuard<'_, Table> {
        self.table.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn tell(&self, kind: u8, target: u32, count: u32) -> io::Result<()> {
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

    pub(super) fn unpin(&self, handle: u32, died: bool) -> io::Result<()> {
        let cookie = u64::from(handle);
        if died {
            self.domain.death_notification(false, None, cookie)?;
        }
        self.domain
            .death_notification(false, Some(handle), cookie)?;
        self.domain.change_reference(handle, RELEASE)
    }

    pub(super) fn pin(&self, table: &mut Table, handle: u32) -> io::Result<()> {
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
}
