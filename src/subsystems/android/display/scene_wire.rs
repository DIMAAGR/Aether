//! Logical scene subset of the Android 15 r1 native ISurfaceComposer transaction.
//! The AOSP client writes every layer-state field, even if its bit is clear.
// Keep this facade beside the directory. The frozen scene captures below
// use paths relative to this source file. Each decoder lives in scene_wire/.
pub(super) mod app_layers;
pub(super) mod drawing;
use super::scene::{
    Channel, Endpoint, InputSink, InputWindow, LayerId, ManagedPopup, Update,
    historical_probe_window, home_window,
};
use super::window_focus::Focus;
use crate::subsystems::android::binder::wire::{Reader, Writer};
use std::io::{self, ErrorKind};

mod display;
mod layer;
mod transaction;
mod values;
mod window;

use display::{blob_with_size, display_state};
pub(super) use layer::drawing_target;
use layer::{layer, layer_header};
use transaction::fixed_schedule;
pub(super) use transaction::transaction;
use values::{blob, empty, float, invalid, no_binder, related, surface, unsupported};
#[cfg(test)]
use window::{null_binder, visual_flags};
pub(super) use window::write_window;
use window::input_sink;

#[cfg(test)]
use layer::{rate_preferences, read_completion};
#[cfg(test)]
use transaction::focus_request;

const POSITION: u64 = 0x1;
const Z: u64 = 0x2;
const ALPHA: u64 = 0x8;
const MATRIX: u64 = 0x10;
const FLAGS: u64 = 0x40;
const STACK: u64 = 0x80;
const RELATIVE_Z: u64 = 0x4000;
const REPARENT: u64 = 0x8000;
const CROP: u64 = 0x100000;
const CORNER_RADIUS: u64 = 0x80000000;
const INPUT: u64 = 0x40000000;
const FRAME_RATE_CATEGORY: u64 = 1 << 17;
const FRAME_RATE_SELECTION: u64 = 1 << 33;
const FRAME_RATE_PRIORITY: u64 = 1 << 37;
const COLOR_SPACE_AGNOSTIC: u64 = 1 << 36;
const INPUT_CONSUMER: i32 = 2022;
const SINK_CONFIG: i32 = 1 | 4; // NO_INPUT_CHANNEL | NOT_FOCUSABLE
const NOT_VISIBLE: i32 = 2;
const PAUSE_DISPATCHING: i32 = 1 << 7;
const NOT_TOUCHABLE: i32 = 8;
const WATCH_OUTSIDE_TOUCH: i32 = 1 << 9;
// PopupWindow flags plus NOT_TOUCH_MODAL, which InputMonitor sets to
// confine the modal input region to the owning task.
const MANAGED_MODAL_FLAGS: u32 = 0x41860220;
const CALLBACKS: u64 = 1 << 29;
const EXTENDED_BRIGHTNESS: u64 = 1 << 48;
/// The renderer let go of the window, as it does to follow a new size. r1 only
/// resets the frame timestamps then, which are not offered here.
const PRODUCER_DISCONNECT: u64 = 1 << 40;
const CHANGES: u64 = CALLBACKS
    | EXTENDED_BRIGHTNESS
    | POSITION
    | Z
    | ALPHA
    | MATRIX
    | FLAGS
    | STACK
    | RELATIVE_Z
    | REPARENT
    | CROP
    | INPUT
    | FRAME_RATE_CATEGORY
    | FRAME_RATE_SELECTION
    | FRAME_RATE_PRIORITY
    | COLOR_SPACE_AGNOSTIC
    | CORNER_RADIUS;
const LAYER_HIDDEN: u32 = 1;
const SECURE: u32 = 0x80;
const CAN_OCCLUDE: u32 = 0x1000;

#[test]
fn rate_preferences_check_only_selected_fields() {
    let decode = |what, c, s, t| {
        let mut w = Writer::default();
        w.i32(c).i32(s).i32(t);
        rate_preferences(&mut Reader::new(&w.bytes), what)
    };
    assert_eq!(
        decode(0x200020000, 5, 1, 2).unwrap(),
        (Some((5, true)), Some(2))
    );
    assert_eq!(
        decode(FRAME_RATE_SELECTION, -1, -1, 0).unwrap(),
        (None, Some(0))
    );
    for (c, s, t) in [(6, 0, 1), (0, -1, 1), (5, 1, 3)] {
        assert!(decode(0x200020000, c, s, t).is_err());
    }
}

pub(super) struct Completion {
    pub(super) listener: u32,
    pub(super) callback: i64,
    pub(super) surfaces: Vec<LayerId>,
}

