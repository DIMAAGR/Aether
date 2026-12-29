//! Resolve GPU and screen receipts in flight order.
use super::*;

impl Flight {
    pub(super) fn new(number: i64, shared: bool) -> Self {
        Self {
            number,
            shared,
            drawn: false,
            attempts: ATTEMPTS,
            receipt: Receipt::default(),
            decision: Decision::Wait,
            rest: None,
        }
    }
}

impl State {
    pub(super) fn draw_first(&mut self, out: &mut Vec<Action>) {
        if let Some(first) = self.flights.front_mut() {
            first.drawn = true;
            first.receipt = Receipt::default();
            out.push(Action::Draw(first.number));
        }
    }

    /// Of two frames drawn in one refresh only the later one is shown. So the
    /// next waits for the first refresh after the drawing before it.
    pub(super) fn draw_next(&mut self, now: Now, out: &mut Vec<Action>) {
        self.draw_at = None;
        let Some(next) = self.flights.get_mut(1).filter(|f| !f.drawn) else {
            return;
        };
        let due =
            self.shown_at + ((self.drawn_at - self.shown_at) / now.refresh).ceil() * now.refresh;
        if due > now.at {
            self.draw_at = Some(due);
            return;
        }
        next.drawn = true;
        out.push(Action::Draw(next.number));
    }

    pub(super) fn drawn(
        &mut self,
        number: i64,
        done: bool,
        now: Now,
        out: &mut Vec<Action>,
    ) -> bool {
        let quiet = self.warm_left == 0 && self.warm_flying.is_empty() && self.last > 0;
        let (at, before) = (now.at, self.drawn_at);
        let Some(place) = self.flights.iter().position(|f| f.number == number) else {
            return false;
        };
        let flight = &mut self.flights[place];
        if !done {
            // Nothing went to the GPU, so no other notice comes of it.
            flight.decision = Decision::Dropped;
            return true;
        }
        if flight.shared {
            // Only a first attempt that nothing was presented before says what
            // the rest did.
            if place == 0 && flight.attempts == ATTEMPTS && quiet && before <= self.shown_at {
                flight.rest = Some(at - self.shown_at);
            }
            self.drawn_at = at;
        }
        self.draw_next(now, out);
        true
    }

    /// A shared frame completed on the GPU. Nothing reads the picture before
    /// this one. The receipt still waits for the screen.
    pub(super) fn announce(&mut self, number: i64, out: &mut Vec<Action>) {
        if self.open()
            && !self.revoked
            && self.last > 0
            && self.warm_flying.is_empty()
            && self.announced.is_none_or(|before| number > before)
        {
            self.announced = Some(number);
            out.push(Action::Send(FRAME | number));
        }
    }

    /// Neither announcing a frame nor learning from a rest changes the queue.
    /// The same position identifies the receipt until step calls settle.
    pub(super) fn signal(
        &mut self,
        number: i64,
        signal: Signal,
        now: Now,
        out: &mut Vec<Action>,
    ) -> bool {
        let Some(place) = self.flights.iter().position(|f| f.number == number) else {
            return false;
        };
        match signal {
            Signal::Gpu(true) if self.flights[place].shared => self.announce(number, out),
            Signal::Gpu(_) => {}
            Signal::Display(at) => {
                if let Some(rest) = self.flights[place].rest.take() {
                    self.learn(rest, at > 0.0, now);
                }
            }
        }
        let flight = &mut self.flights[place];
        flight.decision = flight.receipt.accept(signal);
        flight.decision != Decision::Fail
    }

    /// Answers for the first flight as long as it has something to say. One
    /// after it cannot answer before.
    pub(super) fn settle(&mut self, now: Now, out: &mut Vec<Action>) -> bool {
        while !self.over {
            let (alone, dark) = (self.flights.len() == 1, self.dark(now));
            let Some(first) = self.flights.front_mut() else {
                break;
            };
            match std::mem::replace(&mut first.decision, Decision::Wait) {
                Decision::Wait => break,
                Decision::Fail => return false,
                Decision::Presented(at) => self.presented(at, now, out),
                Decision::Dropped if !alone => self.overtake(now, out),
                Decision::Dropped => {
                    let sight = Sight {
                        visible: now.visible,
                        presented: self.last > 0,
                        dark,
                    };
                    match after_drop(first.attempts, sight) {
                        Drop::Retry(left) => {
                            first.attempts = left;
                            self.retry = Some(now.at);
                        }
                        Drop::AwaitVisible => {
                            if self.last == 0 {
                                first.attempts = ATTEMPTS;
                            }
                            self.awaiting_visible = true;
                        }
                        Drop::Fail => return false,
                    }
                    self.withdraw(now, out);
                }
            }
        }
        true
    }

