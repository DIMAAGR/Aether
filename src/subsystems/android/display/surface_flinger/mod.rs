//! Session-owned control plane for Android 15 r1's native compositor clients.

use crate::core::constants::android::binder::{INTERFACE, PING};
use crate::core::constants::android::identity::FIRST_APPLICATION_UID;
use crate::core::constants::android::parcel::{
    EX_BAD_PARCELABLE, EX_ILLEGAL_ARGUMENT, EX_ILLEGAL_STATE, EX_SECURITY, EX_SERVICE_SPECIFIC,
    EX_UNSUPPORTED_OPERATION,
};

mod dispatch;
mod endpoint;
mod query;
mod submission;
pub(crate) use endpoint::serve;
use query::{
    display_query, encode_update, read_boost, read_creation, scene_exception, surface_client_call,
    unlatched_stats, write_display_query,
};

mod app_layers;
mod picture;
mod presentation;
use super::window_manager::HostedWindows;
use super::{DisplayConfiguration, DisplayView, SharedSlot, scene, scene_wire};
use super::{
    window_authority::WindowAuthority, window_manager::WindowManager, window_session::Compositor,
};
use crate::android::{admission::AdmittedApp, visual_fixture::VisualFixture};
use crate::{
    platforms::process::{Clock, clock_time},
    subsystems::android::binder::{
        Domain, FixturePrincipal, Parcel, STATUS_CODE,
        host_service::{Call, HostEvent, HostService, Service, Stability, push_binder},
        wire::{Reader, Writer},
    },
};
use presentation::Queue;
use std::{collections::BTreeMap, io, os::fd::AsFd, os::unix::net::UnixStream};

pub(super) const NAME: &str = "SurfaceFlingerAIDL";
const COMPOSER: &str = "android.gui.ISurfaceComposer";
use crate::core::constants::android::interfaces::SURFACE_COMPOSER as LEGACY;
const CONNECTION: &str = "android.gui.ISurfaceComposerClient";
const PUBLISHER: &str = "android.gui.IWindowInfosPublisher";
const LISTENER: &str = "android.gui.IWindowInfosListener";
const TUNNEL_LISTENER: &str = "android.gui.ITunnelModeEnabledListener";

const BOOT_FINISHED: u32 = 1;
const WINDOW_DEATH: u64 = 3 << 32;
// Untagged handles are reserved for the window manager's death watches.
const LISTENER_DEATH: u64 = 4 << 32;
const SET_FOCUSED_WINDOW: u32 = 3;
const CREATE_EVENTS: u32 = 2;
const EVENTS: &str = "android.gui.IDisplayEventConnection";
const STEAL_CHANNEL: u32 = 1;
const REQUEST_VSYNC: u32 = 3;
const LATEST_VSYNC: u32 = 4;
const CREATE_CONNECTION: u32 = 3;
const GET_PHYSICAL_DISPLAY_IDS: u32 = 6;
const GET_STATIC_DISPLAY_INFO: u32 = 12;
const GET_DYNAMIC_DISPLAY_INFO_FROM_ID: u32 = 13;
const GET_COMPOSITION_PREFERENCE: u32 = 33;
const GET_PHYSICAL_DISPLAY_TOKEN: u32 = 7;
const GET_MAX_ACQUIRED_BUFFER_COUNT: u32 = 64;
const CREATE_SURFACE: u32 = 1;
const SET_TRANSACTION_STATE: u32 = 8;
const ADD_TUNNEL_LISTENER: u32 = 43;
const REMOVE_TUNNEL_LISTENER: u32 = 44;
const NOTIFY_POWER_BOOST: u32 = 51;
const SET_GLOBAL_SHADOW_SETTINGS: u32 = 52;
const ADD_LISTENER: u32 = 65;
const REMOVE_LISTENER: u32 = 66;
const ACK_UPDATE: u32 = 1;
const WINDOW_INFOS_CHANGED: u32 = 1;
const ROOT: u64 = 1;
const UPDATE_PUBLISHER: u64 = 2;
const LEGACY_ROOT: u64 = 3;
pub(super) const DISPLAY_TOKEN: u64 = LEGACY_ROOT + 1;
const MAX_LISTENERS: usize = 32;
const PRODUCER_DEATH: u64 = 2 << 32;
const TUNNEL_DEATH: u64 = 1 << 32;

use crate::core::constants::android::status::NAME_NOT_FOUND;

enum WindowSlot<'a> {
    Reserved {
        plans: std::sync::mpsc::Receiver<Box<HostedWindows>>,
        pending: Option<Box<HostedWindows>>,
    },
    Ready(Box<WindowManager<'a, HostService>>),
}

