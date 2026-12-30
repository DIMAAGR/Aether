//! r1 WindowLayout and Gravity for a dialog or attached dropdown within
//! the full display. This calculation alone does not admit a second window.

use crate::core::constants::android::window::MAX_LAYOUT_COORDINATE;
use crate::core::constants::android::window::{FLAG_NOT_FOCUSABLE, FLAG_SCALED};

use super::super::window_parcels::scaled;
use super::{DisplayConfiguration, LayoutParams, Rect, scene};

pub(super) const TYPE_APPLICATION: i32 = 2;
const TYPE_APPLICATION_SUB_PANEL: i32 = 1002;
/// Context menus. It names a window like a sub-window does, and is laid out
/// like any dialog (r1 `WindowState.mLayoutAttached`).
pub(super) const TYPE_APPLICATION_ATTACHED_DIALOG: i32 = 1003;
const TYPE_APPLICATION_PANEL: i32 = 1000;
const TYPE_APPLICATION_ABOVE_SUB_PANEL: i32 = 1005;
/// FLAG_NOT_FOCUSABLE and FLAG_NOT_TOUCHABLE.
pub(super) const INERT: i32 = FLAG_NOT_FOCUSABLE | 0x10;
const TRANSPARENT: i32 = -2;
const OPAQUE: i32 = -1;
// Gravity.START | TOP | DISPLAY_CLIP_VERTICAL in the hosted LTR profile.
const RELATIVE: i32 = 0x0080_0000;
const DISPLAY_CLIP_HORIZONTAL: i32 = 0x0100_0000;
const DISPLAY_CLIP_VERTICAL: i32 = 0x1000_0000;
const CENTER: i32 = 0x11;
const FLAG_DIM_BEHIND: i32 = 2;
const FLAG_LAYOUT_IN_SCREEN: i32 = 0x100;
pub(super) const FLAG_LAYOUT_NO_LIMITS: i32 = 0x200;
const FLAG_FULLSCREEN: i32 = 0x400;
const FLAG_LAYOUT_INSET_DECOR: i32 = 0x0001_0000;
const MATCH_PARENT: i32 = -1;
const WRAP_CONTENT: i32 = -2;

/// A sub-window that r1 never gives focus: cursor handles, the selection
/// toolbar. It names the window it is attached to instead of the Activity.
pub(super) fn is_overlay(attrs: &LayoutParams) -> bool {
    is_panel(attrs) && attrs.flags & FLAG_NOT_FOCUSABLE != 0
}

/// The sub-windows of `PopupWindow`: 1000 by default, 1002 for a menu and 1005
/// for the toolbar. r1 only orders them apart. The one that takes the focus is
/// alone on top here, so the order between two of them is that of opening.
pub(super) fn is_panel(attrs: &LayoutParams) -> bool {
    matches!(
        attrs.kind,
        TYPE_APPLICATION_PANEL | TYPE_APPLICATION_SUB_PANEL | TYPE_APPLICATION_ABOVE_SUB_PANEL
    )
}

/// A window that keeps drawing but answers neither keys nor touches.
pub(super) fn is_leaving(attrs: &LayoutParams) -> bool {
    attrs.flags & INERT == INERT
}

/// An application-owned window that takes neither focus nor touch, such as a
/// custom in-app toast (`TYPE_APPLICATION` with `FLAG_NOT_FOCUSABLE | FLAG_NOT_TOUCHABLE`).
pub(super) fn is_inert_app(attrs: &LayoutParams) -> bool {
    attrs.kind == TYPE_APPLICATION && is_leaving(attrs)
}

#[derive(Debug, PartialEq)]
pub(super) struct Geometry {
    pub frame: Rect,
    pub client_frame: Rect,
    pub surface_origin: [i32; 2],
    pub buffer_size: [i32; 2],
    pub dim: f32,
    pub overlay: Option<[i32; 2]>,
}

