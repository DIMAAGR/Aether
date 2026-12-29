//! Parcel fields shared by server, application and drawing projections.
use super::*;

#[track_caller]
pub(super) fn invalid() -> io::Error {
    eprintln!(
        "surfaceflinger: invalid parcel at {}",
        std::panic::Location::caller()
    );
    ErrorKind::InvalidData.into()
}

#[track_caller]
pub(super) fn unsupported() -> io::Error {
    eprintln!(
        "surfaceflinger: unsupported parcel at {}",
        std::panic::Location::caller()
    );
    ErrorKind::Unsupported.into()
}

#[track_caller]
pub(super) fn empty(r: &mut Reader<'_>) -> io::Result<()> {
    let value = r.i32()?;
    if value != 0 {
        eprintln!("surfaceflinger: expected empty field, got {value}");
        return Err(unsupported());
    }
    Ok(())
}

pub(super) fn blob<'a>(r: &mut Reader<'a>) -> io::Result<&'a [u8]> {
    let length = usize::try_from(r.i32()?).map_err(|_| invalid())?;
    r.take(length)
}

pub(super) fn float(r: &mut Reader<'_>) -> io::Result<f32> {
    Ok(f32::from_bits(r.i32()? as u32))
}

pub(super) fn surface(r: &mut Reader<'_>) -> io::Result<LayerId> {
    r.nullable_local_binder()?
        .and_then(LayerId::from_binder)
        .ok_or_else(invalid)
}

pub(super) fn related(r: &mut Reader<'_>) -> io::Result<Option<LayerId>> {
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

// Null fields must not carry a dispatch endpoint.
pub(super) fn no_binder(r: &mut Reader<'_>) -> io::Result<()> {
    if r.nullable_local_binder()?.is_some() {
        return Err(unsupported());
    }
    Ok(())
}
