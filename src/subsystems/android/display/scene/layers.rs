//! Layer ownership, hierarchy, drawing order and collection.
use super::*;

/// The layer that one of an app is placed on, its order there and itself.
type Placed = (LayerId, i32, LayerId);

impl Scene {
    pub(in super::super) fn revoke(&mut self) {
        if !self.layers.is_empty() {
            eprintln!("surfaceflinger: revoked {} scene layers", self.layers.len());
            self.latched = None;
            self.latched_display = None;
            self.projected = None;
            self.layers.clear();
            self.windows = Default::default();
        }
    }

    fn live(&self, id: LayerId) -> Result<&Layer, Error> {
        self.layers
            .get(&id)
            .filter(|layer| layer.handle_alive)
            .ok_or(Error::Missing)
    }

    pub(super) fn owned(&self, owner: u32, id: LayerId) -> Result<&Layer, Error> {
        let layer = self.live(id)?;
        if layer.owner != owner {
            return Err(Error::Owner);
        }
        Ok(layer)
    }

    /// A layer that `owner` may hang its own layers from: another of its own
    /// or the window it draws. This never gives a right over that window.
    pub(super) fn anchor(&self, owner: u32, id: LayerId) -> Result<(), Error> {
        let layer = self.live(id)?;
        if layer.owner == owner {
            return Ok(());
        }
        let window = layer.owner == super::super::window_authority::AUTHORITY
            && !layer.producer_retired
            && layer.flags & TYPE_MASK == BUFFER_STATE
            && layer.metadata.get(&6).map(Vec::as_slice) == Some(&owner.to_le_bytes());
        window.then_some(()).ok_or(Error::Owner)
    }

    /// The process and creation flags of a live layer the app `uid` made.
    pub(in super::super) fn app_layer(&self, id: LayerId, uid: u32) -> Option<(u32, AppLayer)> {
        let layer = self.layers.get(&id).filter(|layer| layer.handle_alive)?;
        (layer.app_uid == Some(uid)).then_some((
            layer.owner,
            AppLayer {
                buffered: layer.flags & TYPE_MASK == BUFFER_STATE,
                filled: layer.flags & TYPE_MASK == EFFECT && layer.flags & NO_COLOR_FILL == 0,
                opaque: layer.flags & OPAQUE != 0,
            },
        ))
    }

    /// The process that draws a live window of the app `uid`.
    pub(in super::super) fn window_producer(&self, id: LayerId, uid: u32) -> Option<u32> {
        let layer = self.layers.get(&id)?;
        if layer.owner != super::super::window_authority::AUTHORITY {
            return None;
        }
        layer
            .producer_pid(uid)
            .filter(|_| layer.accepts_submission())
    }

    /// The window that an app's layer is hung under, if it still is.
    pub(in super::super) fn app_window(&self, mut id: LayerId) -> Option<LayerId> {
        for _ in 0..=MAX_APP_LAYERS {
            let layer = self.layers.get(&id)?;
            if layer.app_uid.is_none() {
                return Some(id);
            }
            id = layer.placement.parent?;
        }
        None
    }

    /// Whether the app has hung a layer of its own under this window.
    pub(in super::super) fn has_children(&self, window: LayerId) -> bool {
        self.layers.values().any(|layer| {
            layer.app_uid.is_some()
                && (layer.placement.parent == Some(window)
                    || layer.placement.relative_to == Some(window))
        })
    }

    /// Whether another window has a surface to draw on, shown or not yet. Its
    /// first frame should not find a queue of this one's to wait for.
    pub(in super::super) fn has_other_surface(&self, window: LayerId) -> bool {
        self.layers.iter().any(|(&id, layer)| {
            id != window
                && layer.app_uid.is_none()
                && layer.handle_alive
                && !layer.producer_retired
                && layer.blast_destination.is_some()
        })
    }

    /// The window and the app's layers on it, back to front, in the window's
    /// own pixels. r1 LayerHierarchy: a relative layer takes its place from
    /// the layer it names, and its geometry and visibility from its parent.
    pub(in super::super) fn app_tree(&self, window: LayerId) -> Vec<Drawn> {
        // One walk finds the layers of apps, each after what it is placed on.
        let mut placed: Vec<Placed> = self
            .layers
            .iter()
            .filter(|(_, layer)| layer.app_uid.is_some())
            .filter_map(|(&id, layer)| {
                let p = &layer.placement;
                Some((p.relative_to.or(p.parent)?, p.z, id))
            })
            .collect();
        placed.sort_unstable();
        let mut out = Vec::new();
        self.visit(window, window, &placed, &mut out, 0);
        out
    }

