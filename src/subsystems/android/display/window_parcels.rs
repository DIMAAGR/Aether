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

pub(crate) const SESSION: &str = "android.view.IWindowSession";

fn unsupported() -> io::Error {
    io::ErrorKind::Unsupported.into()
}

fn bad() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn float(reader: &mut Reader<'_>) -> io::Result<f32> {
    Ok(f32::from_bits(reader.i32()? as u32))
}

fn boolean(reader: &mut Reader<'_>) -> io::Result<bool> {
    match reader.i32()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(bad()),
    }
}

/// `Parcel.readString8`.
fn string8(reader: &mut Reader<'_>) -> io::Result<Option<String>> {
    let n = reader.i32()?;
    if n == -1 {
        return Ok(None);
    }
    let n = usize::try_from(n).map_err(|_| bad())?;
    let bytes = reader.take(n.checked_add(1).ok_or_else(bad)?)?;
    if bytes[n] != 0 {
        return Err(bad());
    }
    // CharSequence permits embedded NULs unlike Reader::string8. Validate
    // the title before allocating storage owned by LayoutParams.
    std::str::from_utf8(&bytes[..n])
        .map(|value| Some(value.to_owned()))
        .map_err(|_| bad())
}

/// `TextUtils.writeToParcel` of a plain `CharSequence`. Spans are refused.
fn char_sequence(reader: &mut Reader<'_>) -> io::Result<Option<String>> {
    match reader.i32()? {
        1 => string8(reader),
        _ => Err(unsupported()),
    }
}

/// `writeTypedArray` that must be null.
fn no_array(reader: &mut Reader<'_>) -> io::Result<()> {
    if reader.i32()? == -1 {
        Ok(())
    } else {
        Err(unsupported())
    }
}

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

impl LayoutParams {
    pub(crate) fn read(r: &mut Reader<'_>) -> io::Result<Self> {
        let mut params = Self {
            width: r.i32()?,
            height: r.i32()?,
            x: r.i32()?,
            y: r.i32()?,
            kind: r.i32()?,
            flags: r.i32()?,
            private_flags: r.i32()?,
            soft_input_mode: r.i32()?,
            layout_in_display_cutout_mode: r.i32()?,
            gravity: r.i32()?,
            horizontal_margin: float(r)?,
            vertical_margin: float(r)?,
            format: r.i32()?,
            window_animations: r.i32()?,
            alpha: float(r)?,
            dim_amount: float(r)?,
            screen_brightness: float(r)?,
            button_brightness: float(r)?,
            rotation_animation: r.i32()?,
            token: r.binder()?,
            window_context_token: r.binder()?,
            package_name: r.nullable_string()?,
            title: char_sequence(r)?,
            screen_orientation: r.i32()?,
            preferred_refresh_rate: float(r)?,
            preferred_display_mode_id: r.i32()?,
            preferred_min_display_refresh_rate: float(r)?,
            preferred_max_display_refresh_rate: float(r)?,
            system_ui_visibility: r.i32()?,
            subtree_system_ui_visibility: r.i32()?,
            has_system_ui_listeners: boolean(r)?,
            input_features: r.i32()?,
            user_activity_timeout: r.i64()?,
            surface_insets: Rect::read(r)?,
            has_manual_surface_insets: boolean(r)?,
            receive_insets_ignoring_z_order: boolean(r)?,
            preserve_previous_surface_insets: boolean(r)?,
            accessibility_id_of_anchor: r.i64()?,
            accessibility_title: char_sequence(r)?,
            color_mode: r.i32()?,
            hide_timeout_milliseconds: r.i64()?,
            appearance: r.i32()?,
            behavior: r.i32()?,
            fit_insets_types: r.i32()?,
            fit_insets_sides: r.i32()?,
            fit_insets_ignoring_visibility: boolean(r)?,
            prefer_minimal_post_processing: boolean(r)?,
            blur_behind_radius: r.i32()?,
            wallpaper_touch_events_enabled: boolean(r)?,
            forcibly_shown_types: 0,
            display_flags: 0,
            desired_hdr_headroom: 0.0,
            frame_rate_boost_on_touch: false,
            frame_rate_power_savings_balanced: false,
        };
        // No provided insets: they belong to system bars.
        no_array(r)?;
        params.forcibly_shown_types = r.i32()?;
        no_array(r)?;
        params.display_flags = r.i32()?;
        params.desired_hdr_headroom = float(r)?;
        // Written because r1 ships `toolkitSetFrameRateReadOnly`.
        params.frame_rate_boost_on_touch = boolean(r)?;
        params.frame_rate_power_savings_balanced = boolean(r)?;
        Ok(params)
    }
}

