//! Queue ownership ends outside the lock: dropping a reference can post back.
use super::*;

impl Message {
    pub(super) fn destination(&self) -> Option<&Weak<()>> {
        match self {
            Self::Reply { destination, .. } | Self::Dead(_, destination) => Some(destination),
            Self::Call(call) => call.return_to.as_ref(),
            _ => None,
        }
    }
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

impl Endpoint {
    // Remove replies already queued when their caller unwinds. Drop the Parcels
    // outside the inbox lock, as releasing their nodes can enqueue more work.
    pub(in super::super) fn cancel_thread(&self, tid: i64) -> io::Result<Vec<Message>> {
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

    pub(in super::super) fn wake_readers(&self) {
        self.inbox.lock().unwrap_or_else(|e| e.into_inner()).wake = None;
    }

    pub(in super::super) fn receive(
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
