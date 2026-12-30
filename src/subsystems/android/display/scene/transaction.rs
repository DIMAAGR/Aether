//! Validate the entire candidate scene before publishing any placement.
use super::*;

impl Scene {
    /// Whether any layer now has another place, content of its own aside.
    pub(in super::super) fn apply(
        &mut self,
        owner: u32,
        changes: Vec<(LayerId, Update)>,
        display: super::super::DisplayConfiguration,
    ) -> Result<bool, Error> {
        // A rejected transaction leaves all placements, including unchanged
        // layers on the dependency paths, intact.
        let mut placements = BTreeMap::new();
        for (id, update) in changes {
            let current = self.owned(owner, id)?;
            let next = placements
                .entry(id)
                .or_insert_with(|| current.placement.clone());
            // A single display mode leaves no alternative refresh rate to select.
            if let Some(priority) = update.priority {
                next.priority = priority;
            }
            if let Some(category) = update.category {
                next.category = category;
            }
            if let Some(strategy) = update.selection_strategy {
                next.selection_strategy = strategy;
            }
            // WMS can remove a dead producer with reparent(null). Its
            // previous crop is no longer an ancestor. Retire the old channel
            // in the candidate, never exempt a new channel from validation.
            if update.parent == Some(None) && update.sink.is_none() {
                next.sink = None;
            }
            if let Some(sink) = update.sink {
                let coalesced = update.coalesced_historical_retirement
                    && next.sink.is_none()
                    && sink.historical_probe_passive();
                if sink.requires_channel_retirement()
                    && !coalesced
                    && next
                        .sink
                        .as_ref()
                        .is_none_or(|previous| !sink.retires_channel(previous))
                {
                    return Err(Error::Owner);
                }
                if sink
                    .endpoint
                    .channel()
                    .is_some_and(|channel| channel.home_application)
                    && next
                        .sink
                        .as_ref()
                        .is_none_or(|previous| !sink.reactivates_home_channel(previous))
                {
                    return Err(Error::Owner);
                }
                next.sink = Some(sink);
            }
            if let Some(parent) = update.parent {
                if let Some(parent) = parent {
                    self.anchor(owner, parent)?;
                }
                next.parent = parent;
                next.attached_to_display = false;
            }
            if let Some((z, relative_to)) = update.z {
                if let Some(relative) = relative_to {
                    self.anchor(owner, relative)?;
                }
                next.z = z;
                next.relative_to = relative_to;
            }
            if let Some(position) = update.position {
                next.position = position;
            }
            if let Some(matrix) = update.matrix {
                next.matrix = matrix;
            }
            if let Some(radius) = update.corner_radius {
                if !radius.is_finite() || radius < 0. {
                    return Err(Error::Invalid);
                }
                next.corner_radius = radius;
            }
            if let Some(crop) = update.crop {
                next.crop = crop;
            }
            if let Some(alpha) = update.alpha {
                next.alpha = alpha;
            }
            if let Some(value) = update.can_occlude {
                next.can_occlude = value;
            }
            if let Some(hidden) = update.hidden {
                next.hidden = hidden;
            }
            if let Some(layer_stack) = update.layer_stack {
                next.layer_stack = layer_stack;
            }
            if !next
                .position
                .into_iter()
                .chain(next.matrix)
                .chain([next.alpha])
                .all(f32::is_finite)
                || !(0. ..=1.).contains(&next.alpha)
            {
                return Err(Error::Invalid);
            }
        }
        // Each frame of an app's video layer comes with a transaction that
        // often moves nothing. Then the scene in place is the candidate.
        let moved = placements
            .iter()
            .any(|(id, next)| *next != self.layers[id].placement);
        let settled = self.projected == Some(display) && !moved;
        for &id in placements.keys().filter(|_| !settled) {
            for relative in [false, true] {
                let mut cursor = Some(id);
                // The original scene is valid. Any new loop reachable here
                // cannot terminate within the number of existing objects.
                for _ in 0..=self.layers.len() {
                    let Some(node) = cursor else { break };
                    let p = placements
                        .get(&node)
                        .unwrap_or_else(|| &self.layers[&node].placement);
                    cursor = if relative { p.relative_to } else { p.parent };
                }
                if cursor.is_some() {
                    return Err(Error::Invalid);
                }
            }
        }
        let windows = if settled {
            None
        } else {
            Some(self.input_windows(&placements, display)?)
        };
        self.latched_display = self.latched.map(|_| display);
        if let Some(windows) = windows.filter(|windows| *windows != *self.windows) {
            eprintln!("surfaceflinger: input windows={}", windows.len());
            self.windows = std::sync::Arc::new(windows);
        }
        self.projected = Some(display);
        if moved {
            for (&id, placement) in &mut placements {
                let layer = self.layers.get_mut(&id).expect("validated layer");
                std::mem::swap(&mut layer.placement, placement);
            }
        }
        for id in placements.into_keys() {
            let layer = &self.layers[&id];
            let placement = &layer.placement;
            eprintln!(
                "surfaceflinger: updated layer {:?} position={:?} z={} crop={:?} alpha={} hidden={} hidden_by_policy={}",
                layer.name,
                placement.position,
                placement.z,
                placement.crop,
                placement.alpha,
                placement.hidden,
                self.hidden_by_policy(id),
            );
        }
        // Releasing a handle collects at once, so only a new place can leave
        // a dead layer without its parent here.
        if moved {
            self.collect_detached();
        }
        Ok(moved)
    }
}