/// `Rect.scale`: each edge times the scale, rounded half up.
pub(crate) fn scaled(rect: Rect, scale: f32) -> Rect {
    if scale == 1.0 {
        return rect;
    }
    let edge = |value: i32| (value as f32 * scale + 0.5) as i32;
    Rect {
        left: edge(rect.left),
        top: edge(rect.top),
        right: edge(rect.right),
        bottom: edge(rect.bottom),
    }
}

/// r1 `DisplayShape` of a rectangular display without offset or rotation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DisplayShape {
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) scale: f32,
}

impl DisplayShape {
    pub(crate) fn write(&self, writer: &mut Writer) {
        let (width, height) = (self.width, self.height);
        let spec = format!("M0,0 L{width},0 L{width},{height} L0,{height} Z");
        writer
            .string8(Some(&spec))
            .i32(width)
            .i32(height)
            .f32(1.0) // physical pixel ratio
            .i32(0) // rotation
            .i32(0) // offset x
            .i32(0) // offset y
            .f32(self.scale);
    }
}

/// The display cutout of a window: none, or none scaled for a compat app,
/// which r1 writes as an empty cutout carrying the scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Cutout {
    None,
    NoneScaled(f32),
}

impl Cutout {
    fn write(&self, writer: &mut Writer) {
        let Self::NoneScaled(scale) = self else {
            writer.i32(0);
            return;
        };
        let empty = |writer: &mut Writer| {
            writer.i32(1);
            Rect::default().write(writer);
        };
        writer.i32(1);
        empty(writer); // safe insets
        writer.i32(4); // bounds, one per side
        for _ in 0..4 {
            empty(writer);
        }
        empty(writer); // waterfall insets
        writer
            .i32(0)
            .i32(0)
            .i32(0)
            .i32(0) // display and physical sizes
            .f32(0.0) // density
            .string("") // cutout spec
            .i32(0) // rotation
            .f32(*scale)
            .f32(0.0) // physical pixel ratio
            .i32(-1); // no side overrides
    }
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

impl InsetsState {
    /// What the app sees of a `width` × `height` display through the
    /// inverse of its compat scale.
    pub(crate) fn for_display(width: i32, height: i32, inverse_scale: f32) -> Self {
        let frame = scaled(
            Rect {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            },
            inverse_scale,
        );
        Self {
            display_frame: frame,
            cutout: if inverse_scale == 1.0 {
                Cutout::None
            } else {
                Cutout::NoneScaled(inverse_scale)
            },
            rounded_corner_frame: frame,
            shape: DisplayShape {
                width,
                height,
                scale: inverse_scale,
            },
        }
    }

