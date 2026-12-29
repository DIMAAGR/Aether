//! Sequence numbers, outbound pressure and response deadlines on one live channel.
use super::*;

impl Connection {
    pub(super) fn dispatcher_id() -> io::Result<i32> {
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

    pub(super) fn send(&mut self, event: &Outgoing, now: Instant) -> io::Result<u32> {
        if self.broken {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        let seq = self.next_seq;
        self.outbound.push_back((seq, event.encode(seq)?));
        self.take_seq();
        self.flush(now)?;
        Ok(seq)
    }

    pub(super) fn queued(&self) -> usize {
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
        let mut buffer = [0; MAX_RESPONSE];
        let Some(packet) = self.channel.receive(&mut buffer, false)? else {
            self.broken = true;
            return Ok(None);
        };
        // The transport consumes the whole packet and reports its full size.
        // Never decode a valid-looking prefix of a larger response.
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

    /// One response per compositor turn. Keep the channel armed even when
    /// the last finished arrived, as a timeline can follow independently.
    pub(in super::super) fn monitor(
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
