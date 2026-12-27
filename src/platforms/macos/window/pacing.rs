//! When a frame counts as shown, and what a dropped one means.

pub(super) enum Signal {
    /// The GPU ended the frame, with success or not.
    Gpu(bool),
    /// When the display took it, in seconds, or zero for one it dropped.
    Display(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Decision {
    Wait,
    Fail,
    Dropped,
    Presented(f64),
}

/// A notice of the display does not prove that the GPU succeeded, and the two
/// come in any order. Together, and once for each attempt, they are a receipt.
#[derive(Default)]
pub(super) struct Receipt {
    completed: bool,
    shown: Option<f64>,
    consumed: bool,
}

impl Receipt {
    pub(super) fn accept(&mut self, signal: Signal) -> Decision {
        let expected = !self.consumed
            && match signal {
                Signal::Gpu(success) => !self.completed && success,
                Signal::Display(at) => self.shown.is_none() && at.is_finite() && at >= 0.0,
            };
        if !expected {
            self.consumed = true;
            return Decision::Fail;
        }
        match signal {
            Signal::Gpu(_) => self.completed = true,
            Signal::Display(at) => self.shown = Some(at),
        }
        match self.shown {
            Some(at) if self.completed => {
                self.consumed = true;
                if at == 0.0 {
                    Decision::Dropped
                } else {
                    Decision::Presented(at)
                }
            }
            _ => Decision::Wait,
        }
    }
}

/// What the window knows about itself when a frame is dropped.
#[derive(Clone, Copy)]
pub(super) struct Sight {
    pub(super) visible: bool,
    /// It has shown a frame before. Until then macOS reports late that it is
    /// visible, and a covered window may have been born behind others.
    pub(super) presented: bool,
    /// The display is off, or came back a moment ago. It drops the frames of
    /// any window, and that says nothing about this one.
    pub(super) dark: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Drop {
    /// Draw it again, with this many attempts left.
    Retry(u32),
    AwaitVisible,
    Fail,
}

/// Only a drop that the person could have seen spends the attempts.
pub(super) fn after_drop(attempts: u32, sight: Sight) -> Drop {
    match sight {
        Sight {
            presented: true,
            visible: false,
            ..
        } => Drop::AwaitVisible,
        Sight { dark: true, .. } => Drop::Retry(attempts),
        _ if attempts > 1 => Drop::Retry(attempts - 1),
        Sight { visible: true, .. } => Drop::Fail,
        _ => Drop::AwaitVisible,
    }
}

/// How long the window may rest before macOS drops what it presents next. It
/// differs between Macs, displays and states of one Mac, so it is learned from
/// what the system drops and takes. The first value is a guess.
pub(super) struct RestLimit(f64);

impl Default for RestLimit {
    fn default() -> Self {
        Self(0.7)
    }
}

impl RestLimit {
    /// The refreshes for which the image may be presented again. After a rest
    /// not even that long it is no help, as with a drop in an animation.
    pub(super) const REFRESHES: u32 = 6;

    pub(super) fn seconds(&self) -> f64 {
        self.0
    }

    /// The first image after `rest` was dropped, or shown. One answer never
    /// settles the limit. A drop costs more than an image presented once too
    /// often, so it moves the limit halfway and the other only an eighth.
    pub(super) fn learn(&mut self, rest: f64, dropped: bool, refresh: f64) {
        let news = if dropped {
            rest < self.0
        } else {
            rest > self.0
        };
        if rest.is_finite() && rest > refresh * f64::from(Self::REFRESHES) && news {
            self.0 += (rest - self.0) / if dropped { 2.0 } else { 8.0 };
        }
    }
}