pub(super) struct Transaction {
    pub(super) completion: Option<Completion>,
    pub(super) layers: Vec<(LayerId, Update)>,
    pub(super) focus: Option<Focus>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_animation_replays_the_captured_leash_transaction() {
        use super::super::scene::{BUFFER_STATE, CONTAINER, Creation, Error, HIDDEN, Scene};
        let text = include_str!("../../../../tests/fixtures/quickcore/scene/managed-animation.txt");
        // The first object of captures 10 and 12 maps handle 0x43
        // to Task layer 46. The same handle is the crop in 43 and 50.
        let id = |sequence: i32| LayerId::from_binder((1 << 32) + sequence as u64).unwrap();
        let decode = |capture: u32, objects: &[(usize, u64, bool)]| {
            let prefix = format!("binder-capture id={capture} dir=request ");
            let line = text.lines().find(|line| line.starts_with(&prefix)).unwrap();
            let (fields, hex) = line.split_once(" hex=").unwrap();
            let offsets: Vec<u64> = fields
                .rsplit_once(" objects=")
                .unwrap()
                .1
                .split(',')
                .map(|offset| offset.parse().unwrap())
                .collect();
            assert_eq!(
                offsets,
                objects.iter().map(|o| o.0 as u64).collect::<Vec<_>>()
            );
            let mut data: Vec<u8> = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect();
            for &(offset, value, local) in objects {
                let mut writer = Writer::default();
                if local {
                    let node = (1 << 32) + value;
                    writer
                        .i32(0x7362_2a85)
                        .i32(0)
                        .i64(node as i64)
                        .i64(node as i64)
                        .i32(12);
                } else {
                    writer.handle(&mut Vec::new(), value as u32);
                }
                data[offset..offset + 28].copy_from_slice(&writer.bytes);
            }
            let mut reader = Reader::with_objects(&data, &offsets);
            reader.interface("android.ui.ISurfaceComposer").unwrap();
            transaction(&mut reader, screen(), true, false).unwrap()
        };
        let opening = [
            (120, 52, true),
            (632, 53, true),
            (756, 11, false),
            (988, 12, false),
            (1200, 46, true),
            (1228, 13, false),
            (1676, 49, true),
            (2196, 14, false),
            (2236, 11, false),
        ];
        let animation = [
            (120, 49, true),
            (632, 54, true),
            (1144, 52, true),
            (1248, 1, true),
            (1276, 54, true),
            (1924, 53, true),
            (2048, 11, false),
            (2280, 12, false),
            (2492, 46, true),
            (2520, 13, false),
            (2976, 14, false),
        ];
        let tx = decode(50, &animation);
        assert_eq!(
            tx.layers
                .iter()
                .map(|(id, _)| id.sequence())
                .collect::<Vec<_>>(),
            [49, 54, 52, 53]
        );
        let leash = &tx.layers[1].1;
        assert_eq!(leash.position, Some([543.75, 104.]));
        assert_eq!(leash.matrix, Some([0.9, 0., 0., 0.9]));
        assert_eq!(leash.hidden, Some(false));
        assert_eq!(tx.layers[2].1.parent, Some(Some(id(54))));
        let update = decode(55, &[(120, 54, true), (640, 14, false)]);
        assert_eq!(update.layers[0].1.position, Some([535.65283, 104.]));

        let mut scene = Scene::default();
        for n in 1..=54 {
            let parent = match n {
                46 => Some(id(41)),
                47 | 48 => Some(id(46)),
                49 => Some(id(48)),
                50 | 51 | 52 | 54 => Some(id(49)),
                53 => Some(id(52)),
                _ => None,
            };
            let (flags, metadata) = match n {
                50 | 53 => (
                    BUFFER_STATE | HIDDEN,
                    std::collections::BTreeMap::from([
                        (1, 10009u32.to_le_bytes().to_vec()),
                        (6, 53507u32.to_le_bytes().to_vec()),
                    ]),
                ),
                46 => (0x24004, std::collections::BTreeMap::from([(3, vec![0; 4])])),
                54 => (0x24004, Default::default()),
                _ => (CONTAINER | HIDDEN, Default::default()),
            };
            assert_eq!(
                scene
                    .create(
                        1,
                        Creation {
                            name: format!("captured layer {n}"),
                            flags,
                            parent,
                            metadata
                        }
                    )
                    .unwrap(),
                id(n)
            );
        }
        let base = InputSink {
            uid: 10009,
            pid: 53507,
            name: "base".into(),
            config: 0,
            scale: 1.,
            endpoint: Endpoint::Channel(Channel {
                flags: 0x81810120u32 as i32,
                extent: [1080, 2400],
                panel: false,
                dialog: None,
                home_application: false,
                managed_popup: None,
                package: "org.fossify.math".into(),
                occlusion: 0,
                handles: [7, 12, 8],
                application: "app".into(),
                crop: id(46),
            }),
        };
        scene
            .apply(
                1,
                vec![
                    (
                        id(41),
                        Update {
                            layer_stack: Some(0),
                            hidden: Some(false),
                            ..Default::default()
                        },
                    ),
                    (
                        id(46),
                        Update {
                            hidden: Some(false),
                            ..Default::default()
                        },
                    ),
                    (
                        id(48),
                        Update {
                            hidden: Some(false),
                            ..Default::default()
                        },
                    ),
                    (
                        id(49),
                        Update {
                            hidden: Some(false),
                            ..Default::default()
                        },
                    ),
                    (
                        id(50),
                        Update {
                            sink: Some(base),
                            hidden: Some(false),
                            ..Default::default()
                        },
                    ),
                ],
                screen(),
            )
            .unwrap();
        scene.latch(id(50), screen()).unwrap();
        scene
            .apply(1, decode(43, &opening).layers, screen())
            .unwrap();
        assert_eq!(
            scene.apply(
                0,
                decode(49, &[(120, 41, true), (640, 14, false)]).layers,
                screen()
            ),
            Err(Error::Owner)
        );
        scene
            .apply(
                1,
                decode(49, &[(120, 41, true), (640, 14, false)]).layers,
                screen(),
            )
            .unwrap();
        let mut foreign = decode(50, &animation);
        foreign.layers[1].1.matrix = Some([0.8, 0., 0., 0.8]);
        assert_eq!(
            scene.apply(1, foreign.layers, screen()),
            Err(Error::Unsupported)
        );
        let mut clipped = decode(50, &animation);
        clipped.layers[1].1.crop = Some([0, 0, 100, 100]);
        assert_eq!(
            scene.apply(1, clipped.layers, screen()),
            Err(Error::Unsupported)
        );
        let mut foreign = decode(50, &animation);
        foreign.layers[1].1.parent = Some(Some(id(46)));
        assert_eq!(scene.apply(1, foreign.layers, screen()), Err(Error::Owner));
        // The real 43/50/52/55 sequence preserves the base's compatibility
        // scale, while the effect layer contributes the animated transform.
        scene.apply(1, tx.layers, screen()).unwrap();
        for capture in [52, 55] {
            scene
                .apply(
                    1,
                    decode(capture, &[(120, 54, true), (640, 14, false)]).layers,
                    screen(),
                )
                .unwrap();
        }
        let base = scene.windows.iter().find(|w| w.layer == id(50)).unwrap();
        let (popup, dialog) = scene.dialog(base).unwrap();
        assert_eq!(popup.inverse_scale, 1.);
        assert_eq!(dialog.managed_pose.unwrap().origin, [535.65283, 104.]);
        assert_eq!(dialog.managed_pose.unwrap().leash, Some(id(54)));
        assert_eq!(dialog.managed_pose.unwrap().scale, 0.93144524);
        assert_eq!(popup.region, [0; 4]);
        scene
            .latch_managed_popup(id(53), [557, 336], screen())
            .unwrap();
        let popup = scene.windows.iter().find(|w| w.layer == id(53)).unwrap();
        let channel = popup.sink.endpoint.channel().unwrap();
        assert_eq!(
            channel.managed_frame(channel.extent),
            Some([555, 124, 1035, 397])
        );
        for capture in [58, 60, 82] {
            scene
                .apply(
                    1,
                    decode(capture, &[(120, 54, true), (640, 14, false)]).layers,
                    screen(),
                )
                .unwrap();
        }
        let popup = scene.windows.iter().find(|w| w.layer == id(53)).unwrap();
        let channel = popup.sink.endpoint.channel().unwrap();
        assert_eq!(
            channel.managed_frame(channel.extent),
            Some([539, 125, 1054, 419])
        );
        // At animation end WMS restores its window container, not a new
        // owner or input channel. This synthetic return keeps the guard.
        scene
            .apply(
                1,
                vec![
                    (
                        id(52),
                        Update {
                            parent: Some(Some(id(49))),
                            position: Some([518., 104.]),
                            ..Default::default()
                        },
                    ),
                    (
                        id(54),
                        Update {
                            parent: Some(None),
                            ..Default::default()
                        },
                    ),
                ],
                screen(),
            )
            .unwrap();
        assert_eq!(
            scene.apply(
                1,
                vec![(
                    id(52),
                    Update {
                        position: Some([519., 104.]),
                        ..Default::default()
                    }
                )],
                screen()
            ),
            Err(Error::Unsupported)
        );

        let previous = scene
            .windows
            .iter()
            .find(|w| w.layer == id(53))
            .unwrap()
            .sink
            .clone();
        let channel = previous.endpoint.channel().unwrap();
        let passive = InputSink {
            config: 29,
            endpoint: Endpoint::Passive {
                package: channel.package.clone(),
                flags: channel.flags,
                handles: [channel.handles[1], channel.handles[2]],
                application: channel.application.clone(),
                occlusion: channel.occlusion,
                modal_inset: Some(channel.managed_popup.unwrap().inset),
            },
            ..previous.clone()
        };
        let mut foreign = passive.clone();
        let Endpoint::Passive { handles, .. } = &mut foreign.endpoint else {
            unreachable!()
        };
        handles[0] += 1;
        let retire = |sink| {
            (
                id(53),
                Update {
                    sink: Some(sink),
                    ..Default::default()
                },
            )
        };
        assert_eq!(
            scene.apply(1, vec![retire(foreign)], screen()),
            Err(Error::Owner)
        );
        let new_layer = scene
            .create(
                1,
                Creation {
                    name: "foreign modal".into(),
                    flags: BUFFER_STATE | HIDDEN,
                    parent: Some(id(52)),
                    metadata: std::collections::BTreeMap::from([
                        (1, 10009u32.to_le_bytes().to_vec()),
                        (6, 53507u32.to_le_bytes().to_vec()),
                    ]),
                },
            )
            .unwrap();
        assert_eq!(
            scene.apply(
                1,
                vec![(
                    new_layer,
                    Update {
                        sink: Some(passive.clone()),
                        ..Default::default()
                    }
                )],
                screen()
            ),
            Err(Error::Owner)
        );
        scene
            .apply(1, vec![retire(passive.clone())], screen())
            .unwrap();
        scene.apply(1, vec![retire(passive)], screen()).unwrap();
        let popup = scene.windows.iter().find(|w| w.layer == id(53)).unwrap();
        assert!(popup.sink.endpoint.channel().is_none());
        assert_eq!(popup.region, [0; 4]);
        let base = scene.windows.iter().find(|w| w.layer == id(50)).unwrap();
        assert!(scene.dialog(base).is_none());
    }

