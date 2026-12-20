//! One selection panel or one local modal surface on the private presenter.
//! Never advance an Android buffer on a geometry-only receipt.
use super::*;

pub(super) const TAG: i64 = 1 << 62;
const MODAL_BIT: i64 = 1 << 61;
type Geometry = (scene::LayerId, [f32; 4]);

pub(super) struct Overlay {
    pub geometry: Option<Geometry>,
    pub bounds: [i32; 2],
    pub modal: Option<(scene::LayerId, f32)>,
}

impl Overlay {
    pub fn dialog(
        base: &scene::InputWindow,
        window: &scene::InputWindow,
        dialog: scene::Dialog,
        factor: f32,
    ) -> Self {
        let [x, y] = dialog.origin;
        Self {
            geometry: Some((
                window.layer,
                [x as f32 / factor, y as f32 / factor, 1., window.alpha],
            )),
            bounds: window
                .sink
                .endpoint
                .channel()
                .expect("validated dialog channel")
                .extent,
            modal: Some((base.layer, dialog.dim)),
        }
    }
}

#[derive(Default)]
pub(in crate::subsystems::android::display::surface_flinger) struct Panel {
    serial: i64,
    active: Option<Geometry>,
    flight: Option<(i64, Option<scene::LayerId>)>,
    modal: bool,
    displayed_dialog: Option<scene::LayerId>,
}

impl Panel {
    pub(in crate::subsystems::android::display::surface_flinger) fn holds_dialog(
        &self,
        id: scene::LayerId,
    ) -> bool {
        self.displayed_dialog == Some(id)
            || self
                .flight
                .is_some_and(|(wire, change)| wire & MODAL_BIT != 0 && change == Some(id))
    }

    pub(in crate::subsystems::android::display::surface_flinger) fn idle_for_switch(&self) -> bool {
        !self.modal && !self.busy() && self.displayed_dialog.is_none()
    }

    pub(super) fn modal(&self) -> bool {
        self.modal
    }

    pub(super) fn accepts_input(&self, target: Option<scene::LayerId>) -> bool {
        if !self.modal {
            return target.is_none() && !self.flight.is_some_and(|(wire, _)| wire & MODAL_BIT != 0);
        }
        target.is_some() && self.active.map(|g| g.0) == target && self.displayed_dialog == target
    }

    pub(super) fn busy(&self) -> bool {
        self.flight.is_some()
    }

    fn take_receipt(&mut self, receipt: i64) -> io::Result<Option<scene::LayerId>> {
        let (_, change) = self
            .flight
            .filter(|(wire, _)| *wire == receipt)
            .ok_or(io::ErrorKind::InvalidData)?;
        if receipt & MODAL_BIT != 0 {
            self.displayed_dialog = change;
        }
        self.flight = None;
        Ok(change)
    }

