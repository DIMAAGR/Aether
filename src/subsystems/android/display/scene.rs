//! Session compositor state. Android references are capabilities to scene objects;
//! the scene owns their hierarchy independently of rendering resources.
use std::collections::BTreeMap;

pub(super) const HIDDEN: u32 = 4;
const OPAQUE: u32 = 0x400;
pub(super) const NO_COLOR_FILL: u32 = 0x4000;
pub(super) const BUFFER_STATE: u32 = 0x40000;
pub(super) const CONTAINER: u32 = 0x80000;
const EFFECT: u32 = 0x20000;
const TYPE_MASK: u32 = 0xf0000;
const MAX_LAYERS: usize = 4096;
/// Layers one app process may hold. A SurfaceView uses four.
const MAX_APP_LAYERS: usize = 64;

/// The r1 factor whose inverse a WindowInfo carries: 1 without scaling.
/// Dividing by it is exact where multiplying by the inverse is not.
pub(super) fn compat_factor(inverse: f32) -> Option<f32> {
    if inverse == 1. {
        return Some(1.);
    }
    super::compatibility::SCALES
        .iter()
        .map(|&(_, factor)| factor)
        .find(|factor| 1. / factor == inverse)
}

/// The display as an app sees it at the `inverse` scale of its WindowInfo:
/// 1 without compatibility scaling, or the inverse of an r1 factor. The
/// rounding is r1's, half up (1080×2400 at 1/0.9 is 1200×2667).
pub(super) fn app_extent(display: super::DisplayConfiguration, inverse: f32) -> Option<[i32; 2]> {
    compat_factor(inverse).map(|_| {
        [
            (display.width as f32 * inverse).round() as i32,
            (display.height as f32 * inverse).round() as i32,
        ]
    })
}

fn contains_region(outer: [i32; 4], inner: [i32; 4]) -> bool {
    inner[0] >= outer[0]
        && inner[1] >= outer[1]
        && inner[2] <= outer[2]
        && inner[3] <= outer[3]
        && inner[0] < inner[2]
        && inner[1] < inner[3]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct LayerId(i32);

impl LayerId {
    pub(super) fn from_binder(node: u64) -> Option<Self> {
        let id = node.checked_sub(1 << 32)?.try_into().ok()?;
        (id > 0).then_some(Self(id))
    }

    pub(super) fn binder(self) -> u64 {
        (1 << 32) + self.0 as u64
    }

    pub(super) fn sequence(self) -> i32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Error {
    Missing,
    Owner,
    Unsupported,
    Invalid,
    Capacity,
}

/// The largest window of the Mac, 4096 pixels on each axis, with 256 of shadow
/// on each side. Mirrors `AETHER_PANEL_BYTES` in frame_reader.h.
pub(super) const MAX_MODAL_BYTES: i64 = 4 * 4608 * 4608;

/// Projected by the window owner or from the scene's authenticated
/// attachment. A remote WindowInfo never designates the backing layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Dialog {
    pub(super) base: LayerId,
    pub(super) origin: [i32; 2],
    pub(super) frame_origin: [i32; 2],
    pub(super) dim: f32,
    pub(super) managed_pose: Option<ManagedPose>,
    /// Size of a window that never takes focus and only owns the touches
    /// inside its frame, in display pixels. A modal has none.
    pub(super) overlay: Option<[i32; 2]>,
}

/// Exact display transform of an authenticated managed modal. The optional
/// leash is owned by WMS; compatibility scale remains on InputWindow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ManagedPose {
    pub(super) origin: [f32; 2],
    pub(super) scale: f32,
    pub(super) leash: Option<LayerId>,
}

impl ManagedPose {
    pub(super) fn content_origin(self, inset: i32) -> [f32; 2] {
        self.origin.map(|edge| edge + inset as f32 * self.scale)
    }
}

