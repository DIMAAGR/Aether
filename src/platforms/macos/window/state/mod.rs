//! What the window does with each event: which image it draws, what it answers
//! to the Core and when it ends. It calls nothing of macOS. The caller tells
//! the time and what it sees at that moment, runs the actions in order, and
//! then asks [`State::refreshes`] and [`State::deadline`] when to come back.
//!
//! The contract is that of `android_window.swift`, with three differences that
//! are on purpose (AET-211): a window that showed nothing can close, a drawable
//! that did not come is a dropped frame, and a display that is off hides the
//! window as one in front of it does.
mod panels;
mod presentation;

use super::pacing::{Decision, Drop, Receipt, RestLimit, Sight, Signal, after_drop};
use std::collections::VecDeque;

const FRAME: i64 = 1 << 61;
const PANEL: i64 = 1 << 62;
/// One frame waits for the screen, one is drawn after it and one more waits
/// for a drawable: the layer has three and one of them is on the screen.
const FRAMES: usize = 3;
const ATTEMPTS: u32 = 8;
const OVERLAYS: usize = 6;
const SMALLEST: i32 = 240;
const FIRST_FRAME: f64 = 60.0;
/// ActivityRecord in Android 15 r1 gives an app 500 ms to pause and 11 s to stop.
const CLOSE: f64 = 12.0;
/// A display that came back drops the first frames of any window.
const WAKING: f64 = 2.0;

/// What is true when an event comes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Now {
    /// The clock of the display, in seconds.
    pub(super) at: f64,
    pub(super) visible: bool,
    /// The main display is off.
    pub(super) asleep: bool,
    pub(super) locked: bool,
    /// The keyboard goes to this window.
    pub(super) key: bool,
    /// Between two refreshes of its display.
    pub(super) refresh: f64,
}

#[derive(Debug)]
pub(super) enum Event {
    /// A whole image. `shared` is one in GPU memory, which stays there.
    Image {
        number: i64,
        size: [i32; 2],
        shared: bool,
    },
    Panel(Panel),
    /// The drawing of this number went to the GPU, or no drawable came.
    Drawn {
        number: i64,
        done: bool,
    },
    Gpu {
        number: i64,
        success: bool,
    },
    /// When the display took it, or zero for a drop.
    Display {
        number: i64,
        at: f64,
    },
    /// The image presented again after a rest, by the same measure.
    Again {
        at: f64,
    },
    Refresh,
    /// What the window sees changed.
    Sight,
    Tick,
    /// The content of the window takes this size. `half` is one pixel of the
    /// app for each two of the display.
    Fit {
        size: [i32; 2],
        half: bool,
    },
    Input(u64),
    /// Frames of several layers can come.
    Mixes,
    Close,
    /// The Core left, after the last packet.
    Ended,
    /// A packet or a call that has no recovery.
    Broken,
}

