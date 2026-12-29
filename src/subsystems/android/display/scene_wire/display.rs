//! Sized fields and the supported logical display projection.
use super::*;

pub(super) fn blob_with_size<'a>(r: &mut Reader<'a>) -> io::Result<&'a [u8]> {
    let size = usize::try_from(r.i32()?).map_err(|_| invalid())?;
    r.take(size.checked_sub(4).ok_or_else(invalid)?)
}

// DisplayState::write, Android 15 r1. The session already owns the
// identity projection. Only idempotent updates can use that fixed plane.
// Validate the whole display part before publishing any layer changes.
pub(super) fn display_state(
    r: &mut Reader<'_>,
    display: super::super::DisplayConfiguration,
) -> io::Result<()> {
    const STACK: i32 = 2;
    const PROJECTION: i32 = 4;
    const SIZE: i32 = 8;
    const FLAGS: i32 = 16;
    if r.nullable_local_binder()? != Some(super::super::surface_flinger::DISPLAY_TOKEN) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    if r.nullable_local_binder()?.is_some() {
        return Err(unsupported());
    }
    let what = r.i32()?;
    let flags = r.i32()?;
    let stack = r.i32()?;
    let orientation = r.i32()?;
    // Rect is a fixed-size LightFlattenablePod, with no length word.
    let source = r.take(16)?;
    let destination = r.take(16)?;
    let size = [r.i32()?, r.i32()?];
    let extent = [display.width as i32, display.height as i32];
    let rect = [0, 0, extent[0], extent[1]].map(i32::to_le_bytes);
    if what & !(STACK | PROJECTION | SIZE | FLAGS) != 0
        || what & STACK != 0 && stack != 0
        || what & FLAGS != 0 && flags != 1
        || what & SIZE != 0 && size != extent
        || what & PROJECTION != 0
            && (orientation != 0
                || source != rect.as_flattened()
                || destination != rect.as_flattened())
    {
        eprintln!(
            "surfaceflinger: unsupported display what={what:#x} flags={flags} stack={stack} orientation={orientation} size={size:?}"
        );
        return Err(unsupported());
    }
    eprintln!(
        "surfaceflinger: verified display state what={what:#x} flags={flags} stack={stack} orientation={orientation}"
    );
    Ok(())
}