/// r1 WindowLayout for an overlay over its parent's frame. FLAG_LAYOUT_NO_LIMITS
/// lets it leave the display. Without it the frame is moved back inside.
pub(super) fn overlay_geometry(
    attrs: &LayoutParams,
    display: DisplayConfiguration,
    factor: f32,
    parent: Rect,
    measured: Option<[i32; 2]>,
) -> Option<Geometry> {
    const TOP_LEFT: i32 = 0x33;
    const RELATIVE: i32 = 0x0080_0000;
    const CLIP_VERTICAL: i32 = 0x1000_0000;
    let full = scene::app_extent(display, 1. / factor)?;
    if attrs.gravity & !(RELATIVE | CLIP_VERTICAL) != TOP_LEFT
        || attrs.horizontal_margin != 0.
        || attrs.vertical_margin != 0.
    {
        return None;
    }
    let axis = |parent: [i32; 2], attr: i32, asked: Option<i32>, offset: i32, limit: i32| {
        let size = match attr {
            MATCH_PARENT => parent[1] - parent[0],
            WRAP_CONTENT => asked.unwrap_or(0),
            fixed => fixed,
        };
        // An empty one is a window too: `computeSurfaceSize` gives it 1x1.
        if !(0..=limit).contains(&size) {
            return None;
        }
        let mut start = parent[0].checked_add(offset)?;
        if attrs.flags & FLAG_LAYOUT_NO_LIMITS == 0 {
            start = start.clamp(0, limit - size);
        }
        // NO_LIMITS can leave an arbitrary client offset. Reject it before
        // forming the far edge for the compositor.
        if !(-MAX_LAYOUT_COORDINATE..=MAX_LAYOUT_COORDINATE).contains(&start) {
            return None;
        }
        Some([start, start.checked_add(size)?])
    };
    let [left, right] = axis(
        [parent.left, parent.right],
        attrs.width,
        measured.map(|m| m[0]),
        attrs.x,
        full[0],
    )?;
    let [top, bottom] = axis(
        [parent.top, parent.bottom],
        attrs.height,
        measured.map(|m| m[1]),
        attrs.y,
        full[1],
    )?;
    let client_frame = Rect {
        left,
        top,
        right,
        bottom,
    };
    let frame = scaled(client_frame, factor);
    let pad = attrs.surface_insets;
    let pads = [pad.left, pad.top, pad.right, pad.bottom];
    if pads.iter().any(|edge| !(0..=MAX_LAYOUT_COORDINATE).contains(edge)) {
        return None;
    }
    let origin = scaled(pad, factor);
    Some(Geometry {
        frame,
        client_frame,
        surface_origin: [frame.left - origin.left, frame.top - origin.top],
        buffer_size: [
            (right - left).max(1) + pad.left + pad.right,
            (bottom - top).max(1) + pad.top + pad.bottom,
        ],
        dim: 0.,
        overlay: Some([frame.right - frame.left, frame.bottom - frame.top]),
    })
}

/// A menu that takes the focus, placed from the frame of the dialog that
/// opened it. It has to fit the display, clipping along axes that declare
/// `DISPLAY_CLIP_*` (r1 `Gravity.applyDisplay`).
pub(super) fn menu_geometry(
    attrs: &LayoutParams,
    display: DisplayConfiguration,
    factor: f32,
    parent: Rect,
    measured: Option<[i32; 2]>,
) -> Option<Geometry> {
    let dim = if attrs.flags & FLAG_DIM_BEHIND != 0 {
        attrs.dim_amount
    } else {
        0.
    };
    if !(0.0..=1.0).contains(&dim) {
        return None;
    }
    let mut geometry = overlay_geometry(attrs, display, factor, parent, measured)?;
    let max_w = display.width as i32;
    let max_h = display.height as i32;
    let clip_h = attrs.gravity & DISPLAY_CLIP_HORIZONTAL != 0;
    let clip_v = attrs.gravity & DISPLAY_CLIP_VERTICAL != 0;
    let mut frame = geometry.frame;
    if clip_h && frame.left < max_w && frame.right > 0 {
        frame.left = frame.left.max(0);
        frame.right = frame.right.min(max_w);
    }
    if clip_v && frame.top < max_h && frame.bottom > 0 {
        frame.top = frame.top.max(0);
        frame.bottom = frame.bottom.min(max_h);
    }
    let inside = frame.left >= 0
        && frame.top >= 0
        && frame.right <= max_w
        && frame.bottom <= max_h
        && (frame.right > frame.left || measured.is_none())
        && (frame.bottom > frame.top || measured.is_none());
    if !inside {
        return None;
    }
    if frame != geometry.frame {
        let inverse = 1. / factor;
        let client_frame = scaled(frame, inverse);
        let pad = attrs.surface_insets;
        let origin = scaled(pad, factor);
        let w = client_frame.right - client_frame.left;
        let h = client_frame.bottom - client_frame.top;
        geometry.frame = frame;
        geometry.client_frame = client_frame;
        geometry.surface_origin = [frame.left - origin.left, frame.top - origin.top];
        geometry.buffer_size = [
            w.max(1).checked_add(pad.left)?.checked_add(pad.right)?,
            h.max(1).checked_add(pad.top)?.checked_add(pad.bottom)?,
        ];
    }
    Some(Geometry {
        dim,
        overlay: None,
        ..geometry
    })
}