    pub(super) fn dark(&self, now: Now) -> bool {
        now.asleep || now.at < self.waking_until
    }

    /// The first flight never reached the screen, and a newer one will.
    pub(super) fn overtake(&mut self, now: Now, out: &mut Vec<Action>) {
        self.retry = None;
        self.awaiting_visible = false;
        if let Some(first) = self.flights.pop_front() {
            self.overtaken.push(first.number);
        }
        self.promote(now, out);
    }

    pub(super) fn promote(&mut self, now: Now, out: &mut Vec<Action>) {
        match self.flights.front() {
            Some(first) if !first.drawn => self.draw_first(out),
            _ => {}
        }
        self.draw_next(now, out);
    }

    pub(super) fn presented(&mut self, at: f64, now: Now, out: &mut Vec<Action>) {
        let Some(first) = self.flights.pop_front() else {
            return;
        };
        // Release the backlog even after revocation. The current number
        // follows it without allocating a list for a lone receipt.
        let overtaken = std::mem::take(&mut self.overtaken);
        if !self.revoked {
            out.extend(
                overtaken
                    .into_iter()
                    .chain([first.number])
                    .map(Action::Send),
            );
        }
        out.push(Action::Shown {
            number: first.number,
            at,
        });
        if first.number < PANEL {
            self.last = first.number;
            self.shown_at = at;
            if self.resizing == self.size {
                self.resizing = None;
            }
        }
        if self.revoked {
            self.flights.retain(|f| f.drawn);
            if self.flights.is_empty() {
                self.end(true, out);
            }
            return;
        }
        self.promote(now, out);
        if self.closing == Closing::Wanted {
            self.closing = Closing::No;
            self.close(now, out);
        } else {
            self.request_size(now, out);
        }
    }

    pub(super) fn refresh(&mut self, now: Now, out: &mut Vec<Action>) {
        if let Some(since) = self.retry.take() {
            // The display was held for that long because it showed nothing.
            if now.at - since > 1.0 {
                self.waking_until = now.at + WAKING;
            }
            self.draw_first(out);
        } else if self.warm_left > 0 {
            self.draw_again(now, out);
        }
    }

    pub(super) fn sight(&mut self, now: Now, out: &mut Vec<Action>) {
        self.withdraw(now, out);
        if self.awaiting_visible && now.visible {
            self.awaiting_visible = false;
            self.retry = Some(now.at);
        }
    }

    pub(super) fn draw_again(&mut self, now: Now, out: &mut Vec<Action>) {
        // Never hold the drawable that the next frame of the app needs.
        if self.warm_flying.len() >= 2 {
            return;
        }
        if !self.flights.is_empty() || !self.open() {
            self.warm_left = 0;
            return;
        }
        let first = self.warm_left == RestLimit::REFRESHES;
        self.warm_flying
            .push_back(first.then_some(now.at - self.shown_at));
        self.warm_left -= 1;
        out.push(Action::DrawAgain);
    }

    pub(super) fn shown_again(&mut self, shown: bool, now: Now) -> bool {
        let Some(rest) = self.warm_flying.pop_front() else {
            return false;
        };
        if let Some(rest) = rest {
            self.learn(rest, shown, now);
        }
        if shown {
            self.warm_left = 0;
        }
        true
    }

    /// A window that nobody sees or a display that is off drops everything.
    pub(super) fn learn(&mut self, rest: f64, shown: bool, now: Now) {
        if shown || now.visible && !self.dark(now) {
            self.rest_limit.learn(rest, !shown, now.refresh);
        }
    }
}