    #[test]
    fn managed_retired_popup_wire_matches_the_actual_reference() {
        let text =
            include_str!("../../../../tests/fixtures/quickcore/scene/managed-popup-retirement.txt");
        let line = text
            .lines()
            .find(|line| line.starts_with("binder-capture id=155 dir=request "))
            .unwrap();
        let hex = line.split_once(" hex=").unwrap().1;
        let data: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        // The retired popup's WindowInfo has no channel and only these
        // two life references, translated by the receiving binder broker.
        let mut wire = data[1872..2408].to_vec();
        let offsets = [236, 476];
        for (offset, handle) in [(236, 12), (476, 13)] {
            let mut writer = Writer::default();
            writer.handle(&mut Vec::new(), handle);
            wire[offset..offset + 28].copy_from_slice(&writer.bytes);
        }
        let mut reader = Reader::with_objects(&wire, &offsets);
        let sink = input_sink(&mut reader, screen(), false).unwrap();
        assert!(reader.is_empty());
        assert_eq!((sink.uid, sink.pid, sink.config), (10009, 63847, 29));
        assert!(
            matches!(sink.endpoint, Endpoint::Passive { flags, modal_inset: Some(21), handles: [12,13], .. }
            if flags as u32 == MANAGED_MODAL_FLAGS)
        );
        for (offset, value) in [(136, 541i32), (428, 1)] {
            let mut invalid = wire.clone();
            invalid[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(
                input_sink(
                    &mut Reader::with_objects(&invalid, &offsets),
                    screen(),
                    false
                )
                .is_err()
            );
        }
        let window = InputWindow {
            layer: LayerId::from_binder((1 << 32) + 53).unwrap(),
            inverse_scale: 1.,
            sink,
            can_occlude: false,
            hidden: false,
            alpha: 0.,
            region: [0; 4],
        };
        let mut writer = Writer::default();
        let mut objects = Vec::new();
        write_window(&mut writer, &mut objects, &window);
        let projected = input_sink(
            &mut Reader::with_objects(&writer.bytes, &objects),
            screen(),
            false,
        )
        .unwrap();
        assert_eq!(projected, window.sink);
    }

    #[test]
    fn historical_home_retirement_matches_the_actual_reference() {
        for (text, id, start, end, uid, pid, flags, offsets, config_offset) in [
            (
                include_str!(
                    "../../../../tests/fixtures/quickcore/scene/home-retirement-event.txt"
                ),
                25,
                240,
                856,
                1000,
                69735,
                0x1810120,
                [288u64, 556],
                276,
            ),
            (
                include_str!(
                    "../../../../tests/fixtures/quickcore/scene/home-retirement-window.txt"
                ),
                21,
                752,
                1336,
                10010,
                69814,
                0x80810120,
                [296, 524],
                284,
            ),
        ] {
            let prefix = format!("binder-capture id={id} dir=request ");
            let line = text.lines().find(|line| line.starts_with(&prefix)).unwrap();
            let hex = line.split_once(" hex=").unwrap().1;
            let mut wire: Vec<u8> = (start * 2..end * 2)
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect();
            // These two real object slots carry the lifetime references.
            for (offset, handle) in offsets.into_iter().zip([12, 13]) {
                let mut writer = Writer::default();
                writer.handle(&mut Vec::new(), handle);
                let offset = offset as usize;
                wire[offset..offset + 28].copy_from_slice(&writer.bytes);
            }
            let mut reader = Reader::with_objects(&wire, &offsets);
            let sink = input_sink(&mut reader, screen(), false).unwrap();
            assert!(reader.is_empty());
            assert_eq!((sink.uid, sink.pid, sink.config), (uid, pid, 157));
            assert!(
                matches!(sink.endpoint, Endpoint::Passive { flags: observed, occlusion: 1, modal_inset: None, handles: [12,13], .. } if observed as u32 == flags)
            );
            let mut invalid = wire.clone();
            invalid[config_offset..config_offset + 4].copy_from_slice(&29i32.to_le_bytes());
            assert!(
                input_sink(
                    &mut Reader::with_objects(&invalid, &offsets),
                    screen(),
                    false
                )
                .is_err()
            );
            let window = InputWindow {
                layer: LayerId::from_binder((1 << 32) + 50).unwrap(),
                inverse_scale: 1.,
                sink,
                can_occlude: false,
                hidden: false,
                alpha: 0.,
                region: [0; 4],
            };
            let mut writer = Writer::default();
            let mut objects = Vec::new();
            write_window(&mut writer, &mut objects, &window);
            let projected = input_sink(
                &mut Reader::with_objects(&writer.bytes, &objects),
                screen(),
                false,
            )
            .unwrap();
            assert_eq!(projected, window.sink);
        }
    }

    #[test]
    fn historical_probe_channel_matches_the_actual_headless_reference() {
        let text = include_str!("../../../../tests/fixtures/quickcore/scene/probe-channel.txt");
        let line = text
            .lines()
            .find(|line| line.starts_with("binder-capture id=16 dir=request "))
            .unwrap();
        let hex = line.split_once(" hex=").unwrap().1;
        let mut wire: Vec<u8> = (240 * 2..876 * 2)
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        let offsets = [4u64, 340, 548, 576];
        let crop = LayerId::from_binder((1 << 32) + 67).unwrap();
        for (index, offset) in offsets.into_iter().enumerate() {
            let mut writer = Writer::default();
            if index == 2 {
                writer
                    .i32(0x7362_2a85)
                    .i32(0)
                    .i64(crop.binder() as i64)
                    .i64(crop.binder() as i64)
                    .i32(12);
            } else {
                writer.handle(&mut Vec::new(), [14, 12, 0, 13][index]);
            }
            let offset = offset as usize;
            wire[offset..offset + 28].copy_from_slice(&writer.bytes);
        }
        let mut reader = Reader::with_objects(&wire, &offsets);
        let sink = input_sink(&mut reader, screen(), true).unwrap();
        assert!(reader.is_empty());
        assert_eq!((sink.uid, sink.pid, sink.config), (10009, 82671, 0));
        let channel = sink.endpoint.channel().unwrap();
        assert_eq!(channel.package, "dev.aether.activityprobe");
        assert_eq!(
            (
                channel.flags as u32,
                channel.handles,
                channel.extent,
                channel.crop
            ),
            (0x81810120, [14, 12, 13], [1080, 2400], crop)
        );
        assert!(input_sink(&mut Reader::with_objects(&wire, &offsets), screen(), false).is_err());
        for (offset, invalid) in [
            (192usize, 0x818101a0u32),
            (268, 10010),
            (264, 0),
            (536, 540),
        ] {
            let mut other = wire.clone();
            other[offset..offset + 4].copy_from_slice(&invalid.to_le_bytes());
            assert!(
                input_sink(&mut Reader::with_objects(&other, &offsets), screen(), true).is_err()
            );
        }
    }

    #[test]
    fn historical_probe_retirement_matches_the_actual_headless_reference() {
        let text = include_str!("../../../../tests/fixtures/quickcore/scene/probe-retirement.txt");
        let line = text
            .lines()
            .find(|line| line.starts_with("binder-capture id=19 dir=request "))
            .unwrap();
        let hex = line.split_once(" hex=").unwrap().1;
        let mut wire: Vec<u8> = (240 * 2..876 * 2)
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        let offsets = [340u64, 576];
        for (offset, handle) in offsets.into_iter().zip([12, 13]) {
            let mut writer = Writer::default();
            writer.handle(&mut Vec::new(), handle);
            let offset = offset as usize;
            wire[offset..offset + 28].copy_from_slice(&writer.bytes);
        }
        let mut reader = Reader::with_objects(&wire, &offsets);
        let sink = input_sink(&mut reader, screen(), true).unwrap();
        assert!(reader.is_empty());
        assert_eq!((sink.uid, sink.pid, sink.config), (10009, 83829, 29));
        assert!(
            matches!(&sink.endpoint, Endpoint::Passive { package, flags, occlusion: 0, handles: [12,13], modal_inset: None, .. } if package == "dev.aether.activityprobe" && *flags as u32 == 0x81810120)
        );
        assert!(input_sink(&mut Reader::with_objects(&wire, &offsets), screen(), false).is_err());
        for (offset, invalid) in [
            (192usize, 0x818101a0u32),
            (268, 10010),
            (264, 0),
            (328, 157),
            (260, 1),
        ] {
            let mut other = wire.clone();
            other[offset..offset + 4].copy_from_slice(&invalid.to_le_bytes());
            assert!(
                input_sink(&mut Reader::with_objects(&other, &offsets), screen(), true).is_err()
            );
        }
    }

    #[test]
    fn historical_probe_coalesced_retirement_matches_the_actual_headless_reference() {
        use super::super::window_focus::WindowFocus;
        let text = include_str!("../../../../tests/fixtures/quickcore/scene/probe-coalesced.txt");
        let line = text
            .lines()
            .find(|line| line.starts_with("binder-capture id=20 dir=request "))
            .unwrap();
        let hex = line.split_once(" hex=").unwrap().1;
        let slice = |start: usize, end: usize| {
            (start * 2..end * 2)
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect::<Vec<_>>()
        };
        let mut wire = slice(240, 876);
        let offsets = [340u64, 576];
        for (offset, handle) in offsets.into_iter().zip([12, 13]) {
            let mut writer = Writer::default();
            writer.handle(&mut Vec::new(), handle);
            let offset = offset as usize;
            wire[offset..offset + 28].copy_from_slice(&writer.bytes);
        }
        let mut reader = Reader::with_objects(&wire, &offsets);
        let sink = input_sink(&mut reader, screen(), true).unwrap();
        assert!(reader.is_empty());
        assert_eq!((sink.uid, sink.pid, sink.config), (10009, 86401, 29));
        let mut focus_wire = slice(2372, 2572);
        let mut writer = Writer::default();
        writer.handle(&mut Vec::new(), 14);
        focus_wire[12..40].copy_from_slice(&writer.bytes);
        let mut reader = Reader::with_objects(&focus_wire, &[12]);
        let mut request = focus_request(&mut reader).unwrap().unwrap();
        assert!(reader.is_empty());
        assert_eq!(request.name, sink.name);
        let layer = LayerId::from_binder((1 << 32) + 87).unwrap();
        let update = || {
            (
                layer,
                Update {
                    sink: Some(sink.clone()),
                    ..Default::default()
                },
            )
        };
        let authority = WindowFocus::default();
        let mut changes = vec![update()];
        assert!(!authority.mark_coalesced_historical_retirement(
            &request,
            &mut changes,
            &[],
            false
        ));
        assert!(!authority.mark_coalesced_historical_retirement(
            &request,
            &mut [update(), update()],
            &[],
            true
        ));
        let name = request.name.clone();
        request.name.push('x');
        assert!(!authority.mark_coalesced_historical_retirement(&request, &mut changes, &[], true));
        request.name = name;
        request.token = Some(12);
        assert!(!authority.mark_coalesced_historical_retirement(&request, &mut changes, &[], true));
        request.token = None;
        assert!(!authority.mark_coalesced_historical_retirement(&request, &mut changes, &[], true));
        request.token = Some(14);
        let pending = authority
            .stage(
                Focus {
                    token: None,
                    name: String::new(),
                    timestamp: 1,
                },
                &[],
                &[],
                true,
            )
            .unwrap();
        assert!(!pending.mark_coalesced_historical_retirement(&request, &mut changes, &[], true));
        let window = InputWindow {
            layer,
            sink: sink.clone(),
            inverse_scale: 1.,
            can_occlude: false,
            hidden: false,
            alpha: 0.,
            region: [0; 4],
        };
        assert!(!authority.mark_coalesced_historical_retirement(
            &request,
            &mut changes,
            &[window],
            true
        ));
        assert!(!changes[0].1.coalesced_historical_retirement);
        assert!(authority.mark_coalesced_historical_retirement(&request, &mut changes, &[], true));
        assert!(changes[0].1.coalesced_historical_retirement);
    }

    #[test]
    fn historical_home_application_matches_the_actual_reference() {
        for (text, id, start, end, uid, pid, flags, offsets, config_offset) in [
            (
                include_str!(
                    "../../../../tests/fixtures/quickcore/scene/home-application-event.txt"
                ),
                34,
                1432,
                2048,
                1000,
                71782,
                0x1810120,
                [4u64, 288, 528, 556],
                276,
            ),
            (
                include_str!(
                    "../../../../tests/fixtures/quickcore/scene/home-application-window.txt"
                ),
                29,
                2460,
                3044,
                10010,
                71864,
                0x80810120,
                [4, 296, 496, 524],
                284,
            ),
        ] {
            let prefix = format!("binder-capture id={id} dir=request ");
            let line = text.lines().find(|line| line.starts_with(&prefix)).unwrap();
            let hex = line.split_once(" hex=").unwrap().1;
            let mut wire: Vec<u8> = (start * 2..end * 2)
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect();
            let crop = LayerId::from_binder((1 << 32) + 49).unwrap();
            for (index, offset) in offsets.into_iter().enumerate() {
                let mut writer = Writer::default();
                if index == 2 {
                    writer
                        .i32(0x7362_2a85)
                        .i32(0)
                        .i64(crop.binder() as i64)
                        .i64(crop.binder() as i64)
                        .i32(12);
                } else {
                    writer.handle(&mut Vec::new(), [14, 12, 0, 13][index]);
                }
                let offset = offset as usize;
                wire[offset..offset + 28].copy_from_slice(&writer.bytes);
            }
            let mut reader = Reader::with_objects(&wire, &offsets);
            let sink = input_sink(&mut reader, screen(), false).unwrap();
            assert!(reader.is_empty());
            assert_eq!((sink.uid, sink.pid, sink.config), (uid, pid, 0));
            let channel = sink.endpoint.channel().unwrap();
            assert!(channel.home_application && !channel.panel);
            assert_eq!(
                (
                    channel.flags as u32,
                    channel.handles,
                    channel.extent,
                    channel.crop
                ),
                (flags, [14, 12, 13], [1080, 2400], crop)
            );
            let mut invalid = wire.clone();
            invalid[config_offset..config_offset + 4].copy_from_slice(&128i32.to_le_bytes());
            assert!(
                input_sink(
                    &mut Reader::with_objects(&invalid, &offsets),
                    screen(),
                    false
                )
                .is_err()
            );
            let window = InputWindow {
                layer: LayerId::from_binder((1 << 32) + 50).unwrap(),
                inverse_scale: 1.,
                sink,
                can_occlude: false,
                hidden: false,
                alpha: 1.,
                region: [0, 0, 1080, 2400],
            };
            let mut writer = Writer::default();
            let mut objects = Vec::new();
            write_window(&mut writer, &mut objects, &window);
            let mut projected = Reader::with_objects(&writer.bytes, &objects);
            assert_eq!(projected.i32().unwrap(), 1);
            assert_eq!(projected.handle().unwrap(), 14);
            assert_eq!(projected.i64().unwrap(), 5_000_000_000);
            projected.i32().unwrap();
            assert_eq!(projected.string().unwrap(), window.sink.name);
            assert_eq!(projected.i32().unwrap() as u32, flags);
            assert_eq!(projected.i32().unwrap(), 2);
        }
    }

    #[test]
    fn managed_popup_wire_matches_the_actual_reference() {
        let text = include_str!("../../../../tests/fixtures/quickcore/scene/managed-popup.txt");
        let line = text
            .lines()
            .find(|line| line.starts_with("binder-capture id=45 dir=request "))
            .unwrap();
        let hex = line.split_once(" hex=").unwrap().1;
        let data: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        assert_eq!(data.len(), 2392);
        // WindowInfo at offset 752; project just the authenticated Binder
        // object translations that the broker normally performs.
        let mut wire = data[752..1284].to_vec();
        let objects = [4, 232, 444, 472];
        for (offset, handle) in [(4, 11), (232, 12), (472, 13)] {
            let mut writer = Writer::default();
            writer.handle(&mut Vec::new(), handle);
            wire[offset..offset + 28].copy_from_slice(&writer.bytes);
        }
        let mut crop = Writer::default();
        let node = (1i64 << 32) + 5;
        crop.i32(0x7362_2a85).i32(0).i64(node).i64(node).i32(12);
        wire[444..472].copy_from_slice(&crop.bytes);
        let mut r = Reader::with_objects(&wire, &objects);
        let mut sink = input_sink(&mut r, screen(), false).unwrap();
        assert!(r.is_empty());
        assert_eq!(
            (sink.uid, sink.pid, sink.config),
            (10009, 22833, WATCH_OUTSIDE_TOUCH)
        );
        let Endpoint::Channel(channel) = &mut sink.endpoint else {
            panic!()
        };
        assert_eq!(
            channel.managed_popup,
            Some(ManagedPopup {
                inset: 21,
                region: [-539, -125, 541, 2275]
            })
        );
        assert_eq!(channel.handles, [11, 12, 13]);
        assert!(channel.panel && channel.dialog.is_none());
        for (at, value) in [(100, 0x41860230i32), (132, 1081), (432, 2000)] {
            let mut rejected = wire.clone();
            rejected[at..at + 4].copy_from_slice(&value.to_le_bytes());
            assert!(
                input_sink(
                    &mut Reader::with_objects(&rejected, &objects),
                    screen(),
                    false
                )
                .is_err()
            );
        }
        assert!(
            input_sink(
                &mut Reader::with_objects(&wire, &[4, 232, 472]),
                screen(),
                false
            )
            .is_err()
        );

        channel.dialog = Some(super::super::scene::Dialog {
            overlay: None,
            base: LayerId::from_binder((1 << 32) + 4).unwrap(),
            origin: [518, 104],
            frame_origin: [539, 125],
            dim: 0.,
            managed_pose: Some(super::super::scene::ManagedPose {
                origin: [518., 104.],
                scale: 1.,
                leash: None,
            }),
        });
        channel.extent = [557, 336];
        let window = InputWindow {
            layer: LayerId::from_binder((1 << 32) + 6).unwrap(),
            inverse_scale: 1.,
            sink,
            can_occlude: false,
            hidden: false,
            alpha: 1.,
            region: [0, 0, 1080, 2400],
        };
        let mut output = Writer::default();
        let mut offsets = Vec::new();
        write_window(&mut output, &mut offsets, &window);
        let mut r = Reader::with_objects(&output.bytes, &offsets);
        assert_eq!(r.i32().unwrap(), 1);
        assert_eq!(r.handle().unwrap(), 11);
        assert_eq!(r.i64().unwrap(), 5_000_000_000);
        r.i32().unwrap();
        r.string().unwrap();
        assert_eq!(r.i32().unwrap(), MANAGED_MODAL_FLAGS as i32);
        assert_eq!(r.i32().unwrap(), 1002);
        let bounds: Vec<_> = (0..7).map(|_| r.i32().unwrap()).collect();
        assert_eq!(bounds, [539, 125, 1054, 419, 557, 336, 21]);
        let transform: Vec<_> = (0..8).map(|_| float(&mut r).unwrap()).collect();
        assert_eq!(transform, [1., 1., 1., 0., -539., 0., 1., -125.]);
    }
    use crate::subsystems::android::{
        binder::wire::Writer,
        display::{DisplayConfiguration, surface_flinger::DISPLAY_TOKEN},
    };

    #[test]
    fn malformed_completion_header_never_registers_a_surface() {
        for (listener, count, marker) in [(0, 1, 1), (4, 2, 1), (4, 1, 0)] {
            let mut w = Writer::default();
            let mut offsets = Vec::new();
            w.i32(1).handle(&mut offsets, listener);
            w.i32(count).i32(marker).i64(9).i32(0);
            let mut group = None;
            let error = read_completion(
                &mut Reader::with_objects(&w.bytes, &offsets),
                LayerId::from_binder((1 << 32) + 1).unwrap(),
                &mut group,
            )
            .unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidData);
            assert!(group.is_none());
        }
    }

