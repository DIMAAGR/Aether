//! Submit a single overlay or modal transition per receipt.
use super::*;
use crate::core::constants::android::memory::SHM_ALIGNMENT;

impl Panel {
    /// One step towards the wanted overlays, back to front: withdraw one,
    /// submit the next buffer of one or move one. One receipt per step.
    pub(in super::super) fn update_overlays(
        &mut self,
        (wanted, bounds): (&[Geometry], [i32; 2]),
        producer: u32,
        queues: &mut BTreeMap<scene::LayerId, Queue>,
        endpoint: &mut UnixStream,
        mut send: impl FnMut(u32, u32, Parcel) -> io::Result<()>,
        idle: bool,
    ) -> io::Result<bool> {
        if self.busy() || self.serial >= (1 << SLOT_SHIFT) - 1 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if std::mem::take(&mut self.yielded) && !idle {
            return Ok(false);
        }
        let kept = |id| wanted.iter().any(|(layer, _)| *layer == id);
        let gone = |slot: &Option<Geometry>| {
            slot.is_some_and(|(id, _)| !kept(id) || !queues.contains_key(&id))
        };
        let (slot, geometry, submitted, dims) = if let Some(slot) =
            self.overlays.iter().position(gone)
        {
            self.leaving = self.overlays[slot].take().map(|(id, _)| id);
            if let Some(id) = &self.leaving {
                self.revealed.remove(id);
            }
            (slot, None, None, [0; 2])
        } else {
            let mut step = None;
            for &(id, pose) in wanted {
                let Some(q) = queues.get_mut(&id) else {
                    continue;
                };
                let held = self
                    .overlays
                    .iter()
                    .position(|slot| slot.is_some_and(|(layer, _)| layer == id));
                if let Some((f, file)) = q.frames.front() {
                    // A repaint keeps its slot even if an earlier slot is now empty.
                    let Some(slot) =
                        held.or_else(|| self.overlays.iter().position(Option::is_none))
                    else {
                        continue;
                    };
                    let (w, h) = (f.width, f.height);
                    if f.buffer >> 32 != u64::from(producer)
                        || !matches!(f.format, 1 | 2)
                        || f.dataspace != 0
                        // The shadow of a dialog may reach past the display.
                        || !(1..=bounds[0] * 2).contains(&w)
                        || !(1..=bounds[1] * 2).contains(&h)
                        || i64::from(f.stride) * i64::from(h) * 4 > scene::MAX_MODAL_BYTES
                        || f.stride != (w + 3) & !3
                        || f.crop != [0; 4]
                        || f.destination != [0, 0, w, h]
                        || !readonly_shm(file, ((f.stride * h * 4) as u64).next_multiple_of(SHM_ALIGNMENT))?
                    {
                        eprintln!("surfaceflinger: rejected overlay {f:?}");
                        return Err(io::ErrorKind::InvalidData.into());
                    }
                    unix_rights::send_marked_file(endpoint.as_fd(), readable(f, file)?.as_ref())?;
                    let latch = now()?;
                    q.in_flight = Some(latch);
                    if let Some(parcel) = stats(id, f, q.previous, true, latch, true) {
                        send(f.listener, 1, parcel)?;
                    }
                    step = Some((slot, Some((id, pose)), Some(id), [w, h]));
                    break;
                }
                if let Some(slot) = held
                    && self.overlays[slot] != Some((id, pose))
                {
                    step = Some((slot, Some((id, pose)), None, [0; 2]));
                    break;
                }
            }
            let Some(step) = step else {
                return Ok(false);
            };
            step
        };
        if submitted.is_none() {
            endpoint.write_all(&[2])?;
        }
        self.serial += 1;
        let wire = TAG | ((slot as i64 + 1) << SLOT_SHIFT) | self.serial;
        write_panel(endpoint, producer, wire, dims, geometry, None)?;
        self.overlays[slot] = geometry;
        self.flight = Some((wire, submitted));
        self.yielded = true;
        Ok(true)
    }

