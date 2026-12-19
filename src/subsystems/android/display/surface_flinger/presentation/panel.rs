//! One non-focusable selection panel on the existing private presenter.
//! Never advance an Android buffer on a geometry-only receipt.
use super::*;

pub(super) const TAG: i64 = 1 << 62;
type Geometry = (scene::LayerId, [f32; 4]);

#[derive(Default)]
pub(in crate::subsystems::android::display::surface_flinger) struct Panel {
    serial: i64,
    active: Option<Geometry>,
    flight: Option<Option<scene::LayerId>>,
}

impl Panel {
    pub(super) fn busy(&self) -> bool {
        self.flight.is_some()
    }

    pub(super) fn confirm(
        &mut self,
        receipt: i64,
        queues: &mut BTreeMap<scene::LayerId, Queue>,
        binder: &HostService,
    ) -> io::Result<()> {
        if receipt != TAG + self.serial {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let change = self.flight.take().ok_or(io::ErrorKind::InvalidData)?;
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
        // The panel's pose and the main window's whole extent, which
        // bounds the panel's buffer.
        (mut geometry, full): (Option<Geometry>, [i32; 2]),
        producer: u32,
        queues: &mut BTreeMap<scene::LayerId, Queue>,
        endpoint: &mut UnixStream,
        binder: &HostService,
        idle: bool,
    ) -> io::Result<bool> {
        geometry = geometry.filter(|(id, _)| queues.contains_key(id));
        let next = geometry.and_then(|(id, _)| queues.get_mut(&id).map(|q| (id, q)));
        let mut dims = [0i32; 2];
        let mut submitted = None;
        if let Some((id, q)) = next
            && let Some((f, file)) = q.frames.front()
        {
            let (w, h) = (f.width, f.height);
            if f.buffer >> 32 != u64::from(producer)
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
            unix_rights::send_marked_file(endpoint.as_fd(), file)?;
            dims = [w, h];
            let latch = now()?;
            q.in_flight = Some(latch);
            if let Some(parcel) = stats(id, f, q.previous, true, latch, true) {
                binder.notify_parcel(f.listener, 1, parcel)?;
            }
            submitted = Some(id);
        } else {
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
        endpoint.write_all(&(TAG + self.serial).to_le_bytes())?;
        for n in dims {
            endpoint.write_all(&n.to_le_bytes())?;
        }
        for value in geometry.map_or([0.; 4], |g| g.1) {
            endpoint.write_all(&value.to_le_bytes())?;
        }
        self.active = geometry;
        self.flight = Some(submitted);
        Ok(true)
    }
}