type WindowList = std::sync::Arc<Vec<scene::InputWindow>>;

// A validated server listener identifies the input peer. Keep its Binder
// death watch from registration. Acquire the separate WMS watch only on
// acknowledged focus, before publishing input rights for this display.
struct WindowOwner {
    handle: Option<u32>,
    pid: u32,
}

struct Listener {
    id: i64,
    pid: u32,
    offered: Option<i64>,
    sent: Option<(Option<DisplayConfiguration>, WindowList, i64)>,
}

struct SurfaceFlinger<'a> {
    binder: &'a HostService,
    display: DisplayView,
    preview: Option<(AdmittedApp, UnixStream, Option<UnixStream>)>,
    // WMS can retire animation leashes after the presenter has gone.
    // This scheduling hint never grants presentation or input rights.
    interactive_schedule: bool,
    offered: Option<scene::LayerId>,
    // One presentation stream, potentially several independent producer queues.
    draining: Option<scene::LayerId>,
    // The finish request was already sent for a preceding base.
    finishing: bool,
    /// The size the window of the Mac asked for last.
    wanted: Option<[i32; 2]>,
    half_density: bool,
    picture: picture::Picture,
    last_serial: u32,
    announced: bool,
    panel: presentation::Panel,
    app_layers: app_layers::AppLayers,
    // Only the reader. This cannot keep a grant or its writer alive.
    disconnect: Option<std::sync::Arc<std::fs::File>>,
    retry_update: bool,
    events: BTreeMap<u64, (u32, u32, super::vsync::Events)>,
    listeners: BTreeMap<u32, Listener>,
    tunnel_listeners: BTreeMap<u32, u32>,
    global_shadow: Option<ShadowSettings>,
    windows: WindowAuthority<'a>,
    managed: Option<WindowSlot<'a>>,
    input_owner: Option<WindowOwner>,
    input_revoked: bool,
    // One bounded queue per layer. Only uncached submissions with an FD.
    // Retain the real read right and callback reference until consumption
    // or revocation, without claiming that presentation happened.
    pending: BTreeMap<scene::LayerId, Queue>,
    next_connection: u64,
    next_listener: i64,
    update_id: i64,
    sf_created: std::time::Instant,
    sf_first_received: Option<std::time::Instant>,
    sf_first_sent: Option<std::time::Instant>,
    #[cfg(all(target_os = "macos", feature = "keystore"))]
    iosurface: Option<std::sync::Arc<crate::platforms::iosurface_hub::IosurfaceHub>>,
}

/// Display-independent scene settings. An eventual renderer can consume
/// these values when a layer actually needs a shadow.
#[derive(PartialEq)]
struct ShadowSettings {
    ambient_rgba: [f32; 4],
    spot_rgba: [f32; 4],
    light_y: f32,
    light_z: f32,
    light_radius: f32,
}

#[test]
fn empty_completion_names_no_layer_or_fence() {
    for commit in [false, true] {
        let parcel = unlatched_stats(
            &scene_wire::Completion {
                listener: 4,
                callback: 73,
                surfaces: Vec::new(),
            },
            commit,
        );
        assert!(parcel.offsets.is_empty());
        let mut r = Reader::new(&parcel.bytes);
        r.interface("android.gui.ITransactionComposerListener")
            .unwrap();
        for _ in 0..5 {
            assert_eq!(r.i32().unwrap(), 1);
        }
        assert_eq!(r.i64().unwrap(), 73);
        assert_eq!(r.i32().unwrap(), i32::from(commit));
        assert_eq!(r.i64().unwrap(), -1);
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.i32().unwrap(), 0);
        assert!(r.is_empty());
    }
}

