//! Channel lifetime and input projections for proposed or published placements.
use super::*;

impl Endpoint {
    pub(in super::super) fn channel(&self) -> Option<&Channel> {
        match self {
            Self::Channel(c) => Some(c),
            _ => None,
        }
    }

    pub(in super::super) fn handles(&self) -> &[u32] {
        match self {
            Self::Channel(c) => &c.handles,
            Self::Passive { handles, .. } => {
                if handles[1] == 0 {
                    &handles[..1]
                } else {
                    handles
                }
            }
            Self::Consumer => &[],
        }
    }
}

impl InputSink {
    pub(super) fn historical_probe(&self) -> bool {
        match &self.endpoint {
            Endpoint::Channel(channel) => {
                historical_probe_window(self.uid, &channel.package, channel.flags)
            }
            Endpoint::Passive { package, flags, .. } => {
                historical_probe_window(self.uid, package, *flags)
            }
            Endpoint::Consumer => false,
        }
    }

    pub(in super::super) fn historical_probe_passive(&self) -> bool {
        self.historical_probe()
            && self.config == 29
            && matches!(self.endpoint, Endpoint::Passive { occlusion: 0, .. })
    }

    pub(super) fn requires_channel_retirement(&self) -> bool {
        match &self.endpoint {
            Endpoint::Passive {
                package,
                flags,
                modal_inset,
                ..
            } => {
                modal_inset.is_some()
                    || home_window(self.uid, package, *flags)
                    || self.historical_probe()
            }
            _ => false,
        }
    }

    pub(in super::super) fn managed_parent_of(&self, popup: &Self) -> bool {
        let (Some(base), Some(child)) = (self.endpoint.channel(), popup.endpoint.channel()) else {
            return false;
        };
        !base.panel
            && child.managed_popup.is_some()
            && self.pid == popup.pid
            && self.uid == popup.uid
            && self.scale == popup.scale
            && base.package == child.package
            && base.crop == child.crop
            && base.handles[1] != 0
            && base.handles[1] == child.handles[1]
            && base.handles[0] != child.handles[0]
            && base.handles[2] != child.handles[2]
    }

    pub(super) fn retires_channel(&self, previous: &Self) -> bool {
        if self.uid != previous.uid
            || self.pid != previous.pid
            || self.name != previous.name
            || self.scale != previous.scale
        {
            return false;
        }
        let Endpoint::Passive {
            package,
            flags,
            handles,
            application,
            modal_inset,
            ..
        } = &self.endpoint
        else {
            return false;
        };
        match &previous.endpoint {
            Endpoint::Channel(channel) => {
                (match modal_inset {
                    Some(inset) => channel
                        .managed_popup
                        .is_some_and(|popup| popup.inset == *inset),
                    None => {
                        !channel.panel
                            && (home_window(self.uid, package, *flags) || self.historical_probe())
                    }
                }) && channel.package == *package
                    && channel.flags == *flags
                    && channel.handles[1..] == *handles
                    && channel.application == *application
            }
            Endpoint::Passive { .. } => self.endpoint == previous.endpoint,
            _ => false,
        }
    }

    pub(super) fn reactivates_home_channel(&self, previous: &Self) -> bool {
        if self.uid != previous.uid
            || self.pid != previous.pid
            || self.name != previous.name
            || self.scale != previous.scale
        {
            return false;
        }
        let Some(channel) = self
            .endpoint
            .channel()
            .filter(|channel| channel.home_application)
        else {
            return false;
        };
        match &previous.endpoint {
            Endpoint::Passive {
                package,
                flags,
                handles,
                application,
                modal_inset: None,
                ..
            } => {
                previous.config == 157
                    && home_window(previous.uid, package, *flags)
                    && channel.package == *package
                    && channel.flags == *flags
                    && channel.handles[1..] == *handles
                    && channel.application == *application
            }
            Endpoint::Channel(old) => old.home_application && old == channel,
            _ => false,
        }
    }
}

impl Layer {
    pub(super) fn historical_probe(&self) -> bool {
        self.placement
            .sink
            .as_ref()
            .is_some_and(InputSink::historical_probe)
    }
}