// Gravity.apply centers with integer division, shifts by the truncated
// adjustment, then applyDisplay moves the frame back into the display.
fn axis(
    parent: i32,
    attr: i32,
    measured: Option<i32>,
    offset: i32,
    margin: f32,
    factor: f32,
) -> Option<(i32, i32)> {
    if attr < WRAP_CONTENT || !margin.is_finite() {
        return None;
    }
    let requested = measured.unwrap_or(if attr < 0 { parent } else { attr });
    let size = if attr == MATCH_PARENT {
        parent
    } else {
        ((requested as f32 * factor + 0.5) as i32).min(parent)
    };
    let shift = offset as f32 * factor + margin * parent as f32;
    if size <= 0 || !shift.is_finite() {
        return None;
    }
    let free = parent - size;
    let start = (free / 2).checked_add(shift as i32)?.clamp(0, free);
    Some((start, start + size))
}

/// r1 `Gravity.apply` + `Gravity.applyDisplay` for one axis of an attached
/// popup (`is_panel`) within `parent`. `pull` is its half of the gravity:
/// 1 centers, 3 is before and 5 is after.
///
/// When `DISPLAY_CLIP_*` is set (such as `PopupWindow`'s `DROPDOWN` gravity
/// with `DISPLAY_CLIP_VERTICAL`) or `FLAG_LAYOUT_NO_LIMITS` is clear, frames
/// that intersect `[0, parent]` are clipped or shifted back inside `[0, parent]`
/// so tall overflow menus in landscape/fullscreen windows scroll instead of
/// failing `relayout`. Origins wholly outside `parent` or beyond protocol
/// limits are still rejected.
#[allow(clippy::too_many_arguments)]
fn anchored_axis(
    parent: i32,
    attr: i32,
    measured: Option<i32>,
    offset: i32,
    margin: f32,
    factor: f32,
    pull: i32,
    clip: bool,
    no_limits: bool,
) -> Option<(i32, i32)> {
    if attr < WRAP_CONTENT
        || !margin.is_finite()
        || margin != 0.
        || !(-MAX_LAYOUT_COORDINATE..=MAX_LAYOUT_COORDINATE).contains(&offset)
    {
        return None;
    }
    if measured == Some(0) {
        return None;
    }
    let raw_size = match measured {
        Some(m) => m,
        None => match attr {
            MATCH_PARENT => parent,
            WRAP_CONTENT => 0,
            fixed => fixed,
        },
    };
    if !(0..=MAX_LAYOUT_COORDINATE).contains(&raw_size) {
        return None;
    }
    let length = if attr == MATCH_PARENT && measured.is_none() {
        parent
    } else {
        (raw_size as f32 * factor + 0.5) as i32
    };
    if length < 0 || (length == 0 && measured.is_some()) {
        return None;
    }
    let scaled_offset = (offset as f32 * factor) as i32;
    let start_raw = match pull {
        5 => parent.checked_sub(length)?.checked_sub(scaled_offset)?,
        1 => ((parent - length) / 2).checked_add(scaled_offset)?,
        _ => scaled_offset,
    };
    let end_raw = start_raw.checked_add(length)?;
    if measured.is_none() && length == 0 {
        // Not measured yet. r1 never refuses the anchor: Gravity.applyDisplay
        // moves it to the edge, as it does below once there is a size.
        let start = if no_limits {
            (0..=parent).contains(&start_raw).then_some(start_raw)?
        } else {
            start_raw.clamp(0, parent)
        };
        return Some((start, start));
    }
    if start_raw >= 0 && end_raw <= parent {
        return Some((start_raw, end_raw));
    }
    if clip {
        // Gravity.applyDisplay with DISPLAY_CLIP_*: clip to [0, parent],
        // rejecting popups placed completely outside the parent frame.
        if start_raw >= parent || end_raw <= 0 {
            return None;
        }
        let start = start_raw.max(0);
        let end = end_raw.min(parent);
        return (end > start).then_some((start, end));
    }
    if !no_limits {
        // Gravity.applyDisplay without DISPLAY_CLIP_*: shift into [0, parent],
        // then clip if the popup itself is larger than parent.
        let clamped_len = length.min(parent);
        if clamped_len <= 0 {
            return None;
        }
        let start = start_raw.clamp(0, parent - clamped_len);
        return Some((start, start + clamped_len));
    }
    None
}

