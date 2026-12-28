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
use super::input_message::{MAX_MESSAGE, Motion, Outgoing, Response};
use crate::platforms::packet_stream::PacketStream;
use std::{
    collections::VecDeque,
    io,
    time::{Duration, Instant},
};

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
    pub(crate) fn new(channel: PacketStream) -> Self {
        Self {
            channel,
            next_seq: 1,
            waiting: VecDeque::new(),
            outbound: VecDeque::new(),
            broken: false,
            responsive: true,
            active_motion: None,
            dropped_gesture: false,
            focused: false,
        }
    }

    pub(super) fn initial_focus(&mut self) -> io::Result<()> {
        // A Darwin socket may accept a write after peer shutdown. Require an
        // open return path with no preloaded answer before the first event.
        match self.receive(Instant::now()) {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            Ok(None) => return Err(io::ErrorKind::BrokenPipe.into()),
            Ok(Some(_)) => return Err(io::ErrorKind::InvalidData.into()),
            Err(e) => return Err(e),
        }
        self.focus(true)
    }

    /// Sends what the person did. An app that stopped answering loses events
    /// here, never its session.
    pub(super) fn publish_local(&mut self, event: Outgoing) -> io::Result<()> {
        // A gesture and a key always get their end, within twice the bound.
        let (starts, ends) = match &event {
            Outgoing::Motion(motion) => (motion.action == 0, matches!(motion.action, 1 | 3)),
            Outgoing::Key(key) => (false, key.action == 1),
            _ => (false, false),
        };
        let motion = matches!(event, Outgoing::Motion(_));
        if starts {
            self.dropped_gesture = false;
        }
        let rest = motion && !starts && self.dropped_gesture;
        // r1 canWindowReceiveMotionLocked: a gesture never starts on an
        // unresponsive window.
        let refused = motion && !self.responsive;
        let limit = if ends { 2 * MAX_WAITING } else { MAX_WAITING };
        if rest || refused || self.queued() >= limit {
            self.dropped_gesture |= starts;
            return Ok(());
        }
        self.send(&event, Instant::now())?;
        if let Outgoing::Motion(motion) = event {
            self.active_motion = matches!(motion.action, 0 | 2).then_some(motion);
        }
        Ok(())
    }

    fn cancel_gesture(&mut self) -> io::Result<()> {
        if let Some(mut motion) = self.active_motion.take() {
            use crate::platforms::process::{Clock, clock_time};
            let (sec, ns) = clock_time(Clock::Monotonic)?;
            motion.origin.event_time = sec * 1_000_000_000 + ns;
            motion.origin.event_id = Self::dispatcher_id()?;
            motion.action = 3; // ACTION_CANCEL
            self.send(&Outgoing::Motion(motion), Instant::now())?;
        }
        Ok(())
    }

    pub(super) fn focused(&self) -> bool {
        self.focused
    }

    pub(super) fn focus(&mut self, has_focus: bool) -> io::Result<()> {
        self.focused = has_focus;
        // A continued drag must not reach a different input channel.
        if !has_focus {
            self.cancel_gesture()?;
        }
        self.publish(
            &Outgoing::Focus {
                event_id: Self::dispatcher_id()?,
                has_focus,
            },
            Instant::now(),
        )?;
        Ok(())
    }

    pub(super) fn touch_mode(&mut self, in_touch_mode: bool) -> io::Result<()> {
        self.publish(
            &Outgoing::TouchMode {
                event_id: Self::dispatcher_id()?,
                in_touch_mode,
            },
            Instant::now(),
        )?;
        Ok(())
    }

    fn dispatcher_id() -> io::Result<i32> {
        // r1 IdGenerator::Source::INPUT_DISPATCHER in the top two bits.
        let mut bytes = [0; 4];
        crate::platforms::process::entropy(&mut bytes)?;
        let event_id = (i32::from_ne_bytes(bytes) & 0x3fff_ffff) | 0x4000_0000;
        Ok(event_id)
    }

    // r1 sequence numbers start at 1 and never use 0.
    fn take_seq(&mut self) -> u32 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.checked_add(1).unwrap_or(1);
        seq
    }

    /// Sends one event and queues it until its `finished`. Refused once the
    /// connection broke or too many events wait.
    pub(crate) fn publish(&mut self, event: &Outgoing, now: Instant) -> io::Result<u32> {
        if !self.broken && self.queued() >= MAX_WAITING {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        self.send(event, now)
    }

    fn send(&mut self, event: &Outgoing, now: Instant) -> io::Result<u32> {
        if self.broken {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        let seq = self.next_seq;
        self.outbound.push_back((seq, event.encode(seq)?));
        self.take_seq();
        self.flush(now)?;
        Ok(seq)
    }

    fn queued(&self) -> usize {
        self.waiting.len() + self.outbound.len()
    }

    /// r1 `startDispatchCycleLocked`. A full channel waits for the app to
    /// finish what it has. The clock of an event starts when it leaves.
    fn flush(&mut self, now: Instant) -> io::Result<()> {
        while let Some((seq, message)) = self.outbound.front() {
            match self.channel.send(message) {
                Ok(_) => {}
                Err(error)
                    if error.kind() == io::ErrorKind::WouldBlock && !self.waiting.is_empty() =>
                {
                    break;
                }
                Err(error) => {
                    self.broken = true;
                    return Err(error);
                }
            }
            self.waiting.push_back(Waiting {
                seq: *seq,
                sent: now,
            });
            self.outbound.pop_front();
        }
        Ok(())
    }

    /// Reads the app's next answer. `None` once the app closed its end: the
    /// connection is broken, as r1 marks it on a hang-up.
    pub(crate) fn receive(&mut self, now: Instant) -> io::Result<Option<Answer>> {
        let mut buffer = [0; MAX_MESSAGE];
        let Some(packet) = self.channel.receive(&mut buffer, false)? else {
            self.broken = true;
            return Ok(None);
        };
        if packet.size != packet.count {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Some(match Response::decode(&buffer[..packet.count])? {
            Response::Finished { seq, handled, .. } => {
                match self.waiting.iter().position(|waiting| waiting.seq == seq) {
                    Some(at) => {
                        let waiting = self.waiting.remove(at).expect("found");
                        if !self.responsive && !self.unresponsive(now) {
                            self.responsive = true;
                            eprintln!("input: window is responsive again");
                        }
                        self.flush(now)?;
                        Answer::Finished {
                            seq,
                            handled,
                            latency: now.saturating_duration_since(waiting.sent),
                        }
                    }
                    None => Answer::Unknown { seq },
                }
            }
            Response::Timeline {
                event_id,
                gpu_completed_time,
                present_time,
            } => Answer::Timeline {
                event_id,
                gpu_completed_time,
                present_time,
            },
        }))
    }

    /// How long the oldest waiting event has waited.
    pub(crate) fn oldest_wait(&self, now: Instant) -> Option<Duration> {
        self.waiting
            .front()
            .map(|waiting| now.saturating_duration_since(waiting.sent))
    }

    /// r1 ANR: the oldest event waited past the dispatching timeout.
    pub(crate) fn unresponsive(&self, now: Instant) -> bool {
        self.oldest_wait(now)
            .is_some_and(|waited| waited > DISPATCHING_TIMEOUT)
    }

    #[cfg(test)]
    pub(crate) fn waiting(&self) -> usize {
        self.queued()
    }

    /// One response per compositor turn. Keep the channel armed even when
    /// the last finished arrived, as a timeline can follow independently.
    pub(super) fn monitor(
        &mut self,
        now: Instant,
    ) -> io::Result<Option<(std::os::fd::BorrowedFd<'_>, Option<Instant>)>> {
        use crate::platforms::fd_events::{Interest, poll_one};
        use std::os::fd::AsFd;
        if self.broken() {
            return Ok(None);
        }
        let ready = poll_one(
            Interest {
                fd: self.channel.as_fd(),
                read: true,
                write: false,
            },
            Some(Duration::ZERO),
        )?;
        if ready.error || ready.invalid {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // Only complete records from the exported packet channel are
        // accepted. A partial readable record must never spin on poll.
        if (ready.read || ready.hangup) && self.receive(now)?.is_none() {
            return Ok(None);
        }
        if self.responsive && self.unresponsive(now) {
            // r1 onAnrLocked: the window is marked and its gesture canceled.
            // The app keeps running, and may still answer.
            self.responsive = false;
            eprintln!("input: window is not responding");
            self.dropped_gesture = self.active_motion.is_some();
            match self.cancel_gesture() {
                Err(_) if self.broken => return Ok(None),
                other => other?,
            }
        }
        // r1 stops waking up for a window already known to be unresponsive.
        let deadline = self
            .waiting
            .front()
            .filter(|_| self.responsive)
            .map(|event| event.sent + DISPATCHING_TIMEOUT);
        Ok(Some((self.channel.as_fd(), deadline)))
    }

    pub(crate) fn broken(&self) -> bool {
        self.broken
    }
}

#[cfg(test)]
mod tests;
