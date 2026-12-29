//! One window's input connection, as r1 `InputDispatcher` keeps it
//! (AET-169 G9.9.3b.3): the server end of the window's channel, the next
//! sequence number and the events still waiting for the app's `finished`.
//!
//! - Every event the dispatcher publishes waits in the queue until the app
//!   answers `finished` for its sequence. r1 consumers answer focus and
//!   touch-mode events too.
//! - A `finished` for a sequence the queue does not hold is ignored, as r1
//!   `InputDispatcher::finishDispatchCycleLocked` does.
//! - The oldest waiting event past the window's dispatching timeout makes
//!   the window unresponsive (ANR). The timeout is the 5 s the `WindowInfo`
//!   carries. The app stays alive: its gesture is canceled, new ones are
//!   dropped, and its next answers make the window responsive again.
//! - The channel is a [`PacketStream`]: Darwin has no `SOCK_SEQPACKET`, and
//!   the guest sees the other end as one through `publish_input_channel`.
#[cfg(test)]
use super::input_message::MAX_MESSAGE;
use super::input_message::{MAX_RESPONSE, Motion, Outgoing, Response};
use crate::platforms::packet_stream::PacketStream;
use std::{
    collections::VecDeque,
    io,
    time::{Duration, Instant},
};

mod delivery;
mod focus;

/// r1 `DEFAULT_INPUT_DISPATCHING_TIMEOUT`, the timeout every window gets.
pub(crate) const DISPATCHING_TIMEOUT: Duration = Duration::from_secs(5);
// A window that stops answering is unresponsive long before this many
// events wait; the bound keeps a stalled app from growing the queue.
const MAX_WAITING: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Waiting {
    seq: u32,
    sent: Instant,
}

/// What an app answered, for the dispatcher's bookkeeping.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Answer {
    /// The event `seq` is done; `latency` runs from its publication.
    Finished {
        seq: u32,
        handled: bool,
        latency: Duration,
    },
    /// A frame's graphics timeline, reported by the app for an event.
    Timeline {
        event_id: i32,
        gpu_completed_time: i64,
        present_time: i64,
    },
    /// A `finished` for no waiting event: ignored, as in r1.
    Unknown { seq: u32 },
}

pub(crate) struct Connection {
    channel: PacketStream,
    next_seq: u32,
    waiting: VecDeque<Waiting>,
    /// Numbered events the channel had no room for, as in r1.
    outbound: VecDeque<(u32, Vec<u8>)>,
    broken: bool,
    responsive: bool,
    active_motion: Option<Motion>,
    /// The app never got the start of this gesture, or got its cancel. The
    /// rest of it is not sent.
    dropped_gesture: bool,
    focused: bool,
}

impl Connection {
    #[cfg(test)]
    pub(crate) fn waiting(&self) -> usize {
        self.queued()
    }
}

#[cfg(test)]
mod tests;