pub(super) fn geometry(
    attrs: &LayoutParams,
    display: DisplayConfiguration,
    factor: f32,
    parent: Option<Rect>,
    measured: Option<[i32; 2]>,
) -> Option<Geometry> {
    let inverse = 1. / factor;
    let full = scene::app_extent(display, inverse)?;
    let parent = parent.unwrap_or_else(|| super::whole(full));
    // A modal borrows its owner's current top-left layout. The logical
    // display remains unchanged, including its density and compat scale.
    if parent.left != 0
        || parent.top != 0
        || !(1..=full[0]).contains(&parent.right)
        || !(1..=full[1]).contains(&parent.bottom)
    {
        return None;
    }
    let mut physical = scaled(parent, factor);
    physical.right = physical.right.min(display.width as i32);
    physical.bottom = physical.bottom.min(display.height as i32);
    let round_trip = scaled(physical, inverse);
    // When compatibility scaling rounds a fractional physical edge up,
    // keep only complete display pixels inside the granted client frame.
    let width = physical.right - i32::from(round_trip.right > parent.right);
    let height = physical.bottom - i32::from(round_trip.bottom > parent.bottom);
    let anchored = is_panel(attrs);
    // Placement and input projection must classify this same request alike.
    let inert = is_inert_app(attrs);
    let base_gravity = attrs.gravity & !(RELATIVE | DISPLAY_CLIP_HORIZONTAL | DISPLAY_CLIP_VERTICAL);
    let placement = match attrs.kind {
        TYPE_APPLICATION if inert => attrs.flags & FLAG_LAYOUT_NO_LIMITS == 0,
        TYPE_APPLICATION | TYPE_APPLICATION_ATTACHED_DIALOG => {
            attrs.gravity == CENTER && attrs.flags & FLAG_LAYOUT_NO_LIMITS == 0
        }
        _ if anchored => {
            [base_gravity & 0xf, base_gravity >> 4].iter().all(|pull| matches!(pull, 1 | 3 | 5))
                && attrs.width >= WRAP_CONTENT
                && attrs.height >= WRAP_CONTENT
                && (attrs.width != 0 || measured.is_none())
        }
        _ => false,
    };
    if !placement
        || attrs.flags & FLAG_SCALED != 0
        || scene::compat_factor(inverse) != Some(factor)
        || !(0.0..=1.0).contains(&attrs.alpha)
    {
        return None;
    }
    let dim = if attrs.flags & FLAG_DIM_BEHIND != 0 {
        attrs.dim_amount
    } else {
        0.
    };
    if !(0.0..=1.0).contains(&dim) {
        return None;
    }
    let (left, right, top, bottom) = if anchored {
        let no_limits = attrs.flags & FLAG_LAYOUT_NO_LIMITS != 0;
        let clip_h = attrs.gravity & DISPLAY_CLIP_HORIZONTAL != 0;
        let clip_v = attrs.gravity & DISPLAY_CLIP_VERTICAL != 0;
        let (l, r) = anchored_axis(
            width,
            attrs.width,
            measured.map(|m| m[0]),
            attrs.x,
            attrs.horizontal_margin,
            factor,
            base_gravity & 0xf,
            clip_h,
            no_limits,
        )?;
        let (t, b) = anchored_axis(
            height,
            attrs.height,
            measured.map(|m| m[1]),
            attrs.y,
            attrs.vertical_margin,
            factor,
            base_gravity >> 4,
            clip_v,
            no_limits,
        )?;
        (l, r, t, b)
    } else if inert {
        let h_bits = attrs.gravity & 0x07;
        let v_bits = (attrs.gravity >> 4) & 0x07;
        let (l, r) = gravity_axis(
            h_bits,
            width,
            attrs.width,
            measured.map(|m| m[0]),
            attrs.x,
            attrs.horizontal_margin,
            factor,
            false,
        )?;
        let (t, b) = gravity_axis(
            v_bits,
            height,
            attrs.height,
            measured.map(|m| m[1]),
            attrs.y,
            attrs.vertical_margin,
            factor,
            false,
        )?;
        (l, r, t, b)
    } else {
        let (l, r) = axis(
            width,
            attrs.width,
            measured.map(|m| m[0]),
            attrs.x,
            attrs.horizontal_margin,
            factor,
        )?;
        let (t, b) = axis(
            height,
            attrs.height,
            measured.map(|m| m[1]),
            attrs.y,
            attrs.vertical_margin,
            factor,
        )?;
        (l, r, t, b)
    };
    let frame = Rect {
        left,
        top,
        right,
        bottom,
    };
    // WindowState scales the edges separately. Only the surface position
    // uses scaled insets. The producer allocates in client pixels.
    let client_frame = scaled(frame, inverse);
    let pad = attrs.surface_insets;
    if [pad.left, pad.top, pad.right, pad.bottom]
        .iter()
        .any(|&v| v < 0)
    {
        return None;
    }
    let origin = scaled(pad, factor);
    let width = client_frame.right - client_frame.left;
    let height = client_frame.bottom - client_frame.top;
    let buffer_size = [
        width.max(1).checked_add(pad.left)?.checked_add(pad.right)?,
        height
            .max(1)
            .checked_add(pad.top)?
            .checked_add(pad.bottom)?,
    ];
    let overlay = inert.then_some([frame.right - frame.left, frame.bottom - frame.top]);
    Some(Geometry {
        frame,
        client_frame,
        surface_origin: [left - origin.left, top - origin.top],
        buffer_size,
        dim,
        overlay,
    })
}