    pub(super) fn confirm(
        &mut self,
        receipt: i64,
        queues: &mut BTreeMap<scene::LayerId, Queue>,
        binder: &HostService,
    ) -> io::Result<()> {
        let change = self.take_receipt(receipt)?;
        if let Some(id) = change {
            // A producer can die between submit and display. Never call
            // back into a retired generation.
            if let Some(q) = queues.get_mut(&id) {
                let latch = q.in_flight.take().ok_or(io::ErrorKind::InvalidData)?;
                let (frame, _) = q.frames.pop_front().ok_or(io::ErrorKind::InvalidData)?;
                if let Some(parcel) = stats(id, &frame, q.previous, true, latch, false) {
                    binder.notify_parcel(frame.listener, 1, parcel)?;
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
            }
        }
        Ok(())
    }

    pub(super) fn update(
        &mut self,
        Overlay {
            mut geometry,
            bounds: full,
            modal,
        }: Overlay,
        producer: u32,
        queues: &mut BTreeMap<scene::LayerId, Queue>,
        endpoint: &mut UnixStream,
        binder: &HostService,
        idle: bool,
    ) -> io::Result<bool> {
        geometry = geometry.filter(|(id, _)| queues.contains_key(id));
        if self.busy() || self.serial >= MODAL_BIT - 1 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut base_file = None;
        let mut base_frame = 0;
        let mut dim = 0.;
        if let Some((base, darkness)) = modal {
            if self.active.is_some() && self.active.map(|g| g.0) != geometry.map(|g| g.0) {
                // Remove the preceding generation before mapping its replacement.
                geometry = None;
            }
            if geometry.is_none() && !self.modal {
                return Ok(false);
            }
            let q = queues.get(&base).ok_or(io::ErrorKind::NotFound)?;
            let opening = geometry.is_some() && !self.modal;
            (base_frame, base_file) = q.modal_base(producer, opening)?;
            if geometry.is_some() {
                dim = darkness;
            }
        }
        let next = geometry.and_then(|(id, _)| queues.get_mut(&id).map(|q| (id, q)));
        let mut dims = [0i32; 2];
        let mut submitted = None;
        if let Some((id, q)) = next
            && let Some((f, file)) = q.frames.front()
        {
            let (w, h) = (f.width, f.height);
            if f.buffer >> 32 != u64::from(producer)
                || (modal.is_some()
                    && ([w, h] != full
                        || i64::from(f.stride) * i64::from(h) * 4 > scene::MAX_MODAL_BYTES))
                || f.format != 1
                || f.dataspace != 0
                || !(1..=full[0]).contains(&w)
                || !(1..=full[1]).contains(&h)
                || f.stride != (w + 3) & !3
                || f.crop != [0; 4]
                || f.destination != [0, 0, w, h]
                || !readonly_shm(file, ((f.stride * h * 4) as u64).next_multiple_of(16384))?
            {
                eprintln!("surfaceflinger: rejected panel {f:?}");
                return Err(io::ErrorKind::InvalidData.into());
            }
            if let Some(base) = base_file {
                unix_rights::send_modal_files(endpoint.as_fd(), file, &base)?;
            } else {
                unix_rights::send_marked_file(endpoint.as_fd(), file)?;
            }
            dims = [w, h];
            let latch = now()?;
            q.in_flight = Some(latch);
            if let Some(parcel) = stats(id, f, q.previous, true, latch, true) {
                binder.notify_parcel(f.listener, 1, parcel)?;
            }
            submitted = Some(id);
        } else {
            // A modal pose is conveyed with its own frame. Only removal
            // can redraw the base without a fresh modal buffer.
            if modal.is_some() && geometry.is_some() {
                return Ok(false);
            }
            if geometry.map(|g| g.0) != self.active.map(|g| g.0) {
                geometry = None;
            }
            if geometry == self.active || (!idle && geometry.is_some()) {
                return Ok(false);
            }
            endpoint.write_all(&[2])?;
        }
        self.serial += 1;
        endpoint.write_all(&producer.to_le_bytes())?;
        let wire = TAG | self.serial | if modal.is_some() { MODAL_BIT } else { 0 };
        endpoint.write_all(&wire.to_le_bytes())?;
        for n in dims {
            endpoint.write_all(&n.to_le_bytes())?;
        }
        for value in geometry.map_or([0.; 4], |g| g.1) {
            endpoint.write_all(&value.to_le_bytes())?;
        }
        if modal.is_some() {
            endpoint.write_all(&base_frame.to_le_bytes())?;
            endpoint.write_all(&dim.to_le_bytes())?;
            endpoint.write_all(&0u32.to_le_bytes())?;
        }
        if let Some((base, _)) = modal
            && self.modal != geometry.is_some()
        {
            let q = queues.get_mut(&base).ok_or(io::ErrorKind::NotFound)?;
            q.gesture = None;
            if let Keys::Local(held) = &mut q.keys {
                held.clear();
            }
        }
        self.active = geometry;
        self.modal = modal.is_some() && geometry.is_some();
        self.flight = Some((wire, submitted));
        Ok(true)
    }
}

impl Queue {
    pub(super) fn modal_base(
        &self,
        producer: u32,
        opening: bool,
    ) -> io::Result<(u32, Option<Arc<File>>)> {
        let (buffer, _) = self.previous.ok_or(io::ErrorKind::InvalidData)?;
        if self.released || self.in_flight.is_some() || buffer >> 32 != u64::from(producer) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let number = self.serial;
        if number == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let file = if opening {
            let entry = self
                .cache
                .get(&buffer)
                .filter(|c| c.size == self.displayed)
                .ok_or(io::ErrorKind::NotFound)?;
            Some(Arc::clone(&entry.file))
        } else {
            None
        };
        Ok((number, file))
    }
}

#[test]
fn modal_receipts_require_the_exact_family_and_sequence_once() {
    let wire = TAG | MODAL_BIT | 3;
    let mut panel = Panel {
        flight: Some((wire, None)),
        ..Default::default()
    };
    for wrong in [TAG | 3, wire - 1, wire + 1] {
        assert!(panel.take_receipt(wrong).is_err());
        assert!(panel.busy());
    }
    assert_eq!(panel.take_receipt(wire).unwrap(), None);
    assert!(!panel.busy());
    assert!(panel.take_receipt(wire).is_err());
}

#[test]
fn modal_input_waits_for_opening_and_removal_but_not_repaints() {
    let id = scene::LayerId::from_binder((1 << 32) + 2).unwrap();
    let wire = TAG | MODAL_BIT | 1;
    let mut p = Panel {
        active: Some((id, [0., 0., 1., 1.])),
        modal: true,
        flight: Some((wire, Some(id))),
        ..Default::default()
    };
    assert!(!p.accepts_input(Some(id)));
    assert!(!p.accepts_input(None));
    assert!(p.holds_dialog(id));
    p.take_receipt(wire).unwrap();
    assert!(p.accepts_input(Some(id)));
    p.flight = Some((wire + 1, Some(id)));
    assert!(p.accepts_input(Some(id)));
    p.take_receipt(wire + 1).unwrap();
    p.flight = Some((wire + 2, None));
    p.modal = false;
    p.active = None;
    assert!(!p.accepts_input(None));
    assert!(p.holds_dialog(id));
    p.take_receipt(wire + 2).unwrap();
    assert!(!p.holds_dialog(id));
    assert!(p.accepts_input(None));
    assert!(!p.accepts_input(Some(id)));
}