#[test]
fn completion_reports_no_latch_or_fences_and_preserves_layer_identity() {
    let group = scene_wire::Completion {
        listener: 4,
        callback: 73,
        surfaces: [47u64, 50]
            .map(|n| scene::LayerId::from_binder((1u64 << 32) + n).unwrap())
            .to_vec(),
    };
    let parcel = unlatched_stats(&group, false);
    assert_eq!(parcel.offsets.len(), 2);
    let mut r = Reader::with_objects(&parcel.bytes, &parcel.offsets);
    r.interface("android.gui.ITransactionComposerListener")
        .unwrap();
    for _ in 0..5 {
        assert_eq!(r.i32().unwrap(), 1);
    }
    assert_eq!(r.i64().unwrap(), 73);
    assert_eq!(r.i32().unwrap(), 0);
    assert_eq!(r.i64().unwrap(), -1);
    assert_eq!(r.i32().unwrap(), 0);
    assert_eq!(r.i32().unwrap(), 2);
    for id in group.surfaces {
        assert_eq!(r.i32().unwrap(), 1);
        assert_eq!(r.nullable_local_binder().unwrap(), Some(id.binder()));
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.i64().unwrap(), -1);
        for expected in [0, 0, 0, 1] {
            assert_eq!(r.i32().unwrap(), expected);
        }
        assert_eq!(r.i64().unwrap(), 0);
        assert_eq!(r.i64().unwrap(), 0);
        assert_eq!(r.i32().unwrap(), 0);
        for expected in [0, 16_666_667, 16_666_667, 0, 0] {
            assert_eq!(r.i64().unwrap(), expected);
        }
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.i32().unwrap(), 1);
        assert_eq!(r.i64().unwrap(), 0);
        assert_eq!(r.i64().unwrap(), 0);
    }
    assert!(r.is_empty());
}

#[test]
fn native_display_mode_tracks_the_session_configuration() -> io::Result<()> {
    let config = DisplayConfiguration::new(1080, 2220, 320)?;
    let mut bytes = Writer::default();
    for code in [
        GET_STATIC_DISPLAY_INFO,
        GET_DYNAMIC_DISPLAY_INFO_FROM_ID,
        GET_COMPOSITION_PREFERENCE,
    ] {
        write_display_query(&mut bytes, code, config);
    }
    let mut r = Reader::new(&bytes.bytes);
    r.parcelable(|info| {
        assert_eq!(info.i32()?, 0);
        assert_eq!(info.i32()?, 2f32.to_bits() as i32);
        assert_eq!(info.take(12)?, [0; 12]);
        assert!(info.is_empty());
        Ok(())
    })?;
    r.parcelable(|info| {
        assert_eq!(info.i32()?, 1);
        info.parcelable(|mode| {
            assert_eq!(mode.i32()?, 0);
            mode.parcelable(|size| {
                assert_eq!((size.i32()?, size.i32()?), (1080, 2220));
                assert!(size.is_empty());
                Ok(())
            })?;
            for expected in [320f32, 320., 0., 60., 60.] {
                assert_eq!(mode.i32()?, expected.to_bits() as i32);
            }
            assert_eq!(mode.take(28)?, [0; 28]);
            assert!(mode.is_empty());
            Ok(())
        })?;
        assert_eq!(info.i32()?, 0);
        assert_eq!(info.i32()?, 60f32.to_bits() as i32);
        assert_eq!(info.i32()?, 1);
        assert_eq!(info.i64()?, 0);
        info.parcelable(|hdr| {
            assert_eq!(hdr.i32()?, 0);
            for _ in 0..3 {
                assert_eq!(hdr.i32()?, (-1f32).to_bits() as i32);
            }
            assert!(hdr.is_empty());
            Ok(())
        })?;
        assert_eq!((info.i64()?, info.i32()?), (0, -1));
        assert!(info.is_empty());
        Ok(())
    })?;
    r.parcelable(|info| {
        for _ in 0..2 {
            assert_eq!((info.i32()?, info.i32()?), (0x0881_0000, 1));
        }
        assert!(info.is_empty());
        Ok(())
    })?;
    assert!(r.is_empty());
    Ok(())
}

