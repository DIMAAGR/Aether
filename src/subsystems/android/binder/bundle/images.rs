//! Remove only bitmap spans. Other metadata remains byte-for-byte opaque.
use crate::core::constants::android::parcel as parcel_types;
use super::*;

/// `MediaMetadata` as a typed object without its pictures. Their pixels are in
/// memory of the app, which does not go along, and a reader would fail on them.
pub(crate) fn without_pictures(object: &[u8]) -> io::Result<Vec<u8>> {
    let mut request = Reader::new(object);
    if request.i32()? == 0 {
        return Ok(object.to_vec());
    }
    let Some(data) = envelope(&mut request)?.filter(|data| !data.is_empty()) else {
        return Ok(object.to_vec());
    };
    let mut body = Reader::new(data);
    // Preserve opaque values byte for byte. Recording only rejected ranges
    // lets us allocate the final output once, even if every picture is gone.
    let mut removed = Vec::new();
    let mut size = data.len();
    let count = body.i32()?;
    for _ in 0..count {
        let start = body.position() as usize;
        body.nullable_string()?;
        let mut picture = false;
        match body.i32()? {
            VAL_NULL => {}
            VAL_STRING => drop(body.nullable_string()?),
            VAL_CHARSEQUENCE => drop(text(&mut body)?),
            VAL_INTEGER | VAL_FLOAT | VAL_BOOLEAN => drop(body.i32()?),
            VAL_LONG => drop(body.i64()?),
            VAL_PARCELABLE | VAL_LIST | VAL_MAP => {
                let length = usize::try_from(body.i32()?).map_err(|_| invalid())?;
                let class = Reader::new(body.take(length)?).nullable_string();
                picture = matches!(class, Ok(Some(class)) if class == parcel_types::BITMAP_CLASS);
            }
            _ => return Err(ErrorKind::Unsupported.into()),
        }
        if picture {
            let span = start..body.position() as usize;
            size -= span.len();
            removed.push(span);
        }
    }
    if !body.is_empty() {
        return Err(invalid());
    }
    let rest = request.take(request.remaining())?;
    let mut whole = Writer::default();
    whole.bytes.reserve_exact(12 + size + rest.len());
    whole
        .i32(1)
        .i32(size as i32)
        .i32(MAGIC)
        .i32(count - removed.len() as i32);
    let mut start = 4;
    for span in removed {
        whole.bytes.extend_from_slice(&data[start..span.start]);
        start = span.end;
    }
    whole.bytes.extend_from_slice(&data[start..]);
    whole.bytes.extend_from_slice(rest);
    Ok(whole.bytes)
}