/// Whether a `TYPE_BASE_APPLICATION` window asks for floating/dialog placement
/// rather than filling the task bounds or matching a top-left host resize.
pub(super) fn is_dialog_activity(attrs: &LayoutParams) -> bool {
    const TOP_LEFT: i32 = 0x33;
    const RELATIVE: i32 = 0x0080_0000;
    const CLIP: i32 = 0x1000_0000 | 0x0100_0000;
    if attrs.kind != super::TYPE_BASE_APPLICATION {
        return false;
    }
    if [attrs.width, attrs.height] == [MATCH_PARENT, MATCH_PARENT] {
        return false;
    }
    let plain_top_left = attrs.width > 0
        && attrs.height > 0
        && attrs.gravity & !(RELATIVE | CLIP) == TOP_LEFT
        && attrs.x == 0
        && attrs.y == 0
        && attrs.horizontal_margin == 0.
        && attrs.vertical_margin == 0.
        && attrs.flags & FLAG_DIM_BEHIND == 0;
    !plain_top_left
}

/// Whether a dialog-themed `TYPE_BASE_APPLICATION` obeys the hosted window
/// policy (no display scaling override, valid alpha/dim, no blur/input overrides).
pub(super) fn supported_activity(attrs: &LayoutParams) -> bool {
    let dim = if attrs.flags & FLAG_DIM_BEHIND != 0 {
        attrs.dim_amount
    } else {
        0.
    };
    attrs.kind == super::TYPE_BASE_APPLICATION
        && attrs.flags & FLAG_SCALED == 0
        && attrs.alpha == 1.
        && (0.0..=1.0).contains(&dim)
        && attrs.input_features == 0
}

