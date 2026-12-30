//! r1 parcels of a window session (AET-169 G9.9.3): what an app sends to
//! `IWindowSession` and what the window authority answers.
//!
//! - [`LayoutParams`] is read from `addToDisplayAsUser` and `relayout`.
//!   Spans in titles, provided insets and per-rotation parameters are
//!   refused: no system bar or styled title is in this recorte.
//! - The answers are written: the [`InputChannel`], the [`InsetsState`], the
//!   [`ClientWindowFrames`], the [`SurfaceControl`] and the relayout result.
//!
//! A compat-scaled app sees the display through its inverse scale, as r1
//! `InsetsState.scale` does; [`InsetsState::for_display`] takes it.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]
use crate::subsystems::android::{
    activity::{
        configuration::{Configuration, Rect},
        transaction::ActivityWindowInfo,
    },
    binder::{
        TYPE_FD,
        host_service::push_binder,
        wire::{Binder, Reader, Writer},
    },
};
use std::io;

pub(crate) use crate::core::constants::android::interfaces::WINDOW_SESSION as SESSION;

mod layout;
mod response;

pub(crate) use layout::scaled;
pub(crate) use response::{add_to_display_reply, post_draw_transaction};

/// r1 `WindowManager.LayoutParams`, as `writeToParcel` lays it out.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LayoutParams {
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) kind: i32,
    pub(crate) flags: i32,
    pub(crate) private_flags: i32,
    pub(crate) soft_input_mode: i32,
    pub(crate) layout_in_display_cutout_mode: i32,
    pub(crate) gravity: i32,
    pub(crate) horizontal_margin: f32,
    pub(crate) vertical_margin: f32,
    pub(crate) format: i32,
    pub(crate) window_animations: i32,
    pub(crate) alpha: f32,
    pub(crate) dim_amount: f32,
    pub(crate) screen_brightness: f32,
    pub(crate) button_brightness: f32,
    pub(crate) rotation_animation: i32,
    pub(crate) token: Binder,
    pub(crate) window_context_token: Binder,
    pub(crate) package_name: Option<String>,
    pub(crate) title: Option<String>,
    pub(crate) screen_orientation: i32,
    pub(crate) preferred_refresh_rate: f32,
    pub(crate) preferred_display_mode_id: i32,
    pub(crate) preferred_min_display_refresh_rate: f32,
    pub(crate) preferred_max_display_refresh_rate: f32,
    pub(crate) system_ui_visibility: i32,
    pub(crate) subtree_system_ui_visibility: i32,
    pub(crate) has_system_ui_listeners: bool,
    pub(crate) input_features: i32,
    pub(crate) user_activity_timeout: i64,
    pub(crate) surface_insets: Rect,
    pub(crate) has_manual_surface_insets: bool,
    pub(crate) receive_insets_ignoring_z_order: bool,
    pub(crate) preserve_previous_surface_insets: bool,
    pub(crate) accessibility_id_of_anchor: i64,
    pub(crate) accessibility_title: Option<String>,
    pub(crate) color_mode: i32,
    pub(crate) hide_timeout_milliseconds: i64,
    pub(crate) appearance: i32,
    pub(crate) behavior: i32,
    pub(crate) fit_insets_types: i32,
    pub(crate) fit_insets_sides: i32,
    pub(crate) fit_insets_ignoring_visibility: bool,
    pub(crate) prefer_minimal_post_processing: bool,
    pub(crate) blur_behind_radius: i32,
    pub(crate) wallpaper_touch_events_enabled: bool,
    pub(crate) forcibly_shown_types: i32,
    pub(crate) display_flags: i32,
    pub(crate) desired_hdr_headroom: f32,
    pub(crate) frame_rate_boost_on_touch: bool,
    pub(crate) frame_rate_power_savings_balanced: bool,
}

/// r1 `DisplayShape` of a rectangular display without offset or rotation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DisplayShape {
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) scale: f32,
}

/// The display cutout of a window: none, or none scaled for a compat app,
/// which r1 writes as an empty cutout carrying the scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Cutout {
    None,
    NoneScaled(f32),
}

/// r1 `InsetsState` of a display without system bars, cutout or rounded
/// corners. Sources are not written: none exists in this runtime.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct InsetsState {
    pub(crate) display_frame: Rect,
    pub(crate) cutout: Cutout,
    pub(crate) rounded_corner_frame: Rect,
    pub(crate) shape: DisplayShape,
}

/// r1 `InputChannel` of a window, as the native parcelable writes it: name,
/// the client's socket and the token. `token` is a node of the authority.
pub(crate) struct InputChannel {
    pub(crate) name: String,
    pub(crate) token: u64,
}

/// r1 ClientWindowFrames, including the parent bounds of an attached subwindow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ClientWindowFrames {
    pub(crate) frame: Rect,
    pub(crate) display_frame: Rect,
    pub(crate) parent_frame: Rect,
    pub(crate) attached_frame: Option<Rect>,
    pub(crate) compat_scale: f32,
}

/// r1 `SurfaceControl` as a client receives it: the Java name and buffer
/// size, then the native object, with its composer client, the layer
/// handle, the layer, its name (the Java name and `#` the layer), its
/// transform hint and its format. The client and the layer handle are
/// nodes of the host service: the window authority shares it with the
/// compositor (decision (b) of G9.9.3b).
pub(crate) struct SurfaceControl {
    pub(crate) client: u64,
    pub(crate) layer: u64,
    pub(crate) layer_id: i32,
    pub(crate) name: String,
    pub(crate) transform_hint: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) format: i32,
}

/// r1 `OnBackInvokedCallbackInfo`: the callback, its priority and whether
/// it animates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BackCallback {
    pub(crate) callback: Binder,
    pub(crate) priority: i32,
    pub(crate) animation: bool,
}

/// The `relayout` reply: result and the `WindowRelayoutResult`.
pub(crate) struct Relayout<'a> {
    pub(crate) result: i32,
    pub(crate) frames: ClientWindowFrames,
    /// Global, override and merged.
    pub(crate) configurations: [&'a Configuration; 3],
    pub(crate) surface: Option<&'a SurfaceControl>,
    pub(crate) insets: InsetsState,
    pub(crate) sync_seq_id: i32,
    pub(crate) window: &'a ActivityWindowInfo,
}

#[cfg(test)]
mod tests;
