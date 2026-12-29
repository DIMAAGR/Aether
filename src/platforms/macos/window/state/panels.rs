//! Validate ownership and sequence before accepting content.
use super::*;

impl State {
    pub(super) fn accepts_size(&mut self, size: [i32; 2], follows: bool) -> bool {
        if follows {
            return false;
        }
        if !self.desktop && self.last == 0 && self.resizing.is_none() {
            self.limit = Some(size);
            return true;
        }
        (self.limit).is_some_and(|limit| (0..2).all(|i| (SMALLEST..=limit[i]).contains(&size[i])))
    }

    pub(super) fn image(
        &mut self,
        number: i64,
        size: [i32; 2],
        shared: bool,
        now: Now,
        out: &mut Vec<Action>,
    ) -> bool {
        let follows = !self.flights.is_empty();
        let latest = self.flights.back().map_or(self.last, |f| f.number);
        if self.size != Some(size) && !self.accepts_size(size, follows)
            || number <= latest
            || number >= FRAME
            || follows && !(shared && self.takes_next())
        {
            return false;
        }
        if self.size != Some(size) {
            if let Some((asked, half)) = self.asked
                && self.desktop
                && asked == size
            {
                self.half = half;
            }
            self.size = Some(size);
            out.push(Action::Size(size));
        }
        if self.last == 0 {
            out.push(Action::Open);
        }
        self.flights.push_back(Flight::new(number, shared));
        if !follows {
            self.draw_first(out);
        } else if self.retry.is_some() || self.awaiting_visible {
            // The first one found no screen. Nobody misses it now.
            self.overtake(now, out);
        } else {
            self.draw_next(now, out);
        }
        true
    }

    /// Only a plain window goes on before its receipt. What is drawn over it
    /// or changes its size waits for a quiet one, as does the first frame.
    pub(super) fn takes_next(&self) -> bool {
        self.announced.is_some()
            && self.announced == self.flights.back().map(|f| f.number)
            && self.flights.len() < FRAMES
            && !self.modal
            && !self.panel
    }

    pub(super) fn accept_panel(&mut self, panel: Panel, out: &mut Vec<Action>) -> bool {
        let Panel {
            number,
            modal,
            content,
        } = panel;
        let slot = match modal {
            Some(_) => 0,
            None => (number >> 56) & 31,
        };
        let serial = match modal {
            Some(_) => number & !FRAME,
            None => number - (slot << 56),
        };
        if !self.flights.is_empty()
            || self.last == 0
            || number < PANEL
            || serial != self.panel_serial + 1
        {
            return false;
        }
        let place = if slot > 0 {
            let Some(place) = self.overlays.get_mut(slot as usize - 1) else {
                return false;
            };
            place
        } else {
            match modal {
                Some(Modal { base_frame, base }) => {
                    if base_frame != self.last
                        || base && (self.modal || self.panel)
                        || !base && !self.modal
                    {
                        return false;
                    }
                    self.modal = content != Content::Gone;
                }
                None if self.modal || !self.fixture => return false,
                None => {}
            }
            &mut self.panel
        };
        if content == Content::Pose && !*place {
            return false;
        }
        *place = content != Content::Gone;
        self.panel_serial = serial;
        self.flights.push_back(Flight::new(number, false));
        self.draw_first(out);
        true
    }
}
