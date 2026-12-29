//! Visibility follows the exact receipt family, sequence and modal owner.
use super::*;

impl Overlay {
    pub fn pose(window: &scene::InputWindow, dialog: scene::Dialog, factor: f32) -> Geometry {
        let [x, y, scale] = if let Some(pose) = dialog.managed_pose {
            [
                pose.origin[0] / factor,
                pose.origin[1] / factor,
                pose.scale / factor,
            ]
        } else {
            let [x, y] = dialog.origin;
            [x as f32 / factor, y as f32 / factor, 1.]
        };
        (window.layer, [x, y, scale, window.alpha])
    }

    pub fn dialog(
        base: &scene::InputWindow,
        window: &scene::InputWindow,
        dialog: scene::Dialog,
        factor: f32,
        bounds: [i32; 2],
    ) -> Self {
        Self {
            geometry: Some(Self::pose(window, dialog, factor)),
            bounds,
            modal: Some((base.layer, dialog.dim)),
            managed_pose: dialog.managed_pose.is_some(),
        }
    }
}

impl Panel {
    pub(in crate::subsystems::android::display::surface_flinger) fn holds_dialog(
        &self,
        id: scene::LayerId,
    ) -> bool {
        self.displayed_modal() == Some(id)
            || self.leaving == Some(id)
            || self
                .overlays
                .iter()
                .flatten()
                .any(|(layer, _)| *layer == id)
            || self
                .flight
                .is_some_and(|(wire, change)| wire & MODAL_BIT != 0 && change == Some(id))
    }

    pub(in crate::subsystems::android::display::surface_flinger) fn idle_for_switch(&self) -> bool {
        self.modal_base.is_none() && !self.busy() && self.displayed.is_none()
    }

    pub(in crate::subsystems::android::display::surface_flinger) fn uses_base(
        &self,
        base: scene::LayerId,
    ) -> bool {
        self.modal_base == Some(base)
    }

    pub(in super::super) fn modal(&self) -> bool {
        self.modal_base.is_some() && self.active.is_some()
    }

    /// The dialog drawn as the modal, given all of them front to back. The
    /// one already there stays. The others keep the slot they were given.
    pub(in super::super) fn anchor(&self, stack: &[scene::LayerId]) -> Option<scene::LayerId> {
        if let Some((active, _)) = self.active
            && stack.contains(&active)
        {
            return Some(active);
        }
        let slotted = |id: &scene::LayerId| self.overlays.iter().flatten().any(|(at, _)| at == id);
        if self.active.is_none() && stack.iter().any(slotted) {
            return None;
        }
        stack.iter().rfind(|id| !slotted(id)).copied()
    }

    pub(in super::super) fn accepts_input(&self, target: Option<scene::LayerId>) -> bool {
        if target.is_some_and(|id| self.revealed.contains(&id)) {
            return true;
        }
        if !self.modal() {
            return target.is_none() && !self.flight.is_some_and(|(wire, _)| wire & MODAL_BIT != 0);
        }
        target.is_some() && self.active.map(|g| g.0) == target && self.displayed_modal() == target
    }

    pub(in super::super) fn accepts_managed_pose(&self, pose: Geometry) -> bool {
        self.active == Some(pose) && self.displayed == Some(pose)
    }

    pub(in super::super) fn displayed_modal(&self) -> Option<scene::LayerId> {
        self.displayed.map(|geometry| geometry.0)
    }

    pub(in super::super) fn busy(&self) -> bool {
        self.flight.is_some()
    }

    /// Nothing is drawn over the base, and nothing is about to leave it.
    pub(in super::super) fn absent(&self) -> bool {
        self.flight.is_none()
            && self.active.is_none()
            && self.modal_base.is_none()
            && self.displayed.is_none()
            && self.leaving.is_none()
            && self.overlays.iter().all(Option::is_none)
    }

    /// The covered window is closing, so no later receipt can name a panel.
    pub(in super::super) fn abandon(&mut self) {
        self.active = None;
        self.flight = None;
        self.modal_base = None;
        self.displayed = None;
        self.overlays = Default::default();
        self.revealed.clear();
        self.leaving = None;
    }

    pub(super) fn take_receipt(&mut self, receipt: i64) -> io::Result<Option<scene::LayerId>> {
        let (_, change) = self
            .flight
            .filter(|(wire, _)| *wire == receipt)
            .ok_or(io::ErrorKind::InvalidData)?;
        if receipt & MODAL_BIT != 0 {
            // A bufferless alpha update keeps the existing displayed
            // modal. Only a confirmed empty geometry withdraws it.
            self.displayed = self.active;
            if self.displayed.is_none() {
                self.modal_base = None;
            }
        }
        self.flight = None;
        Ok(change)
    }

    pub(in super::super) fn confirm(
        &mut self,
        receipt: i64,
        queues: &mut BTreeMap<scene::LayerId, Queue>,
        mut send: impl FnMut(u32, u32, Parcel) -> io::Result<()>,
    ) -> io::Result<Option<scene::LayerId>> {
        let displayed = self.displayed_modal();
        let change = self.take_receipt(receipt)?;
        if let Some(id) = change
            && self
                .overlays
                .iter()
                .flatten()
                .any(|(layer, _)| *layer == id)
        {
            self.revealed.insert(id);
        }
        if let Some(id) = change {
            // A producer can die between submit and display. Never call
            // back into a retired generation.
            if let Some(q) = queues.get_mut(&id) {
                let latch = q.in_flight.take().ok_or(io::ErrorKind::InvalidData)?;
                if let Some((frame, _)) = q.frames.front() {
                    timing("receipt", id, ("frame", frame.number), None);
                }
                let (frame, _) = q.frames.pop_front().ok_or(io::ErrorKind::InvalidData)?;
                if let Some(parcel) = stats(id, &frame, q.previous, true, latch, false) {
                    send(frame.listener, 1, parcel)?;
                }
                eprintln!(
                    "surfaceflinger: panel presented layer={} frame={} buffer={} previous={:?} serial={}",
                    id.sequence(),
                    frame.number,
                    frame.buffer,
                    q.previous,
                    self.serial
                );
                q.held = q.charges.remove(&frame.buffer).flatten();
                q.previous = Some((frame.buffer, frame.number));
                q.displayed = [frame.width, frame.height];
            }
        }
        Ok(displayed
            .filter(|_| receipt & MODAL_BIT != 0 && self.displayed.is_none())
            .or(self.leaving.take()))
    }
}
