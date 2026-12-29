//! Decode and scale client parameters while preserving the Parcel cursor.
use super::*;

pub(super) fn unsupported() -> io::Error {
    io::ErrorKind::Unsupported.into()
}

pub(super) fn bad() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn float(reader: &mut Reader<'_>) -> io::Result<f32> {
    Ok(f32::from_bits(reader.i32()? as u32))
}

pub(super) fn boolean(reader: &mut Reader<'_>) -> io::Result<bool> {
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
