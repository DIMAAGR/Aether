//! Tickets distinguish replies and callbacks even when a thread ID is reused.
use super::*;

pub(super) fn send_death(channel: &mut UnixStream, status: u8, cookie: u64) -> io::Result<()> {
    let mut frame = [0; 9];
    frame[0] = status;
    frame[1..].copy_from_slice(&cookie.to_le_bytes());
    channel.write_all(&frame)
}

pub(super) fn send_parcel_files(fd: std::os::fd::BorrowedFd<'_>, parcel: &Parcel) -> io::Result<()> {
    if let Some(file) = &parcel.file {
        unix_rights::send_marked_file(fd, file)?;
    }
    if let Some(reader) = &parcel.graphics_reader {
        unix_rights::send_marked_file(fd, reader)?;
    }
    if let Some(credit) = &parcel.graphics_credit {
        unix_rights::send_marked_file(fd, credit)?;
    }
    if let Some(pair) = &parcel.tube {
        for file in pair {
            unix_rights::send_marked_file(fd, file)?;
        }
    }
    Ok(())
}

pub(super) fn send_received(channel: &mut UnixStream, parcel: &ReceivedParcel) -> io::Result<()> {
    let mut header = [0; 33];
    header[0] = if parcel.reply { 9 } else { 8 };
    header[1..9].copy_from_slice(&parcel.binder.to_le_bytes());
    header[9..17].copy_from_slice(&parcel.cookie.to_le_bytes());
    header[17..21].copy_from_slice(&parcel.code.to_le_bytes());
    header[21..25].copy_from_slice(&parcel.pid.to_le_bytes());
    header[25..29].copy_from_slice(&parcel.uid.to_le_bytes());
    header[29..33].copy_from_slice(&parcel.flags.to_le_bytes());
    use std::io::IoSlice;
    let p = &parcel.parcel;
    let context = parcel.security_context.as_slice();
    parcel::with_layout(p, |prefix, len, suffix| {
        let size = len.to_le_bytes();
        let context_size = parcel::payload_len(context)?.to_le_bytes();
        let mut parts = [
            IoSlice::new(&header),
            IoSlice::new(prefix),
            IoSlice::new(&size),
            IoSlice::new(&p.bytes),
            IoSlice::new(suffix[0]),
            IoSlice::new(suffix[1]),
            IoSlice::new(&context_size),
            IoSlice::new(context),
        ];
        // Valid graphics readers and credits always accompany a file.
        // Without rights the context can travel in the same write. Otherwise
        // SCM_RIGHTS must separate the last parcel byte from the context size.
        if p.file.is_none() && p.tube.is_none() {
            return parcel::write_parts(channel, &mut parts);
        }
        let context_at = parts.len() - 2;
        let (message, security) = parts.split_at_mut(context_at);
        parcel::write_parts(&mut *channel, message)?;
        send_parcel_files(channel.as_fd(), p)?;
        parcel::write_parts(channel, security)
    })
}

// Reentrant work and replies follow the synchronous caller back to its own thread.
pub(super) const MAX_CHAIN_DEPTH: usize = 16;

pub(super) enum TransactionFrame {
    Inbound(Caller, bool),
    Outbound(std::sync::Arc<Endpoint>, Arc<()>),
}

impl TransactionFrame {
    pub(super) fn caller(&self) -> Option<&Caller> {
        match self {
            Self::Inbound(caller, _) => Some(caller),
            Self::Outbound(..) => None,
        }
    }
}

pub(super) fn eligible_transaction(
    current: Option<&TransactionFrame>,
    depth: usize,
    message: &Message,
) -> bool {
    use std::sync::Arc;
    match (current, message) {
        (None, Message::Call(call)) => call.return_to.is_none(),
        (None, Message::Death(_) | Message::DeathCleared(_)) => true,
        (Some(TransactionFrame::Outbound(target, ticket)), Message::Call(call)) => {
            depth < MAX_CHAIN_DEPTH
                && call
                    .return_to
                    .as_ref()
                    .is_some_and(|parent| parent.as_ptr() == Arc::as_ptr(ticket))
                && Arc::ptr_eq(target, &call.reply.endpoint)
        }
        (
            Some(TransactionFrame::Outbound(target, ticket)),
            Message::Reply {
                sender,
                destination: recipient,
                ..
            }
            | Message::Dead(sender, recipient),
        ) => recipient.as_ptr() == Arc::as_ptr(ticket) && Arc::ptr_eq(target, sender),
        _ => false,
    }
}

pub(super) fn notify_dead(
    endpoint: &std::sync::Arc<Endpoint>,
    closing: bool,
    active: impl Iterator<Item = TransactionFrame>,
) {
    notify_frames(endpoint, active);
    for message in endpoint.drain(closing) {
        notify_undelivered(endpoint, message);
    }
}

pub(super) fn notify_undelivered(endpoint: &Arc<Endpoint>, message: Message) {
    if let Message::Call(call) = message
        && call.flags & ONE_WAY == 0
    {
        let _ = call
            .reply
            .endpoint
            .post(Message::Dead(endpoint.clone(), call.reply.transaction));
    }
}

pub(super) fn notify_frames(
    endpoint: &std::sync::Arc<Endpoint>,
    active: impl Iterator<Item = TransactionFrame>,
) {
    for frame in active {
        if let TransactionFrame::Inbound(caller, _) = frame {
            let _ = caller
                .endpoint
                .post(Message::Dead(endpoint.clone(), caller.transaction));
        }
    }
}

/// A call that waited for a free pool thread past this is reported once, at
/// pickup, from the broker's own timestamps. No cost on the ordinary path.
const LATE_PICKUP: std::time::Duration = std::time::Duration::from_millis(100);

pub(super) fn late_pickup(endpoint: &Endpoint, tid: i64, call: &super::parcel::Incoming) {
    let waited = call.queued.elapsed();
    if waited >= LATE_PICKUP {
        let _ = writeln!(
            std::io::stderr(),
            "binder: entrega tardia {} ms para pid={} tid={tid} code={} de pid={} uid={} oneway={}",
            waited.as_millis(),
            endpoint.pid,
            call.code,
            call.reply.endpoint.pid,
            call.reply.endpoint.principal.uid(),
            call.flags & ONE_WAY != 0
        );
    }
}