    #[test]
    fn completion_requires_translated_listener_and_one_consistent_group() {
        let mut completion = None;
        let mut add = |node: u64, listener, callback, kind, translated: bool| {
            let mut w = Writer::default();
            let mut offsets = Vec::new();
            w.i32(1).handle(&mut offsets, listener);
            w.i32(1).i32(1).i64(callback).i32(kind);
            if !translated {
                offsets.clear();
            }
            read_completion(
                &mut Reader::with_objects(&w.bytes, &offsets),
                LayerId::from_binder((1 << 32) + node).unwrap(),
                &mut completion,
            )
        };
        assert!(add(1, 4, 9, 0, false).is_err());
        assert!(add(1, 4, 9, 1, true).is_err());
        add(1, 4, 9, 0, true).unwrap();
        assert!(add(1, 4, 9, 0, true).is_err());
        assert!(add(2, 5, 9, 0, true).is_err());
        assert!(add(2, 4, 8, 0, true).is_err());
        add(2, 4, 9, 0, true).unwrap();
        assert_eq!(completion.unwrap().surfaces.len(), 2);
    }

    #[test]
    fn fixed_cadence_accepts_wakeup_hints_but_not_animation() {
        for flags in [0, 8, 16, 24, 32, 40, 48, 56] {
            fixed_schedule(flags).unwrap();
            for other in [1, 2, 4, 64, i32::MIN] {
                assert_eq!(
                    fixed_schedule(flags | other).unwrap_err().kind(),
                    ErrorKind::Unsupported
                );
            }
        }
    }