/// The WMS supplies the modal's input region in its own input space.
/// The scene resolves its parent and presentation geometry independently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ManagedPopup {
    pub(super) inset: i32,
    pub(super) region: [i32; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Channel {
    pub(super) flags: i32,
    pub(super) extent: [i32; 2],
    pub(super) panel: bool,
    pub(super) dialog: Option<Dialog>,
    pub(super) home_application: bool,
    pub(super) managed_popup: Option<ManagedPopup>,
    pub(super) package: String,
    pub(super) occlusion: i32,
    pub(super) handles: [u32; 3],
    pub(super) application: String,
    pub(super) crop: LayerId,
}

impl Channel {
    /// Content frame from the actual modal buffer, excluding surface insets.
    pub(super) fn managed_frame(&self, extent: [i32; 2]) -> Option<[i32; 4]> {
        let inset = self.managed_popup?.inset;
        let pose = self.dialog?.managed_pose?;
        let [left, top] = pose.content_origin(inset);
        let w = extent[0].checked_sub(inset.checked_mul(2)?)?;
        let h = extent[1].checked_sub(inset.checked_mul(2)?)?;
        if w <= 0 || h <= 0 {
            return None;
        }
        // r1 Rect(FloatRect) rounds each transformed edge independently.
        Some(
            [
                left,
                top,
                left + w as f32 * pose.scale,
                top + h as f32 * pose.scale,
            ]
            .map(|edge| (edge + 0.5) as i32),
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Endpoint {
    Consumer,
    Passive {
        package: String,
        flags: i32,
        handles: [u32; 2],
        application: String,
        occlusion: i32,
        modal_inset: Option<i32>,
    },
    Channel(Channel),
}

impl Endpoint {
    pub(super) fn channel(&self) -> Option<&Channel> {
        match self {
            Self::Channel(c) => Some(c),
            _ => None,
        }
    }

    pub(super) fn handles(&self) -> &[u32] {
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

#[derive(Clone, Debug, PartialEq)]
pub(super) struct InputSink {
    pub(super) uid: u32,
    pub(super) endpoint: Endpoint,
    pub(super) name: String,
    pub(super) pid: u32,
    pub(super) config: i32,
    pub(super) scale: f32,
}

impl InputSink {
    fn historical_probe(&self) -> bool {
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

    pub(super) fn historical_probe_passive(&self) -> bool {
        self.historical_probe()
            && self.config == 29
            && matches!(self.endpoint, Endpoint::Passive { occlusion: 0, .. })
    }

    fn requires_channel_retirement(&self) -> bool {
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

    pub(super) fn managed_parent_of(&self, popup: &Self) -> bool {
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

    fn retires_channel(&self, previous: &Self) -> bool {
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

    fn reactivates_home_channel(&self, previous: &Self) -> bool {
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

/// The two historical HOME window profiles observed in the original WMS.
pub(super) fn home_window(uid: u32, package: &str, flags: i32) -> bool {
    matches!(
        (uid, package, flags as u32),
        (1000, "android", 0x1810120) | (10010, "dev.aether.home", 0x80810120)
    )
}

pub(super) fn historical_probe_window(uid: u32, package: &str, flags: i32) -> bool {
    uid == 10009 && package == "dev.aether.activityprobe" && flags as u32 == 0x81810120
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct InputWindow {
    pub(super) inverse_scale: f32,
    pub(super) layer: LayerId,
    pub(super) sink: InputSink,
    pub(super) can_occlude: bool,
    pub(super) hidden: bool,
    pub(super) alpha: f32,
    pub(super) region: [i32; 4],
}

#[derive(Clone)]
pub(super) struct Placement {
    priority: i32,
    category: (i32, bool),
    selection_strategy: i32,
    sink: Option<InputSink>,
    pub(super) parent: Option<LayerId>,
    pub(super) relative_to: Option<LayerId>,
    pub(super) position: [f32; 2],
    pub(super) matrix: [f32; 4],
    pub(super) crop: [i32; 4],
    pub(super) corner_radius: f32,
    pub(super) z: i32,
    pub(super) layer_stack: u32,
    pub(super) alpha: f32,
    pub(super) can_occlude: bool,
    pub(super) hidden: bool,
    pub(super) attached_to_display: bool,
}

/// What an app's own layer can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AppLayer {
    pub(super) buffered: bool,
    pub(super) filled: bool,
    pub(super) opaque: bool,
}

/// One visible layer of an app's window, placed in that window's pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Drawn {
    pub(super) id: LayerId,
    pub(super) scale: [f32; 2],
    pub(super) offset: [f32; 2],
    pub(super) clip: [f32; 4],
    pub(super) alpha: f32,
}

struct Layer {
    owner: u32,
    // Set when the app itself created the layer.
    app_uid: Option<u32>,
    name: String,
    metadata: BTreeMap<u32, Vec<u8>>,
    flags: u32,
    handle_alive: bool,
    producer_retired: bool,
    blast_destination: Option<[i32; 2]>,
    modal_extent: Option<[i32; 2]>,
    placement: Placement,
}

impl Layer {
    fn historical_probe(&self) -> bool {
        self.placement
            .sink
            .as_ref()
            .is_some_and(InputSink::historical_probe)
    }
}

pub(super) struct Creation {
    pub(super) name: String,
    pub(super) flags: u32,
    pub(super) parent: Option<LayerId>,
    pub(super) metadata: BTreeMap<u32, Vec<u8>>,
}

#[derive(Default)]
pub(super) struct Update {
    pub(super) priority: Option<i32>,
    pub(super) category: Option<(i32, bool)>,
    pub(super) selection_strategy: Option<i32>,
    pub(super) sink: Option<InputSink>,
    // Set only by the headless focus authority for a coalesced first
    // publication and retirement of the own historical probe.
    pub(super) coalesced_historical_retirement: bool,
    pub(super) parent: Option<Option<LayerId>>,
    pub(super) z: Option<(i32, Option<LayerId>)>,
    pub(super) position: Option<[f32; 2]>,
    pub(super) matrix: Option<[f32; 4]>,
    pub(super) crop: Option<[i32; 4]>,
    pub(super) corner_radius: Option<f32>,
    pub(super) alpha: Option<f32>,
    pub(super) can_occlude: Option<bool>,
    pub(super) hidden: Option<bool>,
    pub(super) layer_stack: Option<u32>,
}

#[derive(Default)]
pub(super) struct Scene {
    pub(super) windows: std::sync::Arc<Vec<InputWindow>>,
    pub(super) latched: Option<LayerId>,
    latched_display: Option<super::DisplayConfiguration>,
    next: i32,
    layers: BTreeMap<LayerId, Layer>,
}

impl InputWindow {
    pub(super) fn is_overlay(&self) -> bool {
        self.sink
            .endpoint
            .channel()
            .and_then(|channel| channel.dialog)
            .is_some_and(|dialog| dialog.overlay.is_some())
    }
}

impl Scene {
    /// The windows without focus attached to `parent`, front to back.
    pub(super) fn overlays<'a>(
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
    pub(super) fn dialog(&self, main: &InputWindow) -> Option<(&InputWindow, Dialog)> {
        self.dialog_stack(main).next()
    }

    /// Every dialog open over `main`, front to back. One that does not
    /// belong to it hides those below.
    pub(super) fn dialogs(&self, main: &InputWindow) -> Vec<(&InputWindow, Dialog)> {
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
    pub(super) fn input_panel(&self, main: &InputWindow) -> Option<(LayerId, [f32; 4])> {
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

    pub(super) fn revoke(&mut self) {
        if !self.layers.is_empty() {
            eprintln!("surfaceflinger: revoked {} scene layers", self.layers.len());
            self.latched = None;
            self.latched_display = None;
            self.layers.clear();
            self.windows = Default::default();
        }
    }

    fn owned(&self, owner: u32, id: LayerId) -> Result<&Layer, Error> {
        let layer = self
            .layers
            .get(&id)
            .filter(|layer| layer.handle_alive)
            .ok_or(Error::Missing)?;
        if layer.owner != owner {
            return Err(Error::Owner);
        }
        Ok(layer)
    }

    /// A layer that `owner` may hang its own layers from: another of its own
    /// or the window it draws. This never gives a right over that window.
    fn anchor(&self, owner: u32, id: LayerId) -> Result<(), Error> {
        let window = self.layers.get(&id).is_some_and(|layer| {
            layer.owner == super::window_authority::AUTHORITY
                && layer.handle_alive
                && !layer.producer_retired
                && layer.flags & TYPE_MASK == BUFFER_STATE
                && layer.metadata.get(&6).map(Vec::as_slice) == Some(&owner.to_le_bytes())
        });
        if window {
            return Ok(());
        }
        self.owned(owner, id).map(drop)
    }

    /// The process and creation flags of a live layer the app `uid` made.
    pub(super) fn app_layer(&self, id: LayerId, uid: u32) -> Option<(u32, AppLayer)> {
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
    pub(super) fn window_producer(&self, id: LayerId, uid: u32) -> Option<u32> {
        let layer = self.layers.get(&id)?;
        let pid = u32::from_le_bytes(layer.metadata.get(&6)?.as_slice().try_into().ok()?);
        (layer.owner == super::window_authority::AUTHORITY && self.may_submit(id, uid, pid))
            .then_some(pid)
    }

    /// The window that an app's layer is hung under, if it still is.
    pub(super) fn app_window(&self, mut id: LayerId) -> Option<LayerId> {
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
    pub(super) fn has_children(&self, window: LayerId) -> bool {
        self.layers.values().any(|layer| {
            layer.app_uid.is_some()
                && (layer.placement.parent == Some(window)
                    || layer.placement.relative_to == Some(window))
        })
    }

    /// Whether another window has a surface to draw on, shown or not yet. Its
    /// first frame should not find a queue of this one's to wait for.
    pub(super) fn has_other_surface(&self, window: LayerId) -> bool {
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
    pub(super) fn app_tree(&self, window: LayerId) -> Vec<Drawn> {
        let mut out = Vec::new();
        self.visit(window, window, &mut out, 0);
        out
    }

    fn visit(&self, id: LayerId, window: LayerId, out: &mut Vec<Drawn>, depth: usize) {
        if depth > MAX_APP_LAYERS {
            return;
        }
        let mut children: Vec<(i32, LayerId)> = self
            .layers
            .iter()
            .filter(|(_, layer)| {
                let p = &layer.placement;
                layer.app_uid.is_some() && p.relative_to.or(p.parent) == Some(id)
            })
            .map(|(&child, layer)| (layer.placement.z, child))
            .collect();
        children.sort_unstable();
        let above = children.partition_point(|&(z, _)| z < 0);
        for &(_, child) in &children[..above] {
            self.visit(child, window, out, depth + 1);
        }
        out.extend(self.drawn(id, window));
        for &(_, child) in &children[above..] {
            self.visit(child, window, out, depth + 1);
        }
    }

    // LayerSnapshotBuilder: a hidden ancestor hides, alpha multiplies and a
    // crop applies in the space of the layer that has it.
    fn drawn(&self, id: LayerId, window: LayerId) -> Option<Drawn> {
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

    // WindowSurfaceController sets OWNER_UID and OWNER_PID at creation.
    // Producer rights never include control of the WindowManager hierarchy.
    // Losing the drawing endpoint does not destroy WMS's SurfaceControl.
    // Keep placement available for detach, but never reopen its queue.
    pub(super) fn retire_producer(&mut self, id: LayerId) {
        if let Some(layer) = self.layers.get_mut(&id) {
            layer.producer_retired = true;
            if self.latched == Some(id) {
                self.latched = None;
                self.latched_display = None;
            }
        }
    }

    // A one-way Binder transaction has no caller PID. The live layer
    // handle and UID authorize setup only. Submission still needs the
    // allocator-backed producer PID and a matching first destination.
    pub(super) fn configure_blast(&mut self, id: LayerId, uid: u32, size: [i32; 2]) -> bool {
        let Some(layer) = self.layers.get_mut(&id) else {
            return false;
        };
        if layer.owner != super::window_authority::AUTHORITY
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

    pub(super) fn blast_destination(&self, id: LayerId) -> Option<[i32; 2]> {
        self.layers.get(&id)?.blast_destination
    }

    pub(super) fn may_submit(&self, id: LayerId, uid: u32, pid: u32) -> bool {
        self.producer_layer(id, uid, pid)
            .is_some_and(|layer| !layer.producer_retired && !layer.historical_probe())
    }

    pub(super) fn producer(&self, id: LayerId, uid: u32, pid: u32) -> bool {
        self.producer_layer(id, uid, pid).is_some()
    }

    fn producer_layer(&self, id: LayerId, uid: u32, pid: u32) -> Option<&Layer> {
        self.layers.get(&id).filter(|layer| {
            pid != 0
                && layer.handle_alive
                && layer.flags & TYPE_MASK == BUFFER_STATE
                && layer.metadata.get(&1).map(Vec::as_slice) == Some(&uid.to_le_bytes())
                && layer.metadata.get(&6).map(Vec::as_slice) == Some(&pid.to_le_bytes())
        })
    }

    /// A layer the app hangs under its own window, as a SurfaceView does, or
    /// under another of its layers. The app owns it, so the window's place
    /// stays with the window manager. Without a parent it is never on screen:
    /// r1 lets only privileged callers add roots.
    pub(super) fn create_child(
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
        let id = self.insert(pid, create)?;
        if let Some(layer) = self.layers.get_mut(&id) {
            layer.app_uid = Some(uid);
            layer.placement.attached_to_display = false;
        }
        Ok(id)
    }

    pub(super) fn create(&mut self, owner: u32, create: Creation) -> Result<LayerId, Error> {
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
        self.insert(owner, create)
    }

    fn insert(&mut self, owner: u32, create: Creation) -> Result<LayerId, Error> {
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
        self.layers.insert(
            id,
            Layer {
                owner,
                app_uid: None,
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
                    attached_to_display: parent.is_none(),
                },
            },
        );
        Ok(id)
    }

    /// The owner of a live layer.
    pub(super) fn owner(&self, id: LayerId) -> Option<u32> {
        self.layers
            .get(&id)
            .filter(|layer| layer.handle_alive)
            .map(|layer| layer.owner)
    }

    pub(super) fn name(&self, owner: u32, id: LayerId) -> Result<&str, Error> {
        self.owned(owner, id).map(|layer| layer.name.as_str())
    }

    pub(super) fn layer_metadata(&self, owner: u32, id: LayerId) -> Result<(u32, usize), Error> {
        self.owned(owner, id)
            .map(|layer| (layer.flags, layer.metadata.len()))
    }

    pub(super) fn release(&mut self, id: LayerId) {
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

    fn hidden_by_policy(&self, mut id: LayerId) -> bool {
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

    fn collect_detached(&mut self) {
        let mut gone: Vec<_> = self
            .layers
            .iter()
            .filter_map(|(&id, l)| (!l.handle_alive && l.placement.parent.is_none()).then_some(id))
            .collect();
        while let Some(id) = gone.pop() {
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

    // LayerSnapshotBuilder visits reachable input layers in reverse Z.
    // Derive the complete result against the proposed placements before
    // publishing anything, including changes to an ancestor of a sink.
    pub(super) fn latch(
        &mut self,
        id: LayerId,
        display: super::DisplayConfiguration,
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
                Ok(())
            }
            Err(error) => {
                self.latched = previous;
                Err(error)
            }
        }
    }

    pub(super) fn accepts_managed_popup_extent(&self, id: LayerId, extent: [i32; 2]) -> bool {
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
            && extent.into_iter().all(|edge| (1..=16384).contains(&edge))
            && channel
                .managed_frame(extent)
                .is_some_and(|frame| contains_region(base.region, frame))
    }

    /// Publish input dimensions only after the existing panel presenter has
    /// confirmed the actual buffer. The scene's layer keeps this projection.
    pub(super) fn latch_managed_popup(
        &mut self,
        id: LayerId,
        extent: [i32; 2],
        display: super::DisplayConfiguration,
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
                Ok(())
            }
            Err(error) => {
                self.layers.get_mut(&id).ok_or(Error::Missing)?.modal_extent = previous;
                Err(error)
            }
        }
    }

    fn input_windows(
        &self,
        changes: &BTreeMap<LayerId, Placement>,
        display: super::DisplayConfiguration,
    ) -> Result<Vec<InputWindow>, Error> {
        let at = |id: LayerId| {
            changes
                .get(&id)
                .unwrap_or_else(|| &self.layers[&id].placement)
        };
        let mut ordered = Vec::new();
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
            let mut path = Vec::new();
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
                        || !super::compatibility::SCALES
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
                path.push((placement.z, cursor));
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
                        if !path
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
                        path.reverse();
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
                            path,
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
                    }
                    break;
                }
            }
        }
        ordered.sort_unstable_by(|a, b| b.0.cmp(&a.0));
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

    pub(super) fn apply(
        &mut self,
        owner: u32,
        changes: Vec<(LayerId, Update)>,
        display: super::DisplayConfiguration,
    ) -> Result<(), Error> {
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
        for &id in placements.keys() {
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
        let windows = self.input_windows(&placements, display)?;
        self.latched_display = self.latched.map(|_| display);
        if windows != *self.windows {
            eprintln!("surfaceflinger: input windows={}", windows.len());
            self.windows = std::sync::Arc::new(windows);
        }
        for (&id, placement) in &mut placements {
            let layer = self.layers.get_mut(&id).expect("validated layer");
            std::mem::swap(&mut layer.placement, placement);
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
        self.collect_detached();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create(scene: &mut Scene, owner: u32, parent: Option<LayerId>) -> LayerId {
        scene
            .create(
                owner,
                Creation {
                    name: "container".to_string(),
                    flags: CONTAINER | HIDDEN,
                    parent,
                    metadata: BTreeMap::from([(7, vec![3])]),
                },
            )
            .unwrap()
    }

    #[test]
    fn managed_modal_projects_only_the_authenticated_presented_parent() {
        let mut scene = Scene::default();
        let display = super::super::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let root = create(&mut scene, 1, None);
        let make = |scene: &mut Scene| {
            scene
                .create(
                    1,
                    Creation {
                        name: "app layer".into(),
                        flags: BUFFER_STATE,
                        parent: Some(root),
                        metadata: BTreeMap::from([
                            (1, 10009u32.to_le_bytes().to_vec()),
                            (6, 84u32.to_le_bytes().to_vec()),
                        ]),
                    },
                )
                .unwrap()
        };
        let main = make(&mut scene);
        let popup = make(&mut scene);
        let sink = |modal: bool, app: u32, crop: LayerId| InputSink {
            uid: 10009,
            pid: 84,
            name: "window".into(),
            config: if modal { 0x200 } else { 0 },
            scale: 1.,
            endpoint: Endpoint::Channel(Channel {
                flags: if modal {
                    0x41860220
                } else {
                    0x81810120u32 as i32
                },
                extent: if modal { [0; 2] } else { [1080, 2400] },
                panel: modal,
                dialog: None,
                home_application: false,
                managed_popup: modal.then_some(ManagedPopup {
                    inset: 21,
                    region: [-539, -125, 541, 2275],
                }),
                package: "org.fossify.math".into(),
                occlusion: 0,
                handles: if modal { [4, app, 6] } else { [1, app, 3] },
                application: "app".into(),
                crop,
            }),
        };
        scene
            .apply(
                1,
                vec![
                    (
                        root,
                        Update {
                            layer_stack: Some(0),
                            hidden: Some(false),
                            ..Default::default()
                        },
                    ),
                    (
                        main,
                        Update {
                            sink: Some(sink(false, 2, root)),
                            hidden: Some(false),
                            ..Default::default()
                        },
                    ),
                ],
                display,
            )
            .unwrap();
        scene.latch(main, display).unwrap();
        let popup_update = |app, crop| {
            (
                popup,
                Update {
                    sink: Some(sink(true, app, crop)),
                    position: Some([518., 104.]),
                    z: Some((1, None)),
                    hidden: Some(false),
                    ..Default::default()
                },
            )
        };
        assert_eq!(
            scene.apply(1, vec![popup_update(5, root)], display),
            Err(Error::Owner)
        );
        assert_eq!(
            scene.apply(1, vec![popup_update(2, main)], display),
            Err(Error::Owner)
        );
        assert_eq!(scene.windows.len(), 1);
        scene
            .apply(1, vec![popup_update(2, root)], display)
            .unwrap();
        let (modal, dialog) = scene.dialog(&scene.windows[1]).unwrap();
        assert_eq!(dialog.base, main);
        assert_eq!(dialog.origin, [518, 104]);
        assert_eq!(dialog.frame_origin, [539, 125]);
        assert_eq!(modal.region, [0; 4]);
        assert!(!scene.accepts_managed_popup_extent(popup, [42, 33]));
        assert!(!scene.accepts_managed_popup_extent(popup, [1000, 2400]));
        assert!(scene.accepts_managed_popup_extent(popup, [557, 336]));
        scene
            .latch_managed_popup(popup, [557, 336], display)
            .unwrap();
        let modal = &scene.windows[0];
        assert_eq!(modal.region, [0, 0, 1080, 2400]);
        let channel = modal.sink.endpoint.channel().unwrap();
        assert_eq!(channel.extent, [557, 336]);
        assert_eq!(
            channel.managed_frame(channel.extent),
            Some([539, 125, 1054, 419])
        );
        assert_eq!(
            scene.apply(
                1,
                vec![(
                    popup,
                    Update {
                        position: Some([519., 104.]),
                        ..Default::default()
                    }
                )],
                display
            ),
            Err(Error::Unsupported)
        );
        scene.retire_producer(popup);
        assert!(scene.dialog(&scene.windows[1]).is_none());
    }

    #[test]
    fn panel_requires_live_matching_producer_above_latched_input() {
        let mut scene = Scene::default();
        let display = super::super::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let root = create(&mut scene, 1, None);
        let make = |scene: &mut Scene| {
            scene
                .create(
                    1,
                    Creation {
                        name: "surface".into(),
                        flags: BUFFER_STATE,
                        parent: Some(root),
                        metadata: BTreeMap::from([
                            (1, 10009u32.to_le_bytes().to_vec()),
                            (6, 84u32.to_le_bytes().to_vec()),
                        ]),
                    },
                )
                .unwrap()
        };
        let main = make(&mut scene);
        let panel = make(&mut scene);
        let update = |panel| Update {
            sink: Some(InputSink {
                uid: 10009,
                pid: 84,
                name: "input".into(),
                config: 0,
                scale: 1.,
                endpoint: Endpoint::Channel(Channel {
                    flags: if panel {
                        0x41800208
                    } else {
                        0x81810120u32 as i32
                    },
                    extent: [1200, 2667],
                    panel,
                    dialog: None,
                    home_application: false,
                    managed_popup: None,
                    occlusion: 0,
                    package: "dev.aether.probes.input".into(),
                    handles: if panel { [4, 5, 6] } else { [1, 2, 3] },
                    application: "app".into(),
                    crop: root,
                }),
            }),
            position: panel.then_some([-10., 1303.]),
            z: Some((i32::from(panel), None)),
            hidden: Some(false),
            ..Default::default()
        };
        scene
            .apply(
                1,
                vec![
                    (
                        root,
                        Update {
                            layer_stack: Some(0),
                            hidden: Some(false),
                            ..Default::default()
                        },
                    ),
                    (main, update(false)),
                    (panel, update(true)),
                ],
                display,
            )
            .unwrap();
        assert_eq!(scene.input_panel(&scene.windows[1]), None);
        scene.latch(main, display).unwrap();
        let original = scene.windows.clone();
        scene.latch(main, display).unwrap();
        assert!(std::sync::Arc::ptr_eq(&original, &scene.windows));
        let square = super::super::DisplayConfiguration::new(600, 600, 420).unwrap();
        scene.latch(main, square).unwrap();
        assert_eq!(scene.windows[1].region, [0, 0, 600, 600]);
        for (crop, accepted) in [
            ([0, 0, 1080, 2400], false),
            ([0, 0, 600, 599], false),
            ([0, 0, 600, 600], true),
            ([0, 0, -1, -1], true),
        ] {
            scene
                .apply(
                    1,
                    vec![(
                        root,
                        Update {
                            crop: Some(crop),
                            ..Default::default()
                        },
                    )],
                    square,
                )
                .unwrap();
            assert_eq!(scene.input_panel(&scene.windows[1]).is_some(), accepted);
        }
        scene.latch(main, display).unwrap();
        assert_eq!(scene.windows, original);
        let base = scene.windows[1].clone();
        assert_eq!(
            scene.input_panel(&base),
            Some((panel, [-10., 1303., 1., 1.]))
        );
        let mut foreign = base.clone();
        foreign.sink.pid += 1;
        assert_eq!(scene.input_panel(&foreign), None);
        for (z, hidden) in [(-1, false), (1, true), (1, false)] {
            scene
                .apply(
                    1,
                    vec![(
                        panel,
                        Update {
                            z: Some((z, None)),
                            hidden: Some(hidden),
                            ..Default::default()
                        },
                    )],
                    display,
                )
                .unwrap();
            assert_eq!(scene.input_panel(&base).is_some(), z > 0 && !hidden);
        }
        scene.retire_producer(panel);
        assert_eq!(scene.input_panel(&base), None);
        assert_eq!(scene.latch(panel, display), Err(Error::Owner));
        assert_eq!(scene.latched, Some(main));
        scene.release(panel);
        assert_eq!(scene.input_panel(&base), None);
        scene.retire_producer(main);
        assert_eq!(scene.latched, None);
        assert_eq!(scene.latch(main, display), Err(Error::Owner));
    }

    #[test]
    fn graphics_producer_is_bound_to_live_buffer_layer_and_window_identity() {
        let mut scene = Scene::default();
        let create = |flags| Creation {
            flags,
            parent: None,
            name: "window".into(),
            metadata: BTreeMap::from([
                (1, 1000u32.to_le_bytes().to_vec()),
                (6, 84u32.to_le_bytes().to_vec()),
            ]),
        };
        let layer = scene.create(9, create(BUFFER_STATE)).unwrap();
        let container = scene.create(9, create(CONTAINER)).unwrap();
        assert!(scene.producer(layer, 1000, 84));
        assert!(!scene.producer(container, 1000, 84));
        assert!(!scene.producer(layer, 1000, 0));
        assert!(!scene.producer(layer, 1000, 9));
        assert!(!scene.producer(layer, 10009, 84));
        assert_eq!(scene.owned(84, layer).err(), Some(Error::Owner));
        assert!(scene.may_submit(layer, 1000, 84));
        let peer = scene.create(9, create(BUFFER_STATE)).unwrap();
        scene.retire_producer(layer);
        scene.retire_producer(layer);
        assert!(!scene.may_submit(layer, 1000, 84));
        assert!(scene.may_submit(peer, 1000, 84));
        assert!(scene.name(9, layer).is_ok());
        scene.release(layer);
        assert!(!scene.producer(layer, 1000, 84));
        let next = scene.create(9, create(BUFFER_STATE)).unwrap();
        assert_ne!(next, layer);
        scene.revoke();
        assert!(!scene.producer(next, 1000, 84));
    }

    #[test]
    fn passive_window_needs_live_producer_metadata_and_retires_with_its_layer() {
        let display = super::super::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let mut scene = Scene::default();
        let layer = scene
            .create(
                1,
                Creation {
                    flags: BUFFER_STATE,
                    parent: None,
                    name: "probe".into(),
                    metadata: BTreeMap::from([
                        (1, 10009u32.to_le_bytes().to_vec()),
                        (6, 84u32.to_le_bytes().to_vec()),
                    ]),
                },
            )
            .unwrap();
        let update = |uid, pid| {
            vec![(
                layer,
                Update {
                    layer_stack: Some(0),
                    sink: Some(InputSink {
                        uid,
                        pid,
                        config: 29,
                        scale: 1.,
                        name: "window".into(),
                        endpoint: Endpoint::Passive {
                            occlusion: 1,
                            package: "dev.aether.activityprobe".into(),
                            flags: 0,
                            handles: [14, 0],
                            application: "app".into(),
                            modal_inset: None,
                        },
                    }),
                    ..Default::default()
                },
            )]
        };
        assert_eq!(
            scene.apply(1, update(10009, 99), display),
            Err(Error::Owner)
        );
        assert_eq!(
            scene.apply(1, update(10010, 84), display),
            Err(Error::Owner)
        );
        assert_eq!(
            scene.apply(84, update(10009, 84), display),
            Err(Error::Owner)
        );
        assert!(scene.windows.is_empty());
        scene.apply(1, update(10009, 84), display).unwrap();
        assert_eq!(scene.windows.len(), 1);
        assert_eq!(scene.windows[0].region, [0; 4]);
        scene.release(layer);
        assert!(scene.windows.is_empty());
        assert!(scene.apply(1, update(10009, 84), display).is_err());
    }

    #[test]
    fn input_channel_requires_producer_and_ancestor_and_retires_with_the_window() {
        let mut scene = Scene::default();
        let root = create(&mut scene, 1, None);
        let peer = create(&mut scene, 1, None);
        let layer = scene
            .create(
                1,
                Creation {
                    name: "test".into(),
                    flags: BUFFER_STATE | HIDDEN,
                    parent: Some(root),
                    metadata: BTreeMap::from([
                        (1, 1000u32.to_le_bytes().to_vec()),
                        (6, 84u32.to_le_bytes().to_vec()),
                    ]),
                },
            )
            .unwrap();
        let display = super::super::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let update = |pid, crop| {
            vec![(
                layer,
                Update {
                    sink: Some(InputSink {
                        uid: 1000,
                        name: "home".into(),
                        pid,
                        config: 0,
                        scale: 1.,
                        endpoint: Endpoint::Channel(Channel {
                            flags: 0x1810120,
                            extent: [1200, 2667],
                            panel: false,
                            dialog: None,
                            home_application: false,
                            managed_popup: None,
                            occlusion: 0,
                            package: "android".into(),
                            handles: [1, 2, 3],
                            application: "app".into(),
                            crop,
                        }),
                    }),
                    ..Default::default()
                },
            )]
        };
        assert_eq!(scene.apply(1, update(99, root), display), Err(Error::Owner));
        assert_eq!(scene.apply(1, update(84, peer), display), Err(Error::Owner));
        assert!(scene.windows.is_empty());
        scene
            .apply(
                1,
                vec![(
                    root,
                    Update {
                        layer_stack: Some(0),
                        ..Default::default()
                    },
                )],
                display,
            )
            .unwrap();
        scene.apply(1, update(84, root), display).unwrap();
        assert!(scene.windows[0].hidden);
        assert_eq!(scene.windows[0].region, [0; 4]);
        let offered = scene.windows.clone();
        scene.release(peer);
        scene.apply(1, update(84, root), display).unwrap();
        assert!(std::sync::Arc::ptr_eq(&offered, &scene.windows));
        let detach = || {
            (
                layer,
                Update {
                    parent: Some(None),
                    ..Default::default()
                },
            )
        };
        assert_eq!(scene.apply(2, vec![detach()], display), Err(Error::Owner));
        let mut invalid = vec![detach()];
        invalid.extend(update(99, root));
        assert_eq!(scene.apply(1, invalid, display), Err(Error::Owner));
        assert!(std::sync::Arc::ptr_eq(&offered, &scene.windows));
        scene.apply(1, vec![detach()], display).unwrap();
        assert!(scene.windows.is_empty());
        scene
            .apply(
                1,
                vec![(
                    layer,
                    Update {
                        parent: Some(Some(root)),
                        ..Default::default()
                    },
                )],
                display,
            )
            .unwrap();
        assert!(scene.windows.is_empty());
        scene.apply(1, update(84, root), display).unwrap();
        assert_eq!(scene.windows.len(), 1);
        scene.release(layer);
        assert!(!std::sync::Arc::ptr_eq(&offered, &scene.windows));
        assert_eq!(offered.len(), 1);
        assert!(scene.windows.is_empty());
    }

    #[test]
    fn the_app_extent_follows_the_r1_compat_factors() {
        let display = super::super::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        assert_eq!(app_extent(display, 1.), Some([1080, 2400]));
        assert_eq!(app_extent(display, 1.1111112), Some([1200, 2667]));
        assert_eq!(app_extent(display, 1. / 0.5), Some([2160, 4800]));
        assert_eq!(compat_factor(1.1111112), Some(0.9));
        assert_eq!(0.9 / compat_factor(1.1111112).unwrap(), 1., "exact");
        for refused in [1.1, 0.9, 2.4, f32::NAN, f32::INFINITY, 0.] {
            assert_eq!(app_extent(display, refused), None, "{refused}");
        }
    }

    #[test]
    fn headless_historical_probe_keeps_window_identity_without_presenting() {
        let mut scene = Scene::default();
        let display = super::super::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let root = create(&mut scene, 1, None);
        let layer = scene
            .create(
                1,
                Creation {
                    name: "historical Activity".into(),
                    flags: BUFFER_STATE | HIDDEN,
                    parent: Some(root),
                    metadata: BTreeMap::from([
                        (1, 10009u32.to_le_bytes().to_vec()),
                        (6, 84u32.to_le_bytes().to_vec()),
                    ]),
                },
            )
            .unwrap();
        scene
            .apply(
                1,
                vec![(
                    root,
                    Update {
                        hidden: Some(false),
                        layer_stack: Some(0),
                        ..Default::default()
                    },
                )],
                display,
            )
            .unwrap();
        let sink = InputSink {
            uid: 10009,
            pid: 84,
            name: "historical Activity".into(),
            config: 0,
            scale: 1.,
            endpoint: Endpoint::Channel(Channel {
                flags: 0x81810120u32 as i32,
                extent: [1080, 2400],
                panel: false,
                dialog: None,
                home_application: false,
                managed_popup: None,
                occlusion: 1,
                package: "dev.aether.activityprobe".into(),
                handles: [1, 2, 3],
                application: "ActivityRecord{historical}".into(),
                crop: root,
            }),
        };
        let update = |sink| {
            vec![(
                layer,
                Update {
                    sink: Some(sink),
                    hidden: Some(false),
                    ..Default::default()
                },
            )]
        };
        let mut foreign = sink.clone();
        foreign.pid = 85;
        assert_eq!(scene.apply(1, update(foreign), display), Err(Error::Owner));
        assert_eq!(
            scene.apply(2, update(sink.clone()), display),
            Err(Error::Owner)
        );
        let passive = InputSink {
            config: 29,
            endpoint: Endpoint::Passive {
                package: "dev.aether.activityprobe".into(),
                flags: 0x81810120u32 as i32,
                handles: [2, 3],
                application: "ActivityRecord{historical}".into(),
                occlusion: 0,
                modal_inset: None,
            },
            ..sink.clone()
        };
        assert_eq!(
            scene.apply(1, update(passive.clone()), display),
            Err(Error::Owner)
        );
        scene.apply(1, update(sink), display).unwrap();
        assert!(scene.producer(layer, 10009, 84));
        assert!(!scene.may_submit(layer, 10009, 84));
        assert_eq!(scene.latch(layer, display), Err(Error::Owner));
        let window = scene
            .windows
            .iter()
            .find(|window| window.layer == layer)
            .unwrap();
        assert_eq!(window.region, [0; 4]);
        let mut foreign = passive.clone();
        let Endpoint::Passive { handles, .. } = &mut foreign.endpoint else {
            unreachable!()
        };
        handles[1] = 4;
        assert_eq!(scene.apply(1, update(foreign), display), Err(Error::Owner));
        let mut foreign = passive.clone();
        foreign.pid += 1;
        assert_eq!(scene.apply(1, update(foreign), display), Err(Error::Owner));
        scene.apply(1, update(passive.clone()), display).unwrap();
        scene.apply(1, update(passive.clone()), display).unwrap();
        assert!(!scene.may_submit(layer, 10009, 84));
        assert_eq!(scene.latch(layer, display), Err(Error::Owner));
        assert_eq!(scene.windows[0].region, [0; 4]);
        assert!(scene.windows[0].sink.endpoint.channel().is_none());
        let next = scene
            .create(
                1,
                Creation {
                    name: "short historical Activity".into(),
                    flags: BUFFER_STATE | HIDDEN,
                    parent: Some(root),
                    metadata: BTreeMap::from([
                        (1, 10009u32.to_le_bytes().to_vec()),
                        (6, 85u32.to_le_bytes().to_vec()),
                    ]),
                },
            )
            .unwrap();
        let coalesced = |sink, marked| {
            vec![(
                next,
                Update {
                    sink: Some(sink),
                    coalesced_historical_retirement: marked,
                    hidden: Some(false),
                    ..Default::default()
                },
            )]
        };
        assert_eq!(
            scene.apply(1, coalesced(passive.clone(), true), display),
            Err(Error::Owner)
        );
        let mut passive = passive;
        passive.pid = 85;
        assert_eq!(
            scene.apply(1, coalesced(passive.clone(), false), display),
            Err(Error::Owner)
        );
        scene.apply(1, coalesced(passive, true), display).unwrap();
        assert!(!scene.may_submit(next, 10009, 85));
        assert_eq!(scene.latch(next, display), Err(Error::Owner));
        assert_eq!(
            scene
                .windows
                .iter()
                .find(|window| window.layer == next)
                .unwrap()
                .region,
            [0; 4]
        );
    }

    #[test]
    fn home_channel_retirement_requires_the_same_live_window() {
        for (uid, package, flags) in [
            (1000u32, "android", 0x1810120u32),
            (10010, "dev.aether.home", 0x80810120),
        ] {
            let mut scene = Scene::default();
            let display = super::super::DisplayConfiguration::new(1080, 2400, 420).unwrap();
            let root = create(&mut scene, 1, None);
            let layer = scene
                .create(
                    1,
                    Creation {
                        name: "home".into(),
                        flags: BUFFER_STATE | HIDDEN,
                        parent: Some(root),
                        metadata: BTreeMap::from([
                            (1, uid.to_le_bytes().to_vec()),
                            (6, 84u32.to_le_bytes().to_vec()),
                        ]),
                    },
                )
                .unwrap();
            scene
                .apply(
                    1,
                    vec![(
                        root,
                        Update {
                            layer_stack: Some(0),
                            ..Default::default()
                        },
                    )],
                    display,
                )
                .unwrap();
            let active = InputSink {
                uid,
                pid: 84,
                name: "home".into(),
                config: 0,
                scale: 1.,
                endpoint: Endpoint::Channel(Channel {
                    flags: flags as i32,
                    extent: [1080, 2400],
                    panel: false,
                    dialog: None,
                    home_application: false,
                    managed_popup: None,
                    occlusion: 0,
                    package: package.into(),
                    handles: [1, 2, 3],
                    application: "ActivityRecord{home}".into(),
                    crop: root,
                }),
            };
            let passive = InputSink {
                config: 157,
                endpoint: Endpoint::Passive {
                    package: package.into(),
                    flags: flags as i32,
                    handles: [2, 3],
                    application: "ActivityRecord{home}".into(),
                    occlusion: 1,
                    modal_inset: None,
                },
                ..active.clone()
            };
            let update = |sink| {
                vec![(
                    layer,
                    Update {
                        sink: Some(sink),
                        ..Default::default()
                    },
                )]
            };
            assert_eq!(
                scene.apply(1, update(passive.clone()), display),
                Err(Error::Owner)
            );
            let mut reactivated = active.clone();
            let Endpoint::Channel(channel) = &mut reactivated.endpoint else {
                unreachable!()
            };
            channel.home_application = true;
            channel.handles[0] = 5;
            assert_eq!(
                scene.apply(1, update(reactivated.clone()), display),
                Err(Error::Owner)
            );
            scene.apply(1, update(active), display).unwrap();
            assert_eq!(
                scene.apply(1, update(reactivated.clone()), display),
                Err(Error::Owner)
            );
            let mut foreign = passive.clone();
            if let Endpoint::Passive { handles, .. } = &mut foreign.endpoint {
                handles[1] = 4;
            }
            assert_eq!(scene.apply(1, update(foreign), display), Err(Error::Owner));
            scene.apply(1, update(passive.clone()), display).unwrap();
            scene.apply(1, update(passive), display).unwrap();
            assert!(scene.windows[0].sink.endpoint.channel().is_none());
            assert_eq!(scene.windows[0].region, [0; 4]);
            let mut foreign = reactivated.clone();
            if let Endpoint::Channel(channel) = &mut foreign.endpoint {
                channel.handles[1] = 9;
            }
            assert_eq!(scene.apply(1, update(foreign), display), Err(Error::Owner));
            scene
                .apply(1, update(reactivated.clone()), display)
                .unwrap();
            scene.apply(1, update(reactivated), display).unwrap();
            assert_eq!(
                scene.windows[0].sink.endpoint.channel().unwrap().handles[0],
                5
            );
            scene.release(layer);
            assert!(scene.windows.is_empty());
        }
    }

    // After AET-170 the Counter is not downscaled: its buffer is the
    // display, under an identity matrix, and the latched region is whole.
    // A downscaled path still clips the buffer back to display pixels.
    fn app_window(matrix: [f32; 4], extent: [i32; 2]) -> Result<Scene, Error> {
        let display = super::super::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let mut scene = Scene::default();
        let root = create(&mut scene, 1, None);
        let layer = scene.create(
            1,
            Creation {
                name: "app".into(),
                flags: BUFFER_STATE,
                parent: Some(root),
                metadata: BTreeMap::from([
                    (1, 10009u32.to_le_bytes().to_vec()),
                    (6, 84u32.to_le_bytes().to_vec()),
                ]),
            },
        )?;
        let sink = Update {
            sink: Some(InputSink {
                uid: 10009,
                name: "app".into(),
                pid: 84,
                config: 0,
                scale: 1. / matrix[0],
                endpoint: Endpoint::Channel(Channel {
                    flags: 0x81810120u32 as i32,
                    extent,
                    panel: false,
                    dialog: None,
                    home_application: false,
                    managed_popup: None,
                    occlusion: 0,
                    package: "dev.aether.probes.counter".into(),
                    handles: [1, 2, 3],
                    application: "app".into(),
                    crop: root,
                }),
            }),
            hidden: Some(false),
            ..Default::default()
        };
        let placement = Update {
            layer_stack: Some(0),
            hidden: Some(false),
            matrix: Some(matrix),
            ..Default::default()
        };
        scene.apply(1, vec![(root, placement), (layer, sink)], display)?;
        scene.latch(layer, display)?;
        Ok(scene)
    }

    #[test]
    fn a_latched_channel_maps_its_buffer_at_any_compat_scale() {
        for (factor, extent) in [(1., [1080, 2400]), (0.9, [1200, 2667]), (0.5, [2160, 4800])] {
            let scene = app_window([factor, 0., 0., factor], extent).unwrap();
            assert_eq!(scene.windows[0].region, [0, 0, 1080, 2400], "{factor}");
            assert_eq!(scene.windows[0].inverse_scale, 1. / factor);
        }
        for matrix in [
            [0.88, 0., 0., 0.88],
            [0.9, 0., 0., 0.8],
            [0.9, 0.1, 0., 0.9],
            [1.25, 0., 0., 1.25],
        ] {
            assert_eq!(
                app_window(matrix, [1200, 2667]).err(),
                Some(Error::Unsupported),
                "{matrix:?}"
            );
        }
    }

    #[test]
    fn transaction_changes_geometry_atomically_and_validates_hierarchy() {
        let mut scene = Scene::default();
        let parent = create(&mut scene, 1, None);
        let child = create(&mut scene, 1, Some(parent));
        let display = super::super::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let move_child = || Update {
            position: Some([12., 21.]),
            hidden: Some(false),
            z: Some((7, None)),
            alpha: Some(0.5),
            crop: Some([0, 0, 100, 90]),
            ..Update::default()
        };
        assert_eq!(
            scene.apply(2, vec![(child, move_child())], display),
            Err(Error::Owner)
        );
        assert_eq!(
            scene.apply(
                1,
                vec![
                    (child, move_child()),
                    (
                        parent,
                        Update {
                            parent: Some(Some(child)),
                            ..Update::default()
                        }
                    )
                ],
                display
            ),
            Err(Error::Invalid)
        );
        assert_eq!(scene.layers[&child].placement.position, [0.; 2]);
        assert!(scene.layers[&child].placement.hidden);
        scene
            .apply(1, vec![(child, move_child())], display)
            .unwrap();
        let child_layer = &scene.layers[&child];
        assert_eq!(child_layer.flags, CONTAINER | HIDDEN);
        assert_eq!(child_layer.metadata[&7], [3]);
        assert_eq!(child_layer.placement.position, [12., 21.]);
        assert_eq!(child_layer.placement.parent, Some(parent));
        assert_eq!(child_layer.placement.z, 7);
        assert_eq!(child_layer.placement.alpha, 0.5);
        assert_eq!(child_layer.placement.crop, [0, 0, 100, 90]);
        assert!(!child_layer.placement.hidden);
        assert!(scene.hidden_by_policy(child));
    }

    #[test]
    fn input_sink_tracks_ancestry_and_revocation_atomically() {
        let display = super::super::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let mut scene = Scene::default();
        let root = create(&mut scene, 7, None);
        let child = create(&mut scene, 7, Some(root));
        let install = |pid| Update {
            sink: Some(InputSink {
                uid: 1000,
                endpoint: Endpoint::Consumer,
                name: "input sink".into(),
                pid,
                config: 5,
                scale: 0.,
            }),
            z: Some((i32::MIN, None)),
            hidden: Some(false),
            ..Default::default()
        };
        let parent = || Update {
            layer_stack: Some(0),
            crop: Some([1, 2, 100, 80]),
            alpha: Some(0.5),
            ..Default::default()
        };
        assert_eq!(
            scene.apply(7, vec![(root, parent()), (child, install(8))], display),
            Err(Error::Owner)
        );
        assert!(scene.windows.is_empty());
        assert_eq!(scene.layers[&root].placement.alpha, 1.);
        scene
            .apply(7, vec![(root, parent()), (child, install(7))], display)
            .unwrap();
        let before = scene.windows.clone();
        assert_eq!(before.len(), 1);
        assert!(before[0].hidden);
        assert_eq!(before[0].region, [1, 2, 100, 80]);
        assert_eq!(before[0].alpha, 0.5);
        let moved = Update {
            position: Some([2., 1.]),
            ..Default::default()
        };
        assert_eq!(
            scene.apply(7, vec![(root, moved)], display),
            Err(Error::Unsupported)
        );
        assert_eq!(before, scene.windows);
        scene
            .apply(
                7,
                vec![(
                    root,
                    Update {
                        hidden: Some(false),
                        ..Default::default()
                    },
                )],
                display,
            )
            .unwrap();
        assert!(!scene.windows[0].hidden);
        assert!(before[0].hidden);
        scene.release(child);
        assert_eq!(scene.windows.len(), 1);
        scene.release(root);
        assert!(scene.windows.is_empty());
        scene.revoke();
        assert!(scene.layers.is_empty());
    }

    #[test]
    fn parent_keeps_child_alive_until_detached_and_ids_are_not_recycled() {
        let mut scene = Scene::default();
        let parent = create(&mut scene, 1, None);
        let child = create(&mut scene, 1, Some(parent));
        scene.release(child);
        assert!(scene.layers.contains_key(&child));
        assert_eq!(scene.name(1, child), Err(Error::Missing));
        scene.release(parent);
        assert!(scene.layers.is_empty());
        assert_ne!(create(&mut scene, 1, None), parent);
        let other = Scene::default();
        assert_eq!(other.name(1, child), Err(Error::Missing));
    }

    fn hang(
        scene: &mut Scene,
        pid: u32,
        parent: Option<LayerId>,
        flags: u32,
    ) -> Result<LayerId, Error> {
        scene.create_child(
            10009,
            pid,
            Creation {
                name: "child".into(),
                flags,
                parent,
                metadata: BTreeMap::new(),
            },
        )
    }

    #[test]
    fn an_app_hangs_layers_only_under_its_own_window() {
        let display = super::super::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let mut scene = Scene::default();
        let root = create(&mut scene, 0, None);
        let mut window = |uid: u32, pid: u32| {
            scene
                .create(
                    0,
                    Creation {
                        name: "window".into(),
                        flags: BUFFER_STATE,
                        parent: Some(root),
                        metadata: BTreeMap::from([
                            (1, uid.to_le_bytes().to_vec()),
                            (6, pid.to_le_bytes().to_vec()),
                        ]),
                    },
                )
                .unwrap()
        };
        let (mine, other) = (window(10009, 84), window(10010, 85));
        let bounds = hang(&mut scene, 84, Some(mine), CONTAINER).unwrap();
        let view = hang(&mut scene, 84, Some(bounds), BUFFER_STATE).unwrap();
        for stranger in [other, root] {
            assert!(hang(&mut scene, 84, Some(stranger), CONTAINER).is_err());
        }
        assert!(hang(&mut scene, 85, Some(view), CONTAINER).is_err());
        assert_eq!(
            hang(&mut scene, 84, Some(mine), CONTAINER | 0x80),
            Err(Error::Unsupported)
        );
        let relative = |to| Update {
            z: Some((-2, Some(to))),
            ..Update::default()
        };
        scene
            .apply(84, vec![(view, relative(mine))], display)
            .unwrap();
        assert!(
            scene
                .apply(84, vec![(view, relative(other))], display)
                .is_err()
        );
        let under = |to| Update {
            parent: Some(Some(to)),
            ..Update::default()
        };
        assert!(
            scene
                .apply(84, vec![(view, under(other))], display)
                .is_err()
        );
        assert!(
            scene
                .apply(85, vec![(view, relative(mine))], display)
                .is_err()
        );
        // A refusal changed nothing: the view is still below its window.
        let order: Vec<_> = scene.app_tree(mine).iter().map(|d| d.id).collect();
        assert_eq!(order, [view, mine, bounds]);
        assert_eq!(scene.app_window(view), Some(mine));
        assert!(scene.has_children(mine) && !scene.has_children(other));
        assert_eq!(scene.app_tree(other).len(), 1);
        assert!(scene.app_layer(view, 10009).is_some());
        assert!(scene.app_layer(view, 10010).is_none() && scene.app_layer(mine, 10009).is_none());
    }

    #[test]
    fn an_app_has_a_limit_of_layers_and_a_hidden_parent_hides_them() {
        let display = super::super::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let mut scene = app_window([1., 0., 0., 1.], [1080, 2400]).unwrap();
        let loose = hang(&mut scene, 84, None, CONTAINER).unwrap();
        let mut last = loose;
        for _ in 1..MAX_APP_LAYERS {
            last = hang(&mut scene, 84, Some(last), CONTAINER).unwrap();
        }
        assert_eq!(hang(&mut scene, 84, None, CONTAINER), Err(Error::Capacity));
        assert!(hang(&mut scene, 86, None, CONTAINER).is_ok());
        // A tree that hangs on nothing belongs to no window.
        assert_eq!(scene.app_window(last), None);
        assert!(scene.drawn(last, loose).is_some());
        let hide = Update {
            hidden: Some(true),
            ..Update::default()
        };
        let middle = scene.layers[&last].placement.parent.unwrap();
        scene.apply(84, vec![(middle, hide)], display).unwrap();
        assert!(scene.drawn(last, loose).is_none());
    }
}
