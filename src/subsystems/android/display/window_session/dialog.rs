//! r1 WindowLayout and Gravity for a dialog or attached dropdown within
//! the full display. This calculation alone does not admit a second window.
use super::super::window_parcels::scaled;
use super::{DisplayConfiguration, LayoutParams, Rect, scene};

pub(super) const TYPE_APPLICATION: i32 = 2;
pub(super) const TYPE_APPLICATION_SUB_PANEL: i32 = 1002;
// Gravity.START | TOP | DISPLAY_CLIP_VERTICAL in the hosted LTR profile.
const DROPDOWN: i32 = 0x0080_0003 | 0x30 | 0x1000_0000;
const CENTER: i32 = 0x11;
const FLAG_DIM_BEHIND: i32 = 2;
const FLAG_LAYOUT_NO_LIMITS: i32 = 0x200;
const FLAG_SCALED: i32 = 0x4000;
const MATCH_PARENT: i32 = -1;
const WRAP_CONTENT: i32 = -2;

#[derive(Debug, PartialEq)]
pub(super) struct Geometry {
    pub frame: Rect,
    pub client_frame: Rect,
    pub surface_origin: [i32; 2],
    pub buffer_size: [i32; 2],
    pub dim: f32,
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
    anchored: bool,
) -> Option<(i32, i32)> {
    if attr < WRAP_CONTENT || !margin.is_finite() {
        return None;
    }
    if anchored {
        // PopupWindow can add with zero height before the first measure.
        // NO_LIMITS is only admitted for a frame wholly inside its parent.
        let size = measured.unwrap_or(attr);
        if size < 0 || (size == 0 && measured.is_some()) || margin != 0. || offset < 0 {
            return None;
        }
        let start = (offset as f32 * factor) as i32;
        let length = (size as f32 * factor + 0.5) as i32;
        let end = start.checked_add(length)?;
        return (end <= parent && (length > 0 || measured.is_none())).then_some((start, end));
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
    let anchored = attrs.kind == TYPE_APPLICATION_SUB_PANEL;
    let placement = match attrs.kind {
        TYPE_APPLICATION => attrs.gravity == CENTER && attrs.flags & FLAG_LAYOUT_NO_LIMITS == 0,
        TYPE_APPLICATION_SUB_PANEL => {
            attrs.gravity == DROPDOWN
                && attrs.flags & FLAG_LAYOUT_NO_LIMITS != 0
                && attrs.width > 0
                && attrs.height >= 0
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
    let (left, right) = axis(
        width,
        attrs.width,
        measured.map(|m| m[0]),
        attrs.x,
        attrs.horizontal_margin,
        factor,
        anchored,
    )?;
    let (top, bottom) = axis(
        height,
        attrs.height,
        measured.map(|m| m[1]),
        attrs.y,
        attrs.vertical_margin,
        factor,
        anchored,
    )?;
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
    Some(Geometry {
        frame,
        client_frame,
        surface_origin: [left - origin.left, top - origin.top],
        buffer_size,
        dim,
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
    const POPUP_FLAGS: i32 = FLAG_LAYOUT_NO_LIMITS
        | ALT_FOCUSABLE_IM
        | WATCH_OUTSIDE_TOUCH
        | SPLIT_TOUCH
        | super::FLAG_HARDWARE_ACCELERATED
        | LAYOUT_ATTACHED_IN_DECOR;
    let allowed = match attrs.kind {
        TYPE_APPLICATION => attrs.flags & UNSUPPORTED == 0,
        TYPE_APPLICATION_SUB_PANEL => attrs.flags & !POPUP_FLAGS == 0,
        _ => false,
    };
    allowed
        && attrs.alpha == 1.
        && attrs.input_features == 0
        && attrs.blur_behind_radius == 0
        && matches!(attrs.format, super::TRANSLUCENT | 1)
}

impl Geometry {
    pub(super) fn projection(&self, base: scene::LayerId) -> scene::Dialog {
        scene::Dialog {
            base,
            origin: self.surface_origin,
            frame_origin: [self.frame.left, self.frame.top],
            dim: self.dim,
            managed_pose: None,
        }
    }
}