    #[test]
    fn passive_application_has_one_authentic_token_and_no_input_endpoint() {
        let window = InputWindow {
            inverse_scale: 1.,
            layer: LayerId::from_binder((1 << 32) + 49).unwrap(),
            sink: InputSink {
                uid: 10009,
                endpoint: Endpoint::Passive {
                    occlusion: 1,
                    package: "dev.aether.activityprobe".into(),
                    flags: 0,
                    handles: [14, 0],
                    application: "app".into(),
                    modal_inset: None,
                },
                name: "probe".into(),
                pid: 84,
                config: 29,
                scale: 1.,
            },
            can_occlude: false,
            hidden: false,
            alpha: 1.,
            region: [0; 4],
        };
        let mut w = Writer::default();
        let mut offsets = Vec::new();
        write_window(&mut w, &mut offsets, &window);
        assert_eq!(offsets.len(), 1);
        let mut r = Reader::with_objects(&w.bytes, &offsets);
        let sink = input_sink(&mut r, screen(), false).unwrap();
        assert_eq!(sink, window.sink);
        assert_eq!(sink.endpoint.handles(), &[14]);
        assert!(sink.endpoint.channel().is_none());
        assert!(r.is_empty());
        assert!(input_sink(&mut Reader::new(&w.bytes), screen(), false).is_err());
        for end in 0..w.bytes.len() {
            assert!(
                input_sink(
                    &mut Reader::with_objects(&w.bytes[..end], &offsets),
                    screen(),
                    false
                )
                .is_err()
            );
        }
    }

