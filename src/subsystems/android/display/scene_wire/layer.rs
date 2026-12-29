//! Layer state, selected frame-rate preferences and completion groups.
use super::*;

pub(in super::super) fn drawing_target(r: &mut Reader<'_>) -> io::Result<(LayerId, u64)> {
    if blob_with_size(r)?.len() != 40 || r.i32()? != 1 {
        return Err(unsupported());
    }
    layer_header(r)
}

pub(super) fn layer_header(r: &mut Reader<'_>) -> io::Result<(LayerId, u64)> {
    let id = surface(r)?;
    if r.i32()? != id.sequence() {
        return Err(invalid());
    }
    Ok((id, r.i64()? as u64))
}

// LayerState.cpp writes byte values as Parcel int32s. Only fields
// selected by "what" may change the existing layer preference.
type RatePreferences = (Option<(i32, bool)>, Option<i32>);
pub(super) fn rate_preferences(r: &mut Reader<'_>, what: u64) -> io::Result<RatePreferences> {
    let category = r.i32()?;
    let smooth = r.i32()?;
    let strategy = r.i32()?;
    if (what & FRAME_RATE_CATEGORY != 0
        && (!(0..=5).contains(&category) || !matches!(smooth, 0 | 1)))
        || (what & FRAME_RATE_SELECTION != 0 && !(0..=2).contains(&strategy))
    {
        return Err(invalid());
    }
    Ok((
        (what & FRAME_RATE_CATEGORY != 0).then_some((category, smooth == 1)),
        (what & FRAME_RATE_SELECTION != 0).then_some(strategy),
    ))
}

// Pinned M05 subset: one ON_COMPLETE registration may cover several layers.
// Preserve the complete group or reject the transaction before applying it.
pub(super) fn read_completion(
    r: &mut Reader<'_>,
    id: LayerId,
    group: &mut Option<Completion>,
) -> io::Result<()> {
    if r.i32()? != 1 {
        return Err(unsupported());
    }
    let listener = r.handle()?;
    if listener == 0 {
        eprintln!("surfaceflinger: completion listener is the context manager");
        return Err(invalid());
    }
    for field in ["callback count", "callback parcelable marker"] {
        let value = r.i32()?;
        if value != 1 {
            eprintln!("surfaceflinger: completion {field}={value}");
            return Err(invalid());
        }
    }
    let callback = r.i64()?;
    if callback <= 0 || r.i32()? != 0 {
        return Err(unsupported());
    }
    let entry = group.get_or_insert_with(|| Completion {
        listener,
        callback,
        surfaces: Vec::new(),
    });
    if entry.listener != listener
        || entry.callback != callback
        || entry.surfaces.len() >= 32
        || entry.surfaces.contains(&id)
    {
        return Err(unsupported());
    }
    entry.surfaces.push(id);
    Ok(())
}

pub(super) fn layer(
    r: &mut Reader<'_>,
    group: &mut Option<Completion>,
    display: super::super::DisplayConfiguration,
    headless: bool,
) -> io::Result<(LayerId, Update)> {
    let (id, what) = layer_header(r)?;
    if what & !CHANGES != 0 || what & (Z | RELATIVE_Z) == Z | RELATIVE_Z {
        eprintln!("surfaceflinger: unsupported layer transaction changes {what:#x}");
        return Err(unsupported());
    }
    let position = [float(r)?, float(r)?];
    let z = r.i32()?;
    let stack = r.i32()? as u32;
    let flags = r.i32()? as u32;
    let mask = r.i32()? as u32;
    // No secure layer can be created in this profile. Clearing SECURE
    // preserves that invariant. Reject enabling it without a protected path.
    if what & FLAGS != 0
        && (mask & !(LAYER_HIDDEN | CAN_OCCLUDE | SECURE) != 0 || flags & mask & SECURE != 0)
    {
        eprintln!(
            "surfaceflinger: unsupported flags={flags:#x} mask={mask:#x} layer={}",
            id.sequence()
        );
        return Err(unsupported());
    }
    let matrix = [float(r)?, float(r)?, float(r)?, float(r)?];
    let crop = [r.i32()?, r.i32()?, r.i32()?, r.i32()?];
    let relative = related(r)?;
    let parent = related(r)?;
    r.take(12)?; // RGB, unused when eColorChanged is unset
    let alpha = float(r)?;
    let sink = if what & INPUT != 0 {
        Some(input_sink(r, display, headless)?)
    } else {
        empty(r)?;
        None
    };
    blob(r)?; // transparent region
    r.take(12)?; // buffer transform, inverse, dataspace
    blob(r)?; // HDR metadata
    blob(r)?; // damage region
    r.i32()?; // producer API
    empty(r)?; // sideband presence
    r.take(64)?; // color matrix
    let corner_radius = float(r)?;
    r.i32()?; // blur radius
    if r.i32()? != 1 {
        return Err(invalid());
    }
    empty(r)?; // metadata map
    r.take(20)?; // background RGBA and dataspace
    // The fixed headless scene starts with colorSpaceAgnostic=false.
    // Reasserting that state is valid. Conversion bypass is unsupported.
    let agnostic = r.i32()?;
    if what & COLOR_SPACE_AGNOSTIC != 0 && agnostic != 0 {
        return Err(unsupported());
    }
    if what & CALLBACKS != 0 {
        read_completion(r, id, group)?;
    } else {
        empty(r)?;
    }
    r.i32()?; // shadow
    let priority = r.i32()?;
    if what & FRAME_RATE_PRIORITY != 0 {
        eprintln!(
            "surfaceflinger: layer={} priority={priority} matrix={matrix:?} crop={crop:?} radius={corner_radius}",
            id.sequence()
        );
    }
    r.take(16)?; // frame rate and compatibility selectors
    let (category, selection_strategy) = rate_preferences(r, what)?;
    r.take(12)?; // transform hint, auto-refresh, dimming
    empty(r)?; // blur region count
    r.take(80)?; // stretch, buffer crop, destination frame, overlay, drop input
    empty(r)?; // buffer data presence
    if r.i32()? != 1 || blob_with_size(r)?.len() != 12 {
        return Err(invalid());
    }
    if r.i32()? != 1 || r.nullable_local_binder()?.is_some() {
        return Err(unsupported());
    }
    r.i32()?;
    let ratios = [float(r)?, float(r)?];
    r.i32()?;
    // Only the neutral SDR state on this fixed display.
    if what & EXTENDED_BRIGHTNESS != 0 && ratios != [1., 1.] {
        return Err(unsupported());
    }
    Ok((
        id,
        Update {
            sink,
            coalesced_historical_retirement: false,
            category,
            selection_strategy,
            priority: (what & FRAME_RATE_PRIORITY != 0).then_some(priority),
            parent: (what & REPARENT != 0).then_some(parent),
            z: (what & (Z | RELATIVE_Z) != 0).then_some((z, relative)),
            position: (what & POSITION != 0).then_some(position),
            matrix: (what & MATRIX != 0).then_some(matrix),
            corner_radius: (what & CORNER_RADIUS != 0).then_some(corner_radius),
            crop: (what & CROP != 0).then_some(crop),
            alpha: (what & ALPHA != 0).then_some(alpha),
            can_occlude: (what & FLAGS != 0 && mask & CAN_OCCLUDE != 0)
                .then_some(flags & CAN_OCCLUDE != 0),
            hidden: (what & FLAGS != 0 && mask & LAYER_HIDDEN != 0)
                .then_some(flags & LAYER_HIDDEN != 0),
            layer_stack: (what & STACK != 0).then_some(stack),
        },
    ))
}