    pub(crate) fn write(&self, writer: &mut Writer) {
        self.display_frame.write(writer);
        self.cutout.write(writer);
        writer.i32(1).i32(0); // no rounded corners
        self.rounded_corner_frame.write(writer);
        // No privacy indicator bounds, for the four rotations.
        writer.i32(1).i32(4).i32(0).i32(0).i32(0).i32(0).i32(0);
        writer.i32(1);
        self.shape.write(writer);
        writer.i32(0); // sources
    }
}

/// r1 `InputChannel` of a window, as the native parcelable writes it: name,
/// the client's socket and the token. `token` is a node of the authority.
pub(crate) struct InputChannel {
    pub(crate) name: String,
    pub(crate) token: u64,
}

impl InputChannel {
    /// The socket goes with the parcel as its file.
    pub(crate) fn write(&self, writer: &mut Writer, offsets: &mut Vec<u64>) {
        // Present, then the native object.
        writer.i32(1).i32(1);
        let start = writer.bytes.len();
        writer.i32(0);
        writer.string(&self.name);
        // A non-null `ParcelFileDescriptor` without a comm channel.
        writer.i32(1).i32(0);
        offsets.push(writer.bytes.len() as u64);
        writer.i32(TYPE_FD as i32).i32(0).i64(0).i64(1);
        push_binder(writer, offsets, self.token);
        let size = (writer.bytes.len() - start) as i32;
        writer.bytes[start..start + 4].copy_from_slice(&size.to_le_bytes());
    }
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

impl ClientWindowFrames {
    pub(crate) fn write(&self, writer: &mut Writer) {
        self.frame.write(writer);
        self.display_frame.write(writer);
        self.parent_frame.write(writer);
        writer.i32(i32::from(self.attached_frame.is_some()));
        if let Some(frame) = self.attached_frame {
            frame.write(writer);
        }
        writer.i32(0).f32(self.compat_scale);
    }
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

impl SurfaceControl {
    pub(crate) fn write(&self, writer: &mut Writer, offsets: &mut Vec<u64>) {
        let (width, height) = (self.width as i32, self.height as i32);
        writer
            .string8(Some(&self.name))
            .i32(width)
            .i32(height)
            .i32(1);
        push_binder(writer, offsets, self.client);
        push_binder(writer, offsets, self.layer);
        writer
            .i32(self.layer_id)
            .string(&format!("{}#{}", self.name, self.layer_id))
            .i32(self.transform_hint as i32)
            .i32(width)
            .i32(height)
            .i32(self.format);
    }
}

/// Merged transaction ids a post-draw transaction may name.
const MAX_MERGED: u32 = 64;

/// The `SurfaceControl.Transaction` of `finishDrawing`, as Java writes it
/// (absent or present) and native `Transaction::writeToParcel` lays it out.
/// r1 merges it into the window's draw; this recorte accepts only one that
/// changes nothing: no display, layer, callback, focus, report-listener or
/// uncache entry. The reference's first draw sends such a transaction, which
/// only names the app's transactions it merged. Returns how many it names.
pub(crate) fn post_draw_transaction(r: &mut Reader<'_>) -> io::Result<u32> {
    if r.i32()? != 1 {
        return Err(bad());
    }
    if r.i32()? == 0 {
        return Ok(0);
    }
    let _id = r.i64()?;
    let _nest = r.i32()?;
    for _ in 0..3 {
        // Animation, early wakeup start and end.
        boolean(r)?;
    }
    let _desired_present_time = r.i64()?;
    let _auto_timestamp = boolean(r)?;
    // FrameTimelineInfo, a sized parcelable.
    let size = usize::try_from(r.i32()?).map_err(|_| bad())?;
    r.take(size.checked_sub(4).ok_or_else(bad)?)?;
    let _apply_token = r.binder()?;
    for _ in 0..3 {
        // Display states, listener callbacks and layer states.
        if r.i32()? != 0 {
            return Err(unsupported());
        }
    }
    // Focus requests (a parcelable vector, null or empty) and the
    // window-infos-reported listeners.
    if !matches!(r.i32()?, 0 | -1) || r.i32()? != 0 {
        return Err(unsupported());
    }
    // Buffers to uncache.
    if r.i32()? != 0 {
        return Err(unsupported());
    }
    let merged = u32::try_from(r.i32()?).map_err(|_| bad())?;
    if merged > MAX_MERGED {
        return Err(bad());
    }
    for _ in 0..merged {
        r.i64()?;
    }
    Ok(merged)
}

/// r1 `OnBackInvokedCallbackInfo`: the callback, its priority and whether
/// it animates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BackCallback {
    pub(crate) callback: Binder,
    pub(crate) priority: i32,
    pub(crate) animation: bool,
}

impl BackCallback {
    /// The nullable parcelable of `setOnBackInvokedCallbackInfo`.
    pub(crate) fn read(r: &mut Reader<'_>) -> io::Result<Option<Self>> {
        match r.i32()? {
            0 => Ok(None),
            1 => Ok(Some(Self {
                callback: r.binder()?,
                priority: r.i32()?,
                animation: boolean(r)?,
            })),
            _ => Err(bad()),
        }
    }
}

/// The `addToDisplayAsUser` reply: result, channel, insets, no active
/// controls, optional attached frame and the size compat scale.
pub(crate) fn add_to_display_reply(
    result: i32,
    channel: &InputChannel,
    insets: &InsetsState,
    attached: Option<Rect>,
    size_compat_scale: f32,
) -> (Vec<u8>, Vec<u64>) {
    let mut writer = Writer::default();
    let mut offsets = Vec::new();
    writer.i32(0).i32(result);
    channel.write(&mut writer, &mut offsets);
    writer.i32(1);
    insets.write(&mut writer);
    writer.i32(1).i32(-1); // no controls
    writer.i32(1);
    // WMS uses an invalid Rect for a missing out parameter.
    attached
        .unwrap_or(Rect {
            left: 0,
            top: 0,
            right: -1,
            bottom: -1,
        })
        .write(&mut writer);
    writer.i32(1).f32(size_compat_scale);
    (writer.bytes, offsets)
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

impl Relayout<'_> {
    pub(crate) fn write(&self) -> (Vec<u8>, Vec<u64>) {
        let mut writer = Writer::default();
        let mut offsets = Vec::new();
        writer.i32(0).i32(self.result).i32(1);
        self.frames.write(&mut writer);
        for configuration in self.configurations {
            configuration.write(&mut writer);
        }
        if let Some(surface) = self.surface {
            surface.write(&mut writer, &mut offsets);
        } else {
            // r1 SurfaceControl with no native object. No Binder grants.
            writer.string8(None).i32(0).i32(0).i32(0);
        }
        self.insets.write(&mut writer);
        writer.i32(-1); // no controls
        writer.i32(self.sync_seq_id);
        writer.i32(1);
        self.window.write(&mut writer);
        (writer.bytes, offsets)
    }
}

#[cfg(test)]
mod tests;