    fn visit(
        &self,
        id: LayerId,
        window: LayerId,
        placed: &[Placed],
        out: &mut Vec<Drawn>,
        depth: usize,
    ) {
        if depth > MAX_APP_LAYERS {
            return;
        }
        let children = &placed[placed.partition_point(|&(on, ..)| on < id)..];
        let children = &children[..children.partition_point(|&(on, ..)| on == id)];
        let above = children.partition_point(|&(_, z, _)| z < 0);
        for &(.., child) in &children[..above] {
            self.visit(child, window, placed, out, depth + 1);
        }
        out.extend(self.drawn(id, window));
        for &(.., child) in &children[above..] {
            self.visit(child, window, placed, out, depth + 1);
        }
    }

    // LayerSnapshotBuilder: a hidden ancestor hides, alpha multiplies and a
    // crop applies in the space of the layer that has it.
    pub(super) fn drawn(&self, id: LayerId, window: LayerId) -> Option<Drawn> {
        let mut drawn = Drawn {
            id,
            scale: [1.; 2],
            offset: [0.; 2],
            clip: [
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
                f32::INFINITY,
                f32::INFINITY,
            ],
            alpha: 1.,
        };
        let mut cursor = id;
        while cursor != window {
            let p = &self.layers.get(&cursor)?.placement;
            if p.hidden {
                return None;
            }
            let ([sx, sy], [x, y]) = ([p.matrix[0], p.matrix[3]], p.position);
            let [left, top, right, bottom] = p.crop.map(|edge| edge as f32);
            if right > left && bottom > top {
                drawn.clip = [
                    drawn.clip[0].max(left),
                    drawn.clip[1].max(top),
                    drawn.clip[2].min(right),
                    drawn.clip[3].min(bottom),
                ];
            }
            drawn.clip = [
                drawn.clip[0] * sx + x,
                drawn.clip[1] * sy + y,
                drawn.clip[2] * sx + x,
                drawn.clip[3] * sy + y,
            ];
            drawn.scale = [drawn.scale[0] * sx, drawn.scale[1] * sy];
            drawn.offset = [drawn.offset[0] * sx + x, drawn.offset[1] * sy + y];
            drawn.alpha *= p.alpha;
            cursor = p.parent?;
        }
        Some(drawn)
    }

    /// A layer the app hangs under its own window, as a SurfaceView does, or
    /// under another of its layers. The app owns it, so the window's place
    /// stays with the window manager. Without a parent it is never on screen:
    /// r1 lets only privileged callers add roots.
    pub(in super::super) fn create_child(
        &mut self,
        uid: u32,
        pid: u32,
        create: Creation,
    ) -> Result<LayerId, Error> {
        if let Some(parent) = create.parent
            && !self.may_submit(parent, uid, pid)
        {
            self.owned(pid, parent)?;
        }
        let flags = create.flags;
        if !matches!(flags & TYPE_MASK, CONTAINER | BUFFER_STATE | EFFECT)
            || flags & !(TYPE_MASK | HIDDEN | OPAQUE | NO_COLOR_FILL) != 0
        {
            return Err(Error::Unsupported);
        }
        if self.layers.values().filter(|l| l.owner == pid).count() >= MAX_APP_LAYERS {
            return Err(Error::Capacity);
        }
        self.insert(pid, Some(uid), create)
    }

    pub(in super::super) fn create(
        &mut self,
        owner: u32,
        create: Creation,
    ) -> Result<LayerId, Error> {
        let flags = create.flags;
        // SurfaceFlinger creates a buffer-state layer before the producer
        // connects. No pixel storage exists until a buffer is submitted.
        if (!matches!(flags & TYPE_MASK, CONTAINER | BUFFER_STATE)
            && (flags & TYPE_MASK != EFFECT || flags & NO_COLOR_FILL == 0))
            || flags & !(TYPE_MASK | HIDDEN | OPAQUE | NO_COLOR_FILL) != 0
        {
            return Err(Error::Unsupported);
        }
        if let Some(parent) = create.parent {
            self.owned(owner, parent)?;
        }
        self.insert(owner, None, create)
    }