#[test]
fn probe_display_queries_exclude_display_token_and_mutations() {
    for code in 1..=64 {
        assert_eq!(
            display_query(ROOT, code, 101),
            matches!(code, 6 | 12 | 13 | 33)
        );
        assert!(!display_query(LEGACY_ROOT, code, 101));
        assert!(!display_query(ROOT, code, 0));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn window_watch_is_local_and_retryable_without_boot_notification() {
        let mut owner = WindowOwner {
            pid: 7,
            handle: None,
        };
        assert!(
            owner
                .watch_once(|| Err(io::ErrorKind::PermissionDenied.into()))
                .is_err()
        );
        assert_eq!(owner.handle, None);
        owner.watch_once(|| Ok(3)).unwrap();
        owner.watch_once(|| panic!("reacquired watch")).unwrap();
        assert_eq!(owner.handle, Some(3));
        let mut another = WindowOwner {
            pid: 7,
            handle: None,
        };
        another.watch_once(|| Ok(5)).unwrap();
        assert_eq!(another.handle, Some(5));
    }

    #[test]
    fn equal_window_contents_do_not_transfer_an_ack_between_generations() {
        let display = super::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let initial = super::WindowList::default();
        let listener = super::Listener {
            id: 1,
            pid: 7,
            offered: None,
            sent: Some((Some(display), initial.clone(), 1)),
        };
        let owner = 7;
        assert!(listener.authorizes_focus(owner, Some(display), &initial));
        assert!(!listener.authorizes_focus(8, Some(display), &initial));
        assert!(!listener.authorizes_focus(owner, None, &initial));
        assert!(!listener.authorizes_focus(owner, Some(display), &WindowList::default()));
        let mut listener = listener;
        listener.offered = Some(1);
        assert!(!listener.authorizes_focus(owner, Some(display), &initial));
        assert!(listener.current(Some(display), &initial));
        assert!(!listener.current(None, &initial));
        assert!(!listener.current(Some(display), &super::WindowList::default()));
    }

    use super::*;

    #[test]
    fn home_session_cannot_modify_the_scene_or_inspect_a_peer() {
        let mut owners = WindowAuthority::default();
        assert!(owners.connect(9, 42, 1000));
        let mut call = Call {
            node: ROOT,
            pid: 42,
            code: CREATE_CONNECTION,
            uid: 1000,
            security_context: b"u:r:system_app:s0\0",
            parcel: &[],
            objects: &[],
        };
        assert!(surface_client_call(&call, &owners));
        call.code = GET_MAX_ACQUIRED_BUFFER_COUNT;
        assert!(surface_client_call(&call, &owners));
        call.pid = 0;
        assert!(!surface_client_call(&call, &owners));
        call.pid = 42;
        call.code = SET_GLOBAL_SHADOW_SETTINGS;
        assert!(!surface_client_call(&call, &owners));
        call.node = 9;
        call.code = CREATE_SURFACE;
        assert!(!surface_client_call(&call, &owners));
        call.code = INTERFACE;
        assert!(surface_client_call(&call, &owners));
        call.pid = 43;
        assert!(!surface_client_call(&call, &owners));
        owners.disconnect(9);
        call.pid = 42;
        assert!(!surface_client_call(&call, &owners));
    }

    #[test]
    fn only_the_application_of_a_session_creates_layers_in_it() {
        let mut owners = WindowAuthority::default();
        assert!(owners.connect(9, 42, 10009));
        let mut call = Call {
            node: 9,
            pid: 42,
            code: CREATE_SURFACE,
            uid: 10009,
            security_context: b"u:r:untrusted_app:s0\0",
            parcel: &[],
            objects: &[],
        };
        assert!(surface_client_call(&call, &owners));
        call.uid = 10010;
        assert!(!surface_client_call(&call, &owners));
        call.uid = 10009;
        call.pid = 43;
        assert!(!surface_client_call(&call, &owners));
        call.pid = 42;
        call.code = SET_GLOBAL_SHADOW_SETTINGS;
        assert!(!surface_client_call(&call, &owners));
    }

    #[test]
    fn composer_boost_requires_one_scalar_and_no_binder_objects() {
        let decode = |bytes: &[u8], objects: &[u64]| read_boost(&mut Reader::new(bytes), objects);
        assert_eq!(decode(&0i32.to_le_bytes(), &[]), Ok(0));
        assert_eq!(decode(&3i32.to_le_bytes(), &[]), Ok(3));
        assert_eq!(decode(&[0; 3], &[]), Err(EX_BAD_PARCELABLE));
        assert_eq!(decode(&[0; 8], &[]), Err(EX_BAD_PARCELABLE));
        assert_eq!(decode(&[0; 4], &[0]), Err(EX_BAD_PARCELABLE));
    }

    #[test]
    fn shadow_settings_decode_the_two_colors_and_light_geometry() {
        let ambient = [0.0f32, 0.0, 0.0, 0.125];
        let spot = [0.25f32, 0.5, 0.75, 1.0];
        let mut request = Writer::default();
        for rgba in [ambient, spot] {
            request.parcelable(|color| {
                for value in rgba {
                    color.i32(value.to_bits() as i32);
                }
            });
        }
        for scalar in [26.0f32, 18.0, 5.0] {
            request.i32(scalar.to_bits() as i32);
        }
        let settings = ShadowSettings::read(&mut Reader::new(&request.bytes)).unwrap();
        assert_eq!(settings.ambient_rgba, ambient);
        assert_eq!(settings.spot_rgba, spot);
        assert_eq!(
            [settings.light_y, settings.light_z, settings.light_radius],
            [26.0, 18.0, 5.0]
        );
        assert!(ShadowSettings::read(&mut Reader::new(&request.bytes[..56])).is_err());
        request.i32(0);
        assert!(ShadowSettings::read(&mut Reader::new(&request.bytes)).is_err());
    }
}
