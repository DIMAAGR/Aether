//! Bufferless subset of the Android 15 r1 native ISurfaceComposer transaction.
//! The AOSP client writes every layer-state field, even if its bit is clear.
use super::scene::{LayerId, Update};
use crate::subsystems::android::binder::wire::Reader;
use std::io::{self, ErrorKind};

const POSITION: u64 = 0x1;
const Z: u64 = 0x2;
const ALPHA: u64 = 0x8;
const MATRIX: u64 = 0x10;
const FLAGS: u64 = 0x40;
const STACK: u64 = 0x80;
const RELATIVE_Z: u64 = 0x4000;
const REPARENT: u64 = 0x8000;
const CROP: u64 = 0x100000;
const CHANGES: u64 = POSITION | Z | ALPHA | MATRIX | FLAGS | STACK | RELATIVE_Z | REPARENT | CROP;
const LAYER_HIDDEN: u32 = 1;

fn invalid() -> io::Error {
    ErrorKind::InvalidData.into()
}

#[track_caller]
fn unsupported() -> io::Error {
    eprintln!(
        "surfaceflinger: unsupported parcel at {}",
        std::panic::Location::caller()
    );
    ErrorKind::Unsupported.into()
}

#[track_caller]
fn empty(r: &mut Reader<'_>) -> io::Result<()> {
    let value = r.i32()?;
    if value != 0 {
        eprintln!("surfaceflinger: expected empty field, got {value}");
        return Err(unsupported());
    }
    Ok(())
}

fn blob<'a>(r: &mut Reader<'a>) -> io::Result<&'a [u8]> {
    let length = usize::try_from(r.i32()?).map_err(|_| invalid())?;
    r.take(length)
}

fn float(r: &mut Reader<'_>) -> io::Result<f32> {
    Ok(f32::from_bits(r.i32()? as u32))
}

fn surface(r: &mut Reader<'_>) -> io::Result<LayerId> {
    r.nullable_local_binder()?
        .and_then(LayerId::from_binder)
        .ok_or_else(invalid)
}

fn related(r: &mut Reader<'_>) -> io::Result<Option<LayerId>> {
    if r.i32()? == 0 {
        return Ok(None);
    }
    r.nullable_local_binder()?.ok_or_else(invalid)?; // SurfaceComposerClient
    let id = surface(r)?;
    if r.i32()? != id.sequence() {
        return Err(invalid());
    }
    r.string()?; // name
    r.take(16)?; // transform hint, width, height, format
    Ok(Some(id))
}

fn layer(r: &mut Reader<'_>) -> io::Result<(LayerId, Update)> {
    let id = surface(r)?;
    if r.i32()? != id.sequence() {
        return Err(invalid());
    }
    let what = r.i64()? as u64;
    if what & !CHANGES != 0 || what & (Z | RELATIVE_Z) == Z | RELATIVE_Z {
        eprintln!("surfaceflinger: unsupported layer transaction changes {what:#x}");
        return Err(unsupported());
    }
    let position = [float(r)?, float(r)?];
    let z = r.i32()?;
    let stack = r.i32()? as u32;
    let flags = r.i32()? as u32;
    let mask = r.i32()? as u32;
    if what & FLAGS != 0 && mask & !LAYER_HIDDEN != 0 {
        return Err(unsupported());
    }
    let matrix = [float(r)?, float(r)?, float(r)?, float(r)?];
    let crop = [r.i32()?, r.i32()?, r.i32()?, r.i32()?];
    let relative = related(r)?;
    let parent = related(r)?;
    r.take(12)?; // RGB, unused when eColorChanged is unset
    let alpha = float(r)?;
    empty(r)?; // WindowInfo has no name or window token
    blob(r)?; // transparent region
    r.take(12)?; // buffer transform, inverse, dataspace
    blob(r)?; // HDR metadata
    blob(r)?; // damage region
    r.i32()?; // producer API
    empty(r)?; // sideband presence
    r.take(72)?; // color matrix, corner radius, blur radius
    if r.i32()? != 1 {
        return Err(invalid());
    }
    empty(r)?; // metadata map
    r.take(24)?; // background RGBA, dataspace, color-space agnostic
    empty(r)?; // per-layer completed/presented callbacks
    r.take(48)?; // shadow, frame rate, transform hint, auto-refresh, dimming
    empty(r)?; // blur region count
    r.take(80)?; // stretch, buffer crop, destination frame, overlay, drop input
    empty(r)?; // buffer data presence
    if r.i32()? != 1 || blob_with_size(r)?.len() != 12 {
        return Err(invalid());
    }
    if r.i32()? != 1 || r.nullable_local_binder()?.is_some() {
        return Err(unsupported());
    }
    r.take(16)?; // listener callback id, HDR ratios, caching hint
    Ok((
        id,
        Update {
            parent: (what & REPARENT != 0).then_some(parent),
            z: (what & (Z | RELATIVE_Z) != 0).then_some((z, relative)),
            position: (what & POSITION != 0).then_some(position),
            matrix: (what & MATRIX != 0).then_some(matrix),
            crop: (what & CROP != 0).then_some(crop),
            alpha: (what & ALPHA != 0).then_some(alpha),
            hidden: (what & FLAGS != 0 && mask & LAYER_HIDDEN != 0)
                .then_some(flags & LAYER_HIDDEN != 0),
            layer_stack: (what & STACK != 0).then_some(stack),
        },
    ))
}

fn blob_with_size<'a>(r: &mut Reader<'a>) -> io::Result<&'a [u8]> {
    let size = usize::try_from(r.i32()?).map_err(|_| invalid())?;
    r.take(size.checked_sub(4).ok_or_else(invalid)?)
}

// DisplayState::write, Android 15 r1. The session already owns the
// identity projection. Only idempotent updates can use that fixed plane.
// Validate the whole display part before publishing any layer changes.
fn display_state(r: &mut Reader<'_>, display: super::DisplayConfiguration) -> io::Result<()> {
    const STACK: i32 = 2;
    const PROJECTION: i32 = 4;
    const SIZE: i32 = 8;
    const FLAGS: i32 = 16;
    if r.nullable_local_binder()? != Some(super::surface_flinger::DISPLAY_TOKEN) {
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

pub(super) fn transaction(
    r: &mut Reader<'_>,
    display: super::DisplayConfiguration,
) -> io::Result<Vec<(LayerId, Update)>> {
    if blob_with_size(r)?.len() != 40 {
        return Err(invalid());
    }
    let layers = r.list(layer)?;
    match r.i32()? {
        0 => {}
        1 => display_state(r, display)?,
        _ => return Err(unsupported()),
    }
    // No early wakeup or frame-scheduling hints are admitted.
    let flags = r.i32()?;
    if flags & !0x20 != 0 {
        eprintln!("surfaceflinger: transaction flags {flags:#x}");
        return Err(unsupported());
    }
    r.binder_token()?;
    empty(r)?; // focus requests
    empty(r)?; // window info reporting
    let desired = r.i64()?;
    let automatic = r.i32()?;
    if desired != 0 || automatic != 1 {
        eprintln!("surfaceflinger: desired={desired} auto={automatic}");
        return Err(unsupported());
    }
    empty(r)?; // uncache buffer commands
    r.i32()?; // whether a listener had any registrations for this transaction
    empty(r)?; // transaction callbacks
    r.i64()?; // transaction id
    r.list(|reader| reader.i64())?; // merged transaction ids
    if !r.is_empty() {
        return Err(invalid());
    }
    Ok(layers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystems::android::{
        binder::wire::Writer,
        display::{DisplayConfiguration, surface_flinger::DISPLAY_TOKEN},
    };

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