    fn insert(
        &mut self,
        owner: u32,
        app_uid: Option<u32>,
        create: Creation,
    ) -> Result<LayerId, Error> {
        let Creation {
            name,
            flags,
            parent,
            metadata,
        } = create;
        let flags = if flags & TYPE_MASK == BUFFER_STATE {
            flags | NO_COLOR_FILL
        } else {
            flags
        };
        if self.layers.len() >= MAX_LAYERS {
            return Err(Error::Capacity);
        }
        self.next = self.next.checked_add(1).ok_or(Error::Capacity)?;
        let id = LayerId(self.next);
        self.projected = None;
        self.layers.insert(
            id,
            Layer {
                owner,
                app_uid,
                name: format!("{name}#{}", id.0),
                metadata,
                flags,
                handle_alive: true,
                producer_retired: false,
                blast_destination: None,
                modal_extent: None,
                placement: Placement {
                    priority: -1,
                    category: (0, false),
                    selection_strategy: 0,
                    sink: None,
                    parent,
                    relative_to: None,
                    position: [0.; 2],
                    matrix: [1., 0., 0., 1.],
                    crop: [0, 0, -1, -1],
                    corner_radius: 0.,
                    alpha: 1.,
                    can_occlude: false,
                    hidden: flags & HIDDEN != 0,
                    z: 0,
                    layer_stack: u32::MAX,
                    // A parentless app layer is detached, never a display root.
                    attached_to_display: app_uid.is_none() && parent.is_none(),
                },
            },
        );
        Ok(id)
    }

    /// The owner of a live layer.
    pub(in super::super) fn owner(&self, id: LayerId) -> Option<u32> {
        self.layers
            .get(&id)
            .filter(|layer| layer.handle_alive)
            .map(|layer| layer.owner)
    }

    pub(in super::super) fn name(&self, owner: u32, id: LayerId) -> Result<&str, Error> {
        self.owned(owner, id).map(|layer| layer.name.as_str())
    }

    pub(in super::super) fn layer_metadata(
        &self,
        owner: u32,
        id: LayerId,
    ) -> Result<(u32, usize), Error> {
        self.owned(owner, id)
            .map(|layer| (layer.flags, layer.metadata.len()))
    }

    pub(in super::super) fn release(&mut self, id: LayerId) {
        self.projected = None;
        if self.latched == Some(id) {
            self.latched = None;
            self.latched_display = None;
        }
        if let Some(layer) = self.layers.get_mut(&id) {
            layer.handle_alive = false;
            if layer
                .placement
                .sink
                .as_ref()
                .is_some_and(|s| !s.endpoint.handles().is_empty())
            {
                layer.placement.sink = None;
            }
        }
        self.collect_detached();
        if !self.windows.is_empty() {
            let layers = &self.layers;
            let keep = |w: &InputWindow| {
                if w.layer == id && !w.sink.endpoint.handles().is_empty() {
                    return false;
                }
                let mut current = w.layer;
                while let Some(layer) = layers.get(&current) {
                    if let Some(parent) = layer.placement.parent {
                        current = parent;
                    } else {
                        return layer.placement.attached_to_display;
                    }
                }
                false
            };
            // An unrelated release must keep the generation already offered.
            if !self.windows.iter().all(keep) {
                std::sync::Arc::make_mut(&mut self.windows).retain(keep);
            }
        }
    }

    pub(super) fn hidden_by_policy(&self, mut id: LayerId) -> bool {
        while let Some(layer) = self.layers.get(&id) {
            if layer.placement.hidden {
                return true;
            }
            if let Some(parent) = layer.placement.parent {
                id = parent;
            } else {
                return !layer.placement.attached_to_display;
            }
        }
        true
    }

    pub(super) fn collect_detached(&mut self) {
        let mut gone: Vec<_> = self
            .layers
            .iter()
            .filter_map(|(&id, l)| (!l.handle_alive && l.placement.parent.is_none()).then_some(id))
            .collect();
        while let Some(id) = gone.pop() {
            self.projected = None;
            if let Some(layer) = self.layers.remove(&id) {
                eprintln!("surfaceflinger: destroyed layer {:?}", layer.name);
            }
            for (&child, layer) in &mut self.layers {
                if layer.placement.parent == Some(id) {
                    layer.placement.parent = None;
                    layer.placement.attached_to_display = false;
                    if !layer.handle_alive {
                        gone.push(child);
                    }
                }
                if layer.placement.relative_to == Some(id) {
                    layer.placement.relative_to = None;
                }
            }
        }
    }
}