    fn screen() -> DisplayConfiguration {
        DisplayConfiguration::new(1080, 2400, 420).unwrap()
    }

    #[test]
    fn no_channel_window_requires_empty_endpoints_and_complete_payload() {
        let mut w = Writer::default();
        let window = InputWindow {
            inverse_scale: 1.,
            layer: LayerId::from_binder((1 << 32) + 48).unwrap(),
            sink: InputSink {
                uid: 1000,
                endpoint: Endpoint::Consumer,
                name: "activity".into(),
                pid: 17,
                config: SINK_CONFIG | NOT_TOUCHABLE,
                scale: 0.,
            },
            can_occlude: false,
            hidden: false,
            alpha: 1.,
            region: [0; 4],
        };
        write_window(&mut w, &mut Vec::new(), &window);
        let mut r = Reader::new(&w.bytes);
        assert_eq!(input_sink(&mut r, screen(), false).unwrap(), window.sink);
        assert!(r.is_empty());
        for end in 0..w.bytes.len() {
            assert!(input_sink(&mut Reader::new(&w.bytes[..end]), screen(), false).is_err());
        }
        w.bytes[12] = 1;
        assert!(input_sink(&mut Reader::new(&w.bytes), screen(), false).is_err());
    }

    #[test]
    fn focus_requires_an_authenticated_token_and_exact_size() {
        let focus = Focus {
            token: Some(27),
            name: "home".into(),
            timestamp: 42,
        };
        let parcel = focus.parcel();
        let mut r = Reader::with_objects(&parcel.bytes, &parcel.offsets);
        r.interface("android.os.IInputFlinger").unwrap();
        let at = r.position() as usize;
        let mut bytes = 1i32.to_le_bytes().to_vec();
        bytes.extend_from_slice(&parcel.bytes[at..]);
        let offset = parcel.offsets[0] - at as u64 + 4;
        let parse = |data: &[u8]| focus_request(&mut Reader::with_objects(data, &[offset]));
        let result = parse(&bytes).unwrap().unwrap();
        assert_eq!(
            (result.token, result.timestamp, result.name),
            (Some(27), 42, "home".into())
        );
        assert!(focus_request(&mut Reader::new(&bytes)).is_err());
        for end in 0..bytes.len() {
            assert!(parse(&bytes[..end]).is_err());
        }
        bytes[8] ^= 4;
        assert!(parse(&bytes).is_err());
        bytes[8] ^= 4;
        let display = bytes.len() - 4;
        bytes[display] = 1;
        assert!(parse(&bytes).is_err());
    }

