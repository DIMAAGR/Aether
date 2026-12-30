//! Producer identity, submission rights and latching.
use super::*;
use crate::core::constants::android::window::MAX_BUFFER_EDGE;

impl Layer {
    // Read the exact owner fields from this borrow. Callers with a known
    // PID must still match it, and identity alone never authorizes submission.
    pub(super) fn producer_pid(&self, uid: u32) -> Option<u32> {
        if !self.handle_alive
            || self.flags & TYPE_MASK != BUFFER_STATE
            || self.metadata.get(&1).map(Vec::as_slice) != Some(&uid.to_le_bytes())
        {
            return None;
        }
        let pid = u32::from_le_bytes(self.metadata.get(&6)?.as_slice().try_into().ok()?);
        (pid != 0).then_some(pid)
    }

    pub(super) fn accepts_submission(&self) -> bool {
        !self.producer_retired && !self.historical_probe()
    }
}

impl Scene {
    // WindowSurfaceController sets OWNER_UID and OWNER_PID at creation.
    // Producer rights never include control of the WindowManager hierarchy.
    // Losing the drawing endpoint does not destroy WMS's SurfaceControl.
    // Keep placement available for detach, but never reopen its queue.
    pub(in super::super) fn retire_producer(&mut self, id: LayerId) {
        if let Some(layer) = self.layers.get_mut(&id) {
            layer.producer_retired = true;
            self.projected = None;
            if self.latched == Some(id) {
                self.latched = None;
                self.latched_display = None;
            }
        }
    }

    // A one-way Binder transaction has no caller PID. The live layer
    // handle and UID authorize setup only. Submission still needs the
    // allocator-backed producer PID and a matching first destination.
    pub(in super::super) fn configure_blast(
        &mut self,
        id: LayerId,
        uid: u32,
        size: [i32; 2],
    ) -> bool {
        let Some(layer) = self.layers.get_mut(&id) else {
            return false;
        };
        if layer.owner != super::super::window_authority::AUTHORITY
            || !layer.handle_alive
            || layer.producer_retired
            || layer.flags & TYPE_MASK != BUFFER_STATE
            || layer.metadata.get(&1).map(Vec::as_slice) != Some(&uid.to_le_bytes())
            || layer.blast_destination.is_some_and(|old| old != size)
        {
            return false;
        }
        layer.blast_destination = Some(size);
        true
    }

    pub(in super::super) fn blast_destination(&self, id: LayerId) -> Option<[i32; 2]> {
        self.layers.get(&id)?.blast_destination
    }

    pub(in super::super) fn may_submit(&self, id: LayerId, uid: u32, pid: u32) -> bool {
        self.producer_layer(id, uid, pid)
            .is_some_and(Layer::accepts_submission)
    }

    pub(in super::super) fn producer(&self, id: LayerId, uid: u32, pid: u32) -> bool {
        self.producer_layer(id, uid, pid).is_some()
    }

    fn producer_layer(&self, id: LayerId, uid: u32, pid: u32) -> Option<&Layer> {
        self.layers
            .get(&id)
            .filter(|layer| pid != 0 && layer.producer_pid(uid) == Some(pid))
    }

    // LayerSnapshotBuilder visits reachable input layers in reverse Z.
    // Derive the complete result against the proposed placements before
    // publishing anything, including changes to an ancestor of a sink.
    pub(in super::super) fn latch(
        &mut self,
        id: LayerId,
        display: super::super::DisplayConfiguration,
    ) -> Result<(), Error> {
        if !self.layers.get(&id).is_some_and(|layer| {
            layer.handle_alive
                && !layer.producer_retired
                && !layer.historical_probe()
                && layer.flags & TYPE_MASK == BUFFER_STATE
        }) {
            return Err(Error::Owner);
        }
        if self.latched == Some(id) && self.latched_display == Some(display) {
            return Ok(());
        }
        let previous = self.latched.replace(id);
        match self.input_windows(&BTreeMap::new(), display) {
            Ok(windows) => {
                self.windows = std::sync::Arc::new(windows);
                self.latched_display = Some(display);
                self.projected = Some(display);
                Ok(())
            }
            Err(error) => {
                self.latched = previous;
                Err(error)
            }
        }
    }

    pub(in super::super) fn accepts_managed_popup_extent(
        &self,
        id: LayerId,
        extent: [i32; 2],
    ) -> bool {
        let Some(window) = self.windows.iter().find(|w| w.layer == id) else {
            return false;
        };
        let Some(channel) = window.sink.endpoint.channel() else {
            return false;
        };
        let Some(dialog) = channel.dialog else {
            return false;
        };
        let Some(base) = self.windows.iter().find(|w| w.layer == dialog.base) else {
            return false;
        };
        self.latched == Some(base.layer)
            && base.sink.managed_parent_of(&window.sink)
            && self.may_submit(id, window.sink.uid, window.sink.pid)
            && extent
                .into_iter()
                .all(|edge| (1..=MAX_BUFFER_EDGE).contains(&edge))
            && channel
                .managed_frame(extent)
                .is_some_and(|frame| contains_region(base.region, frame))
    }

    /// Publish input dimensions only after the existing panel presenter has
    /// confirmed the actual buffer. The scene's layer keeps this projection.
    pub(in super::super) fn latch_managed_popup(
        &mut self,
        id: LayerId,
        extent: [i32; 2],
        display: super::super::DisplayConfiguration,
    ) -> Result<(), Error> {
        if !self.accepts_managed_popup_extent(id, extent) {
            return Err(Error::Owner);
        }
        let layer = self.layers.get_mut(&id).ok_or(Error::Missing)?;
        if layer.modal_extent == Some(extent) {
            return Ok(());
        }
        let previous = layer.modal_extent.replace(extent);
        match self.input_windows(&BTreeMap::new(), display) {
            Ok(windows) => {
                self.windows = std::sync::Arc::new(windows);
                self.projected = Some(display);
                Ok(())
            }
            Err(error) => {
                self.layers.get_mut(&id).ok_or(Error::Missing)?.modal_extent = previous;
                Err(error)
            }
        }
    }
}