    pub(in super::super) fn update(
        &mut self,
        Overlay {
            mut geometry,
            bounds: full,
            modal,
            managed_pose,
        }: Overlay,
        producer: u32,
        queues: &mut BTreeMap<scene::LayerId, Queue>,
        endpoint: &mut UnixStream,
        mut send: impl FnMut(u32, u32, Parcel) -> io::Result<()>,
        idle: bool,
    ) -> io::Result<bool> {
        geometry = geometry.filter(|(id, _)| queues.contains_key(id));
        if self.busy() || self.serial >= MODAL_BIT - 1 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut base_file = None;
        let mut base_frame = 0;
        let mut dim = 0.;
        let mut limit = full;
        if let Some((base, darkness)) = modal {
            if self.modal_base.is_some_and(|old| old != base) {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            if self.active.is_some() && self.active.map(|g| g.0) != geometry.map(|g| g.0) {
                // Remove the preceding generation before mapping its replacement.
                geometry = None;
            }
            if geometry.is_none() && !self.modal() {
                return Ok(false);
            }
            let q = queues.get(&base).ok_or(io::ErrorKind::NotFound)?;
            // The shadow may reach past the display. Bytes are the limit.
            limit = [16384; 2];
            let opening = geometry.is_some() && !self.modal();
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
                    // A dialog that changes size can still owe a frame of the
                    // one before. The next frame replaces it.
                    && ((managed_pose && [w, h] != full)
                        || i64::from(f.stride) * i64::from(h) * 4 > scene::MAX_MODAL_BYTES))
                || !matches!(f.format, 1 | 2)
                || f.dataspace != 0
                || !(1..=limit[0]).contains(&w)
                || !(1..=limit[1]).contains(&h)
                || f.stride != (w + 3) & !3
                || f.crop != [0; 4]
                || f.destination != [0, 0, w, h]
                || !readonly_shm(
                    file,
                    ((f.stride * h * 4) as u64).next_multiple_of(SHM_ALIGNMENT),
                )?
            {
                eprintln!("surfaceflinger: rejected panel {f:?}");
                return Err(io::ErrorKind::InvalidData.into());
            }
            let file = readable(f, file)?;
            if let Some(base) = base_file {
                unix_rights::send_modal_files(endpoint.as_fd(), &file, &base)?;
            } else {
                unix_rights::send_marked_file(endpoint.as_fd(), &file)?;
            }
            dims = [w, h];
            let latch = now()?;
            q.in_flight = Some(latch);
            if let Some(parcel) = stats(id, f, q.previous, true, latch, true) {
                send(f.listener, 1, parcel)?;
            }
            submitted = Some(id);
        } else {
            // Only the managed animation of a displayed, retained modal
            // may change pose without another Android buffer submission.
            if modal.is_some()
                && geometry.is_some()
                && (!managed_pose
                    || !self.modal()
                    || self.displayed_modal() != geometry.map(|g| g.0))
            {
                return Ok(false);
            }
            if geometry.map(|g| g.0) != self.active.map(|g| g.0) {
                geometry = None;
            }
            if geometry == self.active || (!idle && geometry.is_some() && !managed_pose) {
                return Ok(false);
            }
            endpoint.write_all(&[2])?;
        }
        self.serial += 1;
        let wire = TAG | self.serial | if modal.is_some() { MODAL_BIT } else { 0 };
        write_panel(
            endpoint,
            producer,
            wire,
            dims,
            geometry,
            modal.map(|_| (base_frame, dim)),
        )?;
        if let Some((base, _)) = modal
            && self.modal() != geometry.is_some()
        {
            let q = queues.get_mut(&base).ok_or(io::ErrorKind::NotFound)?;
            q.gesture = None;
            if let Keys::Local(held) = &mut q.keys {
                held.clear();
            }
        }
        if let Some((base, _)) = modal {
            self.modal_base = Some(base);
        }
        self.active = geometry;
        self.flight = Some((wire, submitted));
        Ok(true)
    }
}

impl Queue {
    pub(in super::super) fn modal_base(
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
            let shown = (self.shown.as_ref()).filter(|image| image.buffer == buffer);
            Some(match shown {
                Some(image) if image.slot.is_some() => image.clone().readable()?.file,
                _ => Arc::clone(&entry.file),
            })
        } else {
            None
        };
        Ok((number, file))
    }
}