/// r1 `Gravity.apply` + `Gravity.applyDisplay` for one axis in the hosted LTR
/// profile. `START`/`END` map to `LEFT`/`RIGHT` when `RELATIVE_LAYOUT_DIRECTION`
/// is handled by the caller.
fn gravity_axis(
    bits: i32,
    parent: i32,
    attr: i32,
    measured: Option<i32>,
    offset: i32,
    margin: f32,
    factor: f32,
    no_limits: bool,
) -> Option<(i32, i32)> {
    const AXIS_PULL_BEFORE: i32 = 0x2;
    const AXIS_PULL_AFTER: i32 = 0x4;
    const AXIS_SPECIFIED: i32 = 0x1;
    if attr < WRAP_CONTENT || !margin.is_finite() {
        return None;
    }
    let specified = bits & AXIS_SPECIFIED != 0;
    let before = specified && bits & AXIS_PULL_BEFORE != 0;
    let after = specified && bits & AXIS_PULL_AFTER != 0;
    let fill = before && after;
    let requested = measured.unwrap_or(if attr < 0 { parent } else { attr });
    let mut size = if attr == MATCH_PARENT || fill {
        parent
    } else {
        (requested as f32 * factor + 0.5) as i32
    };
    if !no_limits {
        size = size.min(parent);
    }
    let shift = offset as f32 * factor + margin * parent as f32;
    if size <= 0 || size > MAX_LAYOUT_COORDINATE || !shift.is_finite() {
        return None;
    }
    let shift = shift as i32;
    // FILL starts at the leading edge. Never let a wrapped offset select
    // the opposite edge when clamping the activity or inert window.
    let mut start = if before {
        shift
    } else if after {
        (parent - size).checked_sub(shift)?
    } else {
        ((parent - size) / 2).checked_add(shift)?
    };
    if !no_limits {
        start = start.clamp(0, (parent - size).max(0));
    }
    let end = start.checked_add(size)?;
    ((-MAX_LAYOUT_COORDINATE..=MAX_LAYOUT_COORDINATE).contains(&start)
        && (-MAX_LAYOUT_COORDINATE..=MAX_LAYOUT_COORDINATE).contains(&end))
    .then_some((start, end))
}

/// r1 `WindowLayout.computeFrames` for a floating/dialog-themed Activity
/// (`TYPE_BASE_APPLICATION`) within its parent/task frame.
pub(super) fn activity_geometry(
    attrs: &LayoutParams,
    display: DisplayConfiguration,
    factor: f32,
    parent: Option<Rect>,
    measured: Option<[i32; 2]>,
) -> Option<Geometry> {
    if !supported_activity(attrs) || scene::compat_factor(1. / factor) != Some(factor) {
        return None;
    }
    let inverse = 1. / factor;
    let full = scene::app_extent(display, inverse)?;
    let parent = parent.unwrap_or_else(|| super::whole(full));
    if parent.left != 0
        || parent.top != 0
        || !(1..=full[0]).contains(&parent.right)
        || !(1..=full[1]).contains(&parent.bottom)
    {
        return None;
    }
    let mut physical = scaled(parent, factor);
    physical.right = physical.right.min(display.width as i32);
    physical.bottom = physical.bottom.min(display.height as i32);
    let round_trip = scaled(physical, inverse);
    let width = physical.right - i32::from(round_trip.right > parent.right);
    let height = physical.bottom - i32::from(round_trip.bottom > parent.bottom);
    let no_limits = attrs.flags & FLAG_LAYOUT_NO_LIMITS != 0;
    let h_bits = attrs.gravity & 0x07;
    let v_bits = (attrs.gravity >> 4) & 0x07;
    let (left, right) = gravity_axis(
        h_bits,
        width,
        attrs.width,
        measured.map(|m| m[0]),
        attrs.x,
        attrs.horizontal_margin,
        factor,
        no_limits,
    )?;
    let (top, bottom) = gravity_axis(
        v_bits,
        height,
        attrs.height,
        measured.map(|m| m[1]),
        attrs.y,
        attrs.vertical_margin,
        factor,
        no_limits,
    )?;
    let frame = Rect {
        left,
        top,
        right,
        bottom,
    };
    let client_frame = scaled(frame, inverse);
    let pad = attrs.surface_insets;
    if [pad.left, pad.top, pad.right, pad.bottom]
        .iter()
        .any(|&v| v < 0)
    {
        return None;
    }
    let origin = scaled(pad, factor);
    let cw = client_frame.right - client_frame.left;
    let ch = client_frame.bottom - client_frame.top;
    let buffer_size = [
        cw.max(1).checked_add(pad.left)?.checked_add(pad.right)?,
        ch.max(1).checked_add(pad.top)?.checked_add(pad.bottom)?,
    ];
    let dim = if attrs.flags & FLAG_DIM_BEHIND != 0 {
        attrs.dim_amount
    } else {
        0.
    };
    Some(Geometry {
        frame,
        client_frame,
        surface_origin: [left - origin.left, top - origin.top],
        buffer_size,
        dim,
        overlay: None,
    })
}

