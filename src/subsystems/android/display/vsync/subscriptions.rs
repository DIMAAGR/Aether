//! A subscription owns its reservation until the worker exits, including revocation.
use super::cadence::{event, monotonic_ns};
use super::*;

impl Drop for Connection {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Relaxed);
    }
}

impl Drop for BitTubeSender {
    fn drop(&mut self) {
        let _ = self.0.shutdown(std::net::Shutdown::Write);
    }
}

impl Events {
    pub(in super::super) fn new(view: &super::super::DisplayView) -> io::Result<Self> {
        use std::os::fd::OwnedFd;
        let config = view.configuration().ok_or(ErrorKind::NotConnected)?;
        let revoked = view
            .disconnection
            .upgrade()
            .ok_or(ErrorKind::NotConnected)?
            .try_clone()?;
        let count = view
            .vsync_connections
            .upgrade()
            .ok_or(ErrorKind::NotConnected)?;
        let (rx, tx) = UnixStream::pair()?;
        let sender = PacketStream::new(tx.try_clone()?)?;
        let control = connect(
            revoked,
            view.lifetime.clone(),
            config.refresh,
            &count,
            Some(BitTubeSender(sender)),
        )?;
        Ok(Self {
            control: Connected::new(control)?,
            pair: Some([rx, tx].map(|s| File::from(OwnedFd::from(s)))),
        })
    }

    pub(in super::super) fn steal(&mut self) -> Option<[File; 2]> {
        self.pair.take()
    }

    pub(in super::super) fn request(&self) -> io::Result<()> {
        match self.control.send(&[REQUEST_NEXT])? {
            1 => Ok(()),
            _ => Err(ErrorKind::BrokenPipe.into()),
        }
    }
}

pub(in super::super) fn connect(
    revoked: File,
    lifetime: Weak<DisplayLifetime>,
    refresh: Refresh,
    connections: &Arc<AtomicUsize>,
    tube: Option<BitTubeSender>,
) -> io::Result<UnixStream> {
    let owner = lifetime.upgrade().ok_or(ErrorKind::NotConnected)?;
    let mut live = owner.lock().unwrap_or_else(|error| error.into_inner());
    if live.writer.is_none() {
        return Err(ErrorKind::NotConnected.into());
    }
    let mut collection = if let Some(collection) = &mut live.vsync_workers {
        // Limit retained completions as well as live subscriptions. Join
        // only finished workers when opening another connection.
        while let Some(index) = collection
            .workers
            .iter()
            .position(|worker| worker.is_finished())
        {
            if collection.workers.swap_remove(index).join().is_err() {
                collection.failed = true;
                return Err(io::Error::other("vsync worker"));
            }
        }
        if collection.workers.len() >= MAX_CONNECTIONS {
            return Err(ErrorKind::WouldBlock.into());
        }
        Some(live)
    } else {
        // The reference display retains its original detached workers.
        drop(live);
        None
    };
    // Keep the MSRV until AtomicUsize::try_update is available there.
    #[allow(deprecated)]
    let reserved = connections.fetch_update(Relaxed, Relaxed, |count| {
        (count < MAX_CONNECTIONS).then_some(count + 1)
    });
    reserved.map_err(|_| ErrorKind::WouldBlock)?;
    let connection = Connection(Arc::clone(connections));
    let (host, guest) = UnixStream::pair()?;
    let host = Connected::new(host)?;
    let queue = ReadQueue::new()?;
    queue.change(host.as_fd(), Some(CLIENT))?;
    queue.change(revoked.as_fd(), Some(REVOKED))?;
    let worker = std::thread::Builder::new()
        .name("android-display-vsync".into())
        .spawn(move || {
            let _connection = connection;
            let _ = serve(host, revoked, lifetime, queue, refresh, tube);
        })?;
    if let Some(live) = &mut collection {
        live.vsync_workers.as_mut().unwrap().workers.push(worker);
    }
    Ok(guest)
}

fn serve(
    host: Connected,
    revoked: File,
    lifetime: Weak<DisplayLifetime>,
    queue: ReadQueue,
    cadence: Refresh,
    tube: Option<BitTubeSender>,
) -> io::Result<()> {
    // Keep the registered descriptor alive until after the wait loop.
    let _revoked = revoked;
    let mut pending = None;
    loop {
        let timeout = if let Some(index) = pending {
            Some(Duration::from_nanos(
                cadence.deadline(index).saturating_sub(monotonic_ns()?),
            ))
        } else {
            None
        };
        let ready = match queue.wait(2, timeout) {
            Ok(ready) => ready,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if ready
            .iter()
            .any(|event| event.token == REVOKED || event.error || event.hangup)
        {
            return Ok(());
        }
        if !ready.is_empty() {
            let mut requests = [0; 64];
            let count = host.receive(&mut requests, false, false)?.count;
            if count == 0 {
                return Ok(());
            }
            if requests[..count]
                .iter()
                .any(|&request| request != REQUEST_NEXT)
            {
                return Err(ErrorKind::InvalidData.into());
            }
            if pending.is_none() {
                pending = Some(cadence.phase(monotonic_ns()?) + 1);
            }
        }
        if let Some(index) = pending {
            let current = cadence.phase(monotonic_ns()?);
            if current >= index {
                // Collapse a missed wakeup into the most recent elapsed pulse.
                let timestamp = cadence.deadline(current);
                let next = cadence.deadline(current + 1);
                let mut record = [0; 24];
                for (field, value) in record.chunks_exact_mut(8).zip([timestamp, current, next]) {
                    field.copy_from_slice(&value.to_le_bytes());
                }
                let Some(lifetime) = lifetime.upgrade() else {
                    return Ok(());
                };
                let live = lifetime.lock().unwrap_or_else(|error| error.into_inner());
                if live.writer.is_none() {
                    return Ok(());
                }
                // Serialize the nonblocking send with revocation. The queue
                // may have timed out just before the disconnect arrived.
                if let Some(sender) = &tube {
                    sender.0.try_send_record(&event(timestamp, current, next))?;
                } else if host.send(&record)? != record.len() {
                    return Err(ErrorKind::BrokenPipe.into());
                }
                pending = None;
            }
        }
    }
}