    #[test]
    fn null_focus_is_a_withdrawal_not_a_missing_request_or_zero_handle() {
        let mut w = Writer::default();
        w.i32(1).parcelable(|w| {
            null_binder(w);
            w.string("").i64(42).i32(0);
        });
        let clear = focus_request(&mut Reader::new(&w.bytes)).unwrap().unwrap();
        assert_eq!(clear.token, None);
        assert!(clear.parcel().offsets.is_empty());
        assert!(focus_request(&mut Reader::new(&[0; 4])).unwrap().is_none());
        for end in 0..w.bytes.len() {
            assert!(focus_request(&mut Reader::new(&w.bytes[..end])).is_err());
        }
        let last = w.bytes.len() - 4;
        w.bytes[last] = 1;
        assert!(focus_request(&mut Reader::new(&w.bytes)).is_err());
        let mut zero = Writer::default();
        let mut offsets = Vec::new();
        zero.i32(1).parcelable(|w| {
            w.handle(&mut offsets, 0);
            w.string("").i64(42).i32(0);
        });
        assert!(focus_request(&mut Reader::with_objects(&zero.bytes, &offsets)).is_err());
    }

    fn projection(token: u64) -> Vec<u8> {
        let mut w = Writer::default();
        for node in [token, 0] {
            w.i32(0x7362_2a85)
                .i32(0)
                .i64(node as i64)
                .i64(node as i64)
                .i32(0);
        }
        w.i32(0x1e).i32(1).i32(0).i32(0);
        for _ in 0..2 {
            w.i32(0).i32(0).i32(1080).i32(2400);
        }
        w.i32(1080).i32(2400);
        w.bytes
    }

