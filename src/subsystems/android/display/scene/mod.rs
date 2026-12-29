//! Session compositor state. Android references are capabilities to scene objects;
//! the scene owns their hierarchy independently of rendering resources.
use std::collections::BTreeMap;

mod channels;
mod geometry;
mod layers;
mod producer;
mod transaction;

use geometry::contains_region;
pub(super) use geometry::{app_extent, compat_factor, historical_probe_window, home_window};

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

#[derive(Clone, Debug, PartialEq)]
pub(super) struct InputSink {
    pub(super) uid: u32,
    pub(super) endpoint: Endpoint,
    pub(super) name: String,
    pub(super) pid: u32,
    pub(super) config: i32,
    pub(super) scale: f32,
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

#[derive(Clone, PartialEq)]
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
    /// The display that `windows` was projected on, while no layer, handle,
    /// producer or placement changed after it.
    projected: Option<super::DisplayConfiguration>,
    next: i32,
    layers: BTreeMap<LayerId, Layer>,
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