/// Only modal, focusable application windows with a premultiplied surface.
/// The host does not implement secure display, outside-event watching,
/// blur or input policy overrides for this channel.
pub(super) fn supported(attrs: &LayoutParams) -> bool {
    const UNSUPPORTED: i32 = 0x4 | 0x8 | 0x10 | 0x20 | 0x2000 | 0x40000;
    // WATCH_OUTSIDE_TOUCH is meaningful with NOT_TOUCH_MODAL (r1
    // WindowManager.LayoutParams). Here the popup owns the whole gesture.
    const ALT_FOCUSABLE_IM: i32 = 0x0002_0000;
    const WATCH_OUTSIDE_TOUCH: i32 = 0x0004_0000;
    const SPLIT_TOUCH: i32 = 0x0080_0000;
    const LAYOUT_ATTACHED_IN_DECOR: i32 = 0x4000_0000;
    const POPUP_FLAGS: i32 = FLAG_DIM_BEHIND
        | FLAG_LAYOUT_IN_SCREEN
        | FLAG_LAYOUT_NO_LIMITS
        | FLAG_FULLSCREEN
        | FLAG_LAYOUT_INSET_DECOR
        | ALT_FOCUSABLE_IM
        | WATCH_OUTSIDE_TOUCH
        | SPLIT_TOUCH
        | super::FLAG_HARDWARE_ACCELERATED
        | LAYOUT_ATTACHED_IN_DECOR;
    // LAYOUT_IN_SCREEN, LAYOUT_INSET_DECOR, NOT_TOUCH_MODAL and NOT_TOUCHABLE.
    const OVERLAY_FLAGS: i32 = POPUP_FLAGS | FLAG_NOT_FOCUSABLE | 0x20 | 0x10;
    let allowed = match attrs.kind {
        _ if is_overlay(attrs) => attrs.flags & !OVERLAY_FLAGS == 0,
        TYPE_APPLICATION if is_inert_app(attrs) => attrs.flags & (UNSUPPORTED & !INERT) == 0,
        TYPE_APPLICATION | TYPE_APPLICATION_ATTACHED_DIALOG => attrs.flags & UNSUPPORTED == 0,
        _ if is_panel(attrs) => attrs.flags & !POPUP_FLAGS == 0,
        _ => false,
    };
    allowed
        && attrs.alpha == 1.
        && attrs.input_features == 0
        && attrs.blur_behind_radius == 0
        // An accelerated window gets a translucent surface whatever it asks
        // (r1 WindowStateAnimator). The selection toolbar asks TRANSPARENT.
        && (matches!(attrs.format, super::TRANSLUCENT | 1)
            || (matches!(attrs.format, TRANSPARENT | OPAQUE)
                && attrs.flags & super::FLAG_HARDWARE_ACCELERATED != 0))
}

impl Geometry {
    pub(super) fn projection(&self, base: scene::LayerId) -> scene::Dialog {
        scene::Dialog {
            base,
            origin: self.surface_origin,
            frame_origin: [self.frame.left, self.frame.top],
            dim: self.dim,
            managed_pose: None,
            overlay: self.overlay,
        }
    }
}