/// A window over the base, or a new place for it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Panel {
    pub(super) number: i64,
    pub(super) modal: Option<Modal>,
    pub(super) content: Content,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Modal {
    /// The base under it, which has to be the one on the screen.
    pub(super) base_frame: i64,
    /// The packet brought that base again.
    pub(super) base: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Content {
    Image,
    /// The same image in another place.
    Pose,
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Action {
    /// The first image is here.
    Open,
    /// The pixels of the image from now on.
    Size([i32; 2]),
    Draw(i64),
    /// Present the image on the screen again. It answers for nobody.
    DrawAgain,
    Send(i64),
    /// This number is on the screen since then.
    Shown {
        number: i64,
        at: f64,
    },
    /// No input leaves any more. Whatever is pressed is released first.
    StopInput,
    End {
        well: bool,
    },
}

struct Flight {
    number: i64,
    shared: bool,
    drawn: bool,
    attempts: u32,
    receipt: Receipt,
    decision: Decision,
    /// How long the window rested before it, if it alone tells.
    rest: Option<f64>,
}

#[derive(Clone, Copy, PartialEq)]
enum Closing {
    No,
    /// Asked before anything was shown.
    Wanted,
    /// The Core knows, and has until then.
    Until(f64),
}

pub(super) struct State {
    /// The largest size of the app. A window without a desktop learns it from
    /// the first image.
    limit: Option<[i32; 2]>,
    desktop: bool,
    /// Only the input fixture has a window over the base that takes the focus
    /// and is no dialog.
    fixture: bool,
    over: bool,
    /// The Core left while a frame that it authorized was with the GPU.
    revoked: bool,
    closing: Closing,
    first_until: f64,
    size: Option<[i32; 2]>,
    half: bool,
    /// The last image on the screen, and the frames after it in order.
    last: i64,
    flights: VecDeque<Flight>,
    /// The screen went past these. The one shown after them answers for all.
    overtaken: Vec<i64>,
    /// The last frame that the Core knows the GPU is done with.
    announced: Option<i64>,
    panel_serial: i64,
    modal: bool,
    panel: bool,
    overlays: [bool; OVERLAYS],
    /// Draw the first flight again at the next refresh, since this time.
    retry: Option<f64>,
    awaiting_visible: bool,
    waking_until: f64,
    drawn_at: f64,
    shown_at: f64,
    draw_at: Option<f64>,
    rest_limit: RestLimit,
    warm_left: u32,
    warm_flying: VecDeque<Option<f64>>,
    /// The size asked by the user and not sent, the one sent and not shown,
    /// and the last one sent.
    requested: Option<([i32; 2], bool)>,
    resizing: Option<[i32; 2]>,
    asked: Option<([i32; 2], bool)>,
}

impl State {
    pub(super) fn new(limit: Option<[i32; 2]>, fixture: bool, at: f64) -> Self {
        Self {
            limit,
            desktop: limit.is_some(),
            fixture,
            over: false,
            revoked: false,
            closing: Closing::No,
            first_until: at + FIRST_FRAME,
            size: None,
            half: false,
            last: 0,
            flights: VecDeque::new(),
            overtaken: Vec::new(),
            announced: None,
            panel_serial: PANEL,
            modal: false,
            panel: false,
            overlays: [false; OVERLAYS],
            retry: None,
            awaiting_visible: false,
            waking_until: 0.0,
            drawn_at: 0.0,
            shown_at: 0.0,
            draw_at: None,
            rest_limit: RestLimit::default(),
            warm_left: 0,
            warm_flying: VecDeque::new(),
            requested: None,
            resizing: None,
            asked: None,
        }
    }

    /// Whether to come back with [`Event::Refresh`] at the next refresh.
    pub(super) fn refreshes(&self) -> bool {
        !self.over && (self.retry.is_some() || self.warm_left > 0)
    }

    /// Whether the channel is still read.
    pub(super) fn reads(&self) -> bool {
        !self.over && !self.revoked
    }

    /// When to come back with [`Event::Tick`].
    pub(super) fn deadline(&self) -> Option<f64> {
        if self.over {
            return None;
        }
        let close = match self.closing {
            Closing::Until(at) => Some(at),
            _ => (self.last == 0).then_some(self.first_until),
        };
        [close, self.draw_at]
            .into_iter()
            .flatten()
            .min_by(f64::total_cmp)
    }

    /// The size of the image that a touch lands on, while it is the size that
    /// the window asked for.
    pub(super) fn touchable(&self) -> Option<[i32; 2]> {
        let settled = self.modal || self.resizing.is_none() && self.requested.is_none();
        self.size
            .filter(|_| self.last > 0 && self.open() && settled)
    }

    fn open(&self) -> bool {
        !self.over && self.closing == Closing::No
    }

    pub(super) fn step(&mut self, event: Event, now: Now) -> Vec<Action> {
        let mut out = Vec::new();
        if self.over {
            return out;
        }
        let fits = match event {
            Event::Image {
                number,
                size,
                shared,
            } => self.image(number, size, shared, now, &mut out),
            Event::Panel(panel) => self.accept_panel(panel, &mut out),
            Event::Drawn { number, done } => self.drawn(number, done, now, &mut out),
            Event::Gpu { number, success } => {
                self.signal(number, Signal::Gpu(success), now, &mut out)
            }
            Event::Display { number, at } => {
                self.signal(number, Signal::Display(at), now, &mut out)
            }
            Event::Again { at } => self.shown_again(at > 0.0, now),
            Event::Refresh => {
                self.refresh(now, &mut out);
                true
            }
            Event::Sight => {
                self.sight(now, &mut out);
                true
            }
            Event::Tick => self.tick(now, &mut out),
            Event::Fit { size, half } => {
                if self.open() && self.size.is_some() {
                    self.requested = Some((size, half));
                    self.request_size(now, &mut out);
                }
                true
            }
            Event::Input(message) => {
                self.input(message, now, &mut out);
                true
            }
            Event::Mixes => {
                if !self.revoked {
                    out.push(Action::Send(code(11, 0)));
                }
                true
            }
            Event::Close => {
                self.close(now, &mut out);
                true
            }
            Event::Ended => self.ended(&mut out),
            Event::Broken => false,
        };
        if !fits || !self.settle(now, &mut out) {
            self.end(false, &mut out);
        }
        out
    }

    fn end(&mut self, well: bool, out: &mut Vec<Action>) {
        if !std::mem::replace(&mut self.over, true) {
            out.push(Action::End { well });
        }
    }

    /// A closing window that nobody sees may never present again. Its frame
    /// goes back by name, without a receipt, so that the app can finish.
    fn withdraw(&mut self, now: Now, out: &mut Vec<Action>) {
        let hidden = !now.visible || now.asleep || now.locked;
        if self.closing == Closing::No
            || !hidden
            || !(self.awaiting_visible || self.retry.is_some())
        {
            return;
        }
        let Some(first) = self.flights.pop_front() else {
            return;
        };
        let number = self.overtaken.first().copied().unwrap_or(first.number);
        self.overtaken.clear();
        self.flights.clear();
        self.draw_at = None;
        self.retry = None;
        self.awaiting_visible = false;
        if self.revoked {
            self.end(true, out);
            return;
        }
        let name = if number >= PANEL { 0 } else { number };
        let unseen = self.closing == Closing::Wanted;
        if unseen {
            self.stop_input(now, out);
        }
        out.push(Action::Send(code(if unseen { 12 } else { 10 }, name)));
    }

    fn stop_input(&mut self, now: Now, out: &mut Vec<Action>) {
        self.closing = Closing::Until(now.at + CLOSE);
        self.warm_left = 0;
        out.push(Action::StopInput);
    }

    fn close(&mut self, now: Now, out: &mut Vec<Action>) {
        if self.closing != Closing::No {
            return;
        }
        if self.last == 0 {
            // The Core takes no close from a window that it never saw.
            self.closing = Closing::Wanted;
        } else {
            self.stop_input(now, out);
            out.push(Action::Send(code(9, 0)));
        }
        self.withdraw(now, out);
    }

    fn ended(&mut self, out: &mut Vec<Action>) -> bool {
        if !matches!(self.closing, Closing::Until(_)) {
            return false;
        }
        if self.flights.is_empty() {
            self.end(true, out);
        } else {
            self.revoked = true;
        }
        true
    }

    fn tick(&mut self, now: Now, out: &mut Vec<Action>) -> bool {
        if self.draw_at.is_some_and(|at| now.at >= at) {
            self.draw_next(now, out);
        }
        match self.closing {
            Closing::Until(at) => now.at < at,
            _ if self.last > 0 || now.at < self.first_until => true,
            // A display that is off and a window behind others show nothing,
            // whatever the app draws. The app waits for the user.
            Closing::No if self.dark(now) || self.awaiting_visible || now.locked => {
                self.first_until = now.at + FIRST_FRAME;
                true
            }
            _ => false,
        }
    }

    fn request_size(&mut self, now: Now, out: &mut Vec<Action>) {
        if self.last == 0 || !self.open() || !now.key || self.resizing.is_some() && !self.modal {
            return;
        }
        let Some((size, half)) = self.requested.take() else {
            return;
        };
        if self.size == Some(size) {
            let changed = std::mem::replace(&mut self.half, half) != half;
            self.resizing = None;
            // Another Activity may still be about to take the size asked before.
            if !changed && self.asked.is_none_or(|asked| asked == (size, half)) {
                return;
            }
        } else {
            self.resizing = Some(size);
        }
        self.asked = Some((size, half));
        // The Core takes bit 15 for itself, and the app never sees it.
        let half = if half && self.desktop { 0x8000 } else { 0 };
        let [width, height] = size.map(i64::from);
        out.push(Action::Send(code(8, height << 16 | half | width)));
    }

    fn input(&mut self, message: u64, now: Now, out: &mut Vec<Action>) {
        if self.last == 0 || !self.open() {
            return;
        }
        out.push(Action::Send((message | 1 << 63) as i64));
        // After a while without a new image macOS drops what the window
        // presents for two or three refreshes. The app needs that long to
        // answer, so the input itself presents the image again (AET-214).
        if self.warm_left == 0
            && self.flights.is_empty()
            && now.visible
            && now.at - self.shown_at > self.rest_limit.seconds()
        {
            self.warm_left = RestLimit::REFRESHES;
            self.draw_again(now, out);
        }
    }
}

fn code(kind: i64, value: i64) -> i64 {
    i64::MIN | kind << 32 | value
}

#[cfg(test)]
mod tests;