    #[test]
    fn display_projection_requires_a_live_local_reference_and_identity_geometry() {
        let display = DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let validate = |bytes: &[u8]| {
            let mut r = Reader::with_objects(bytes, &[0]);
            display_state(&mut r, display)?;
            assert!(r.is_empty());
            Ok::<_, io::Error>(())
        };
        let bytes = projection(DISPLAY_TOKEN);
        validate(&bytes).unwrap();
        assert!(display_state(&mut Reader::new(&bytes), display).is_err());
        assert_eq!(
            validate(&projection(DISPLAY_TOKEN + 1)).unwrap_err().kind(),
            ErrorKind::PermissionDenied
        );
        for end in 0..bytes.len() {
            assert!(validate(&bytes[..end]).is_err());
        }
        for (word, value) in [
            (14, 1i32),
            (15, 0),
            (16, 1),
            (17, 1),
            (18, 1),
            (19, 1),
            (24, 1),
            (26, 720),
            (27, 1280),
        ] {
            let mut invalid = bytes.clone();
            invalid[4 * word..4 * word + 4].copy_from_slice(&value.to_le_bytes());
            assert!(validate(&invalid).is_err(), "field {word}");
        }
    }
}

#[test]
fn visible_window_preserves_only_the_supported_power_flag_change() {
    for flags in [0x81810120u32, 0x818101a0] {
        assert!(visual_flags(flags as i32));
        for bit in 0..32 {
            assert_eq!(visual_flags((flags ^ (1 << bit)) as i32), bit == 7);
        }
    }
}
