//! Focus transitions order gesture cancellation before the focus event.
use crate::core::constants::units::NANOS_PER_SECOND;
use super::*;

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

    pub(in super::super) fn initial_focus(&mut self) -> io::Result<()> {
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
    pub(in super::super) fn publish_local(&mut self, event: Outgoing) -> io::Result<()> {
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
        // r1 InputState::trackMotion: the rest of a gesture that this channel
        // never got, or that a loss of focus canceled, has no receiver here.
        let continues = matches!(&event, Outgoing::Motion(m) if matches!(m.action, 1..=3));
        let rest =
            motion && !starts && self.dropped_gesture || continues && self.active_motion.is_none();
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

    pub(super) fn cancel_gesture(&mut self) -> io::Result<()> {
        if let Some(mut motion) = self.active_motion.take() {
            use crate::platforms::process::{Clock, clock_time};
            let (sec, ns) = clock_time(Clock::Monotonic)?;
            motion.origin.event_time = sec * NANOS_PER_SECOND as i64 + ns;
            motion.origin.event_id = Self::dispatcher_id()?;
            motion.action = 3; // ACTION_CANCEL
            self.send(&Outgoing::Motion(motion), Instant::now())?;
        }
        Ok(())
    }

    pub(in super::super) fn focused(&self) -> bool {
        self.focused
    }

    pub(in super::super) fn focus(&mut self, has_focus: bool) -> io::Result<()> {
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

    pub(in super::super) fn touch_mode(&mut self, in_touch_mode: bool) -> io::Result<()> {
        self.publish(
            &Outgoing::TouchMode {
                event_id: Self::dispatcher_id()?,
                in_touch_mode,
            },
            Instant::now(),
        )?;
        Ok(())
    }
}