impl InputWindow {
    pub(in super::super) fn is_overlay(&self) -> bool {
        self.sink
            .endpoint
            .channel()
            .and_then(|channel| channel.dialog)
            .is_some_and(|dialog| dialog.overlay.is_some())
    }
}

impl Scene {
    /// The windows without focus attached to `parent`, front to back.
    pub(in super::super) fn overlays<'a>(
        &'a self,
        parent: &'a InputWindow,
    ) -> impl Iterator<Item = (&'a InputWindow, Dialog)> + 'a {
        let owner = parent.sink.endpoint.channel();
        self.windows.iter().filter_map(move |w| {
            let channel = w.sink.endpoint.channel()?;
            let dialog = channel.dialog.filter(|d| d.overlay.is_some())?;
            (!w.hidden
                && w.alpha > 0.
                && dialog.base == parent.layer
                && channel.handles == [0; 3]
                && owner?.handles == [0; 3]
                && channel.package == owner?.package
                && (w.sink.uid, w.sink.pid) == (parent.sink.uid, parent.sink.pid)
                && w.inverse_scale == parent.inverse_scale
                && self.may_submit(w.layer, w.sink.uid, w.sink.pid))
            .then_some((w, dialog))
        })
    }

    /// The dialog that owns the input over `main`.
    pub(in super::super) fn dialog(&self, main: &InputWindow) -> Option<(&InputWindow, Dialog)> {
        self.dialog_stack(main).next()
    }

    /// Every dialog open over `main`, front to back. One that does not
    /// belong to it hides those below.
    pub(in super::super) fn dialogs(&self, main: &InputWindow) -> Vec<(&InputWindow, Dialog)> {
        self.dialog_stack(main).collect()
    }

    // Focus only needs the top dialog. Composition needs the whole visible
    // prefix. Both must stop at the first unrelated visible window.
    fn dialog_stack<'a>(
        &'a self,
        main: &InputWindow,
    ) -> impl Iterator<Item = (&'a InputWindow, Dialog)> {
        let base = main.sink.endpoint.channel().filter(|base| {
            self.windows.len() >= 2
                && self.latched == Some(main.layer)
                && !base.panel
                && self.may_submit(main.layer, main.sink.uid, main.sink.pid)
        });
        let candidates = if base.is_some() {
            self.windows.as_slice()
        } else {
            &[]
        };
        candidates
            .iter()
            .take_while(move |w| w.layer != main.layer)
            .filter(|w| !w.hidden && w.alpha > 0. && !w.is_overlay())
            .map_while(move |top| {
                let base = base?;
                let channel = top.sink.endpoint.channel()?;
                let dialog = channel.dialog?;
                let same_parent = if base.handles == [0; 3] {
                    channel.handles == [0; 3] && channel.managed_popup.is_none()
                } else {
                    main.sink.managed_parent_of(&top.sink)
                };
                (channel.panel
                    && same_parent
                    && dialog.base == main.layer
                    && channel.package == base.package
                    && top.sink.uid == main.sink.uid
                    && top.sink.pid == main.sink.pid
                    && top.inverse_scale == main.inverse_scale
                    && self.may_submit(top.layer, top.sink.uid, top.sink.pid))
                .then_some((top, dialog))
            })
    }

    // Window order is front to back. Only the admitted Input panel above
    // its own main surface can be sampled. Coordinates here are display
    // pixels, independent of the main Canvas backing scale.
    pub(in super::super) fn input_panel(&self, main: &InputWindow) -> Option<(LayerId, [f32; 4])> {
        let package = crate::android::visual_fixture::VisualFixture::Input.package();
        let channel = main.sink.endpoint.channel()?;
        let display = self.latched_display?;
        let full = [0, 0, display.width as i32, display.height as i32];
        if channel.package != package || channel.panel || self.latched != Some(main.layer) {
            return None;
        }
        for w in self.windows.iter().take_while(|w| w.layer != main.layer) {
            let panel = match &w.sink.endpoint {
                Endpoint::Channel(c) => c.panel && c.dialog.is_none() && c.package == package,
                Endpoint::Passive {
                    package: name,
                    flags: 0x41800208,
                    ..
                } => name == package,
                _ => false,
            };
            if !panel
                || w.hidden
                || w.alpha <= 0.
                || w.sink.pid != main.sink.pid
                || w.sink.uid != main.sink.uid
                || !self.may_submit(w.layer, w.sink.uid, w.sink.pid)
            {
                continue;
            }
            let mut next = Some(w.layer);
            let (mut x, mut y, mut scale) = (0., 0., 1.);
            while let Some(id) = next {
                let p = &self.layers.get(&id)?.placement;
                if p.hidden
                    || p.relative_to.is_some()
                    || p.corner_radius != 0.
                    || !(matches!(p.crop, [0, 0, -1, -1] | [0, 0, 0, 0]) || p.crop == full)
                {
                    return None;
                }
                x = x * p.matrix[0] + p.position[0];
                y = y * p.matrix[3] + p.position[1];
                scale *= p.matrix[0];
                next = p.parent;
            }
            return Some((w.layer, [x, y, scale, w.alpha]));
        }
        None
    }

    pub(super) fn input_windows(
        &self,
        changes: &BTreeMap<LayerId, Placement>,
        display: super::super::DisplayConfiguration,
    ) -> Result<Vec<InputWindow>, Error> {
        let at = |id: LayerId| {
            changes
                .get(&id)
                .unwrap_or_else(|| &self.layers[&id].placement)
        };
        let mut ordered = Vec::new();
        // Each ordered window keeps its own root-first slice. Detached
        // windows only need the current path during validation.
        let mut paths = Vec::new();
        for (&id, layer) in &self.layers {
            let p = changes.get(&id).unwrap_or(&layer.placement);
            let Some(sink) = &p.sink else { continue };
            if let Some(channel) = sink.endpoint.channel() {
                if !self.producer(id, sink.uid, sink.pid)
                    || self.owned(layer.owner, channel.crop).is_err()
                {
                    return Err(Error::Owner);
                }
                if p.crop != [0, 0, -1, -1] {
                    return Err(Error::Unsupported);
                }
            } else if matches!(sink.endpoint, Endpoint::Passive { .. }) {
                // The WMS owns placement. Metadata on a live buffer layer binds
                // the application identity independently of the input token.
                if !self.producer(id, sink.uid, sink.pid) {
                    return Err(Error::Owner);
                }
                if p.crop != [0, 0, -1, -1] {
                    return Err(Error::Unsupported);
                }
            } else if sink.pid != layer.owner {
                return Err(Error::Owner);
            } else if p.z != i32::MIN
                || p.crop != [0, 0, -1, -1]
                || layer.flags & TYPE_MASK != CONTAINER
            {
                return Err(Error::Unsupported);
            }
            let passive_modal = matches!(
                sink.endpoint,
                Endpoint::Passive {
                    modal_inset: Some(_),
                    ..
                }
            );
            let panel = passive_modal
                || sink.endpoint.channel().is_some_and(|c| c.panel)
                || matches!(
                    sink.endpoint,
                    Endpoint::Passive {
                        flags: 0x41800208,
                        ..
                    }
                );
            let managed_popup = passive_modal
                || sink
                    .endpoint
                    .channel()
                    .is_some_and(|c| c.managed_popup.is_some());
            let mut origin = [0.0f32; 2];
            let leash = if managed_popup {
                p.parent
                    .and_then(|container| at(container).parent)
                    .filter(|id| self.layers[id].flags & TYPE_MASK == EFFECT)
            } else {
                None
            };
            let mut animation_scale = 1.;
            let start = paths.len();
            let mut can_occlude = false;
            let mut hidden = false;
            let mut alpha = 1.;
            let mut inverse_scale = 1.;
            let x = display.width as i32 * 10;
            let y = display.height as i32 * 10;
            let mut region = [-x, -y, x, y];
            let mut cursor = id;
            // The traversal already holds this layer. At each parent use
            // its staged placement, keeping ownership on the actual layer.
            let mut ancestor = layer;
            let mut placement = p;
            loop {
                if (!panel && placement.position != [0., 0.]) || placement.relative_to.is_some() {
                    return Err(Error::Unsupported);
                }
                let animation = leash == Some(cursor);
                if animation
                    && (ancestor.owner != layer.owner
                        || ancestor.flags & NO_COLOR_FILL == 0
                        || !ancestor.metadata.is_empty()
                        || placement.sink.is_some())
                {
                    return Err(Error::Owner);
                }
                if animation
                    && (placement.corner_radius != 0.
                        || !matches!(placement.crop, [0, 0, -1, -1] | [0, 0, 0, 0]))
                {
                    return Err(Error::Unsupported);
                }
                if placement.matrix != [1., 0., 0., 1.] {
                    let [factor, skew_x, skew_y, factor_y] = placement.matrix;
                    if animation {
                        if [skew_x, skew_y] != [0., 0.]
                            || factor != factor_y
                            || !(0.9..=1.).contains(&factor)
                        {
                            return Err(Error::Unsupported);
                        }
                        animation_scale = factor;
                    } else if matches!(sink.endpoint, Endpoint::Consumer)
                        || inverse_scale != 1.
                        || [skew_x, skew_y] != [0., 0.]
                        || factor_y != factor
                        || !super::super::compatibility::SCALES
                            .iter()
                            .any(|&(_, value)| value == factor)
                    {
                        return Err(Error::Unsupported);
                    } else {
                        inverse_scale = 1. / factor;
                    }
                }
                if managed_popup {
                    origin[0] = origin[0] * placement.matrix[0] + placement.position[0];
                    origin[1] = origin[1] * placement.matrix[3] + placement.position[1];
                }
                paths.push((placement.z, cursor));
                can_occlude |= placement.can_occlude;
                hidden |= placement.hidden;
                alpha *= placement.alpha;
                let [l, t, r, b] = placement.crop;
                if r > l && b > t {
                    region = [
                        region[0].max(l),
                        region[1].max(t),
                        region[2].min(r),
                        region[3].min(b),
                    ];
                }
                if let Some(parent) = placement.parent {
                    cursor = parent;
                    ancestor = &self.layers[&parent];
                    placement = changes.get(&parent).unwrap_or(&ancestor.placement);
                } else {
                    if let Some(channel) = sink.endpoint.channel() {
                        if !paths[start..]
                            .iter()
                            .skip(1)
                            .any(|&(_, ancestor)| ancestor == channel.crop)
                        {
                            eprintln!("surfaceflinger: invalid crop ancestor for {id:?}");
                            return Err(Error::Owner);
                        }
                        // The app's buffer, in its own scale, maps back to the
                        // display. Clip to the inherited bounds after latch.
                        if self.latched == Some(id) && !sink.historical_probe() {
                            let shown =
                                |extent: i32| (extent as f32 / inverse_scale).round() as i32;
                            region = [
                                region[0].max(0),
                                region[1].max(0),
                                region[2]
                                    .min(display.width as i32)
                                    .min(shown(channel.extent[0])),
                                region[3]
                                    .min(display.height as i32)
                                    .min(shown(channel.extent[1])),
                            ];
                        } else {
                            region = [0; 4];
                        }
                    }
                    if matches!(sink.endpoint, Endpoint::Passive { .. }) {
                        region = [0; 4];
                    }
                    if placement.attached_to_display && placement.layer_stack == 0 {
                        if region[0] >= region[2] || region[1] >= region[3] {
                            region = [0; 4];
                        }
                        if ordered.len() >= 32 {
                            return Err(Error::Capacity);
                        }
                        paths[start..].reverse();
                        let pose = if managed_popup {
                            Some(ManagedPose {
                                origin,
                                scale: compat_factor(inverse_scale).ok_or(Error::Unsupported)?
                                    * animation_scale,
                                leash,
                            })
                        } else {
                            None
                        };
                        ordered.push((
                            start..paths.len(),
                            InputWindow {
                                inverse_scale,
                                layer: id,
                                sink: sink.clone(),
                                can_occlude,
                                hidden,
                                alpha,
                                region,
                            },
                            pose,
                        ));
                    } else {
                        paths.truncate(start);
                    }
                    break;
                }
            }
        }
        ordered.sort_unstable_by(|a, b| paths[b.0.clone()].cmp(&paths[a.0.clone()]));
        for i in 0..ordered.len() {
            let (above, below) = ordered.split_at_mut(i + 1);
            let (_, window, pose) = &mut above[i];
            let Some(popup) = window.sink.endpoint.channel().and_then(|c| c.managed_popup) else {
                continue;
            };
            let mut parents = below
                .iter()
                .filter(|(_, base, _)| !base.hidden && base.sink.managed_parent_of(&window.sink));
            let Some((_, base, _)) = parents.next() else {
                if window.hidden {
                    window.region = [0; 4];
                    continue;
                }
                return Err(Error::Owner);
            };
            if parents.next().is_some()
                || self.latched != Some(base.layer)
                || base.inverse_scale != window.inverse_scale
                || !self.may_submit(base.layer, base.sink.uid, base.sink.pid)
            {
                return Err(Error::Owner);
            }
            let pose = pose.ok_or(Error::Invalid)?;
            let base_parent = at(base.layer).parent;
            let container = at(window.layer).parent.filter(|id| {
                let layer = &self.layers[id];
                layer.flags & TYPE_MASK == CONTAINER
                    && layer.owner == self.layers[&window.layer].owner
                    && layer.metadata.is_empty()
                    && at(*id).sink.is_none()
            });
            if let Some(leash) = pose.leash {
                // SurfaceAnimator inserts the effect layer between the
                // window container and its original parent. Authorize only
                // this exact relation to the already bound base.
                if base_parent.is_none()
                    || container.is_none_or(|id| at(id).parent != Some(leash))
                    || at(leash).parent != base_parent
                {
                    return Err(Error::Owner);
                }
            }
            let frame_origin = pose.content_origin(popup.inset);
            // Outside an authenticated leash, preserve the static integral
            // pose contract. Inside it, keep the precise animation transform.
            let limit = display.width.max(display.height) as f32 * 2.;
            if pose.origin.iter().chain(&frame_origin).any(|v| {
                !v.is_finite() || v.abs() > limit || (pose.leash.is_none() && v.fract() != 0.)
            }) {
                return Err(Error::Unsupported);
            }
            let dialog = Dialog {
                overlay: None,
                base: base.layer,
                origin: pose.origin.map(|v| (v + 0.5) as i32),
                frame_origin: frame_origin.map(|v| (v + 0.5) as i32),
                dim: 0.,
                managed_pose: Some(pose),
            };
            let extent = self.layers[&window.layer].modal_extent;
            let Endpoint::Channel(channel) = &mut window.sink.endpoint else {
                unreachable!()
            };
            if extent.is_some()
                && let Some(old) = self.windows.iter().find(|old| old.layer == window.layer)
                && let Some(old_channel) = old.sink.endpoint.channel()
            {
                let previous = old_channel.dialog.ok_or(Error::Owner)?;
                if previous.base != dialog.base
                    || old_channel.handles != channel.handles
                    || old_channel.managed_popup != Some(popup)
                {
                    return Err(Error::Unsupported);
                }
                if previous != dialog {
                    let old_pose = previous.managed_pose.ok_or(Error::Invalid)?;
                    let animation_change = match (old_pose.leash, pose.leash) {
                        (None, Some(_)) => true,
                        (Some(old), Some(new)) => old == new,
                        (Some(_), None) => {
                            base_parent.is_some()
                                && container.is_some_and(|id| at(id).parent == base_parent)
                        }
                        (None, None) => false,
                    };
                    if !animation_change {
                        return Err(Error::Unsupported);
                    }
                }
            }
            channel.dialog = Some(dialog);
            channel.extent = extent.unwrap_or([0; 2]);
            window.region = [0; 4];
            if let Some(extent) = extent {
                let frame = channel.managed_frame(extent).ok_or(Error::Invalid)?;
                if !contains_region(base.region, frame) {
                    return Err(Error::Unsupported);
                }
                let region = popup
                    .region
                    .map(|edge| (edge as f32 * pose.scale + 0.5).floor() as i32);
                let [x, y] = dialog.frame_origin;
                window.region = [
                    (region[0] + x).max(base.region[0]),
                    (region[1] + y).max(base.region[1]),
                    (region[2] + x).min(base.region[2]),
                    (region[3] + y).min(base.region[3]),
                ];
                if window.region[0] >= window.region[2] || window.region[1] >= window.region[3] {
                    window.region = [0; 4];
                }
            }
        }
        Ok(ordered.into_iter().map(|(_, window, _)| window).collect())
    }
}
