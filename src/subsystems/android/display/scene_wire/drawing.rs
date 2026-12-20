//! Android 15 r1 layer_state_t and BufferData, first CPU submission.
//! Validate the entire transaction before retaining any reference. The broker
//! has already matched the flattened native handle to the issued region.
use super::*;

#[derive(Debug)]
pub(in crate::subsystems::android::display) struct Frame {
    pub(in crate::subsystems::android::display) listener: u32,
    pub(in crate::subsystems::android::display) callbacks: Vec<(i64, i32)>,
    pub(in crate::subsystems::android::display) width: i32,
    pub(in crate::subsystems::android::display) height: i32,
    pub(in crate::subsystems::android::display) stride: i32,
    pub(in crate::subsystems::android::display) format: i32,
    pub(in crate::subsystems::android::display) dataspace: i32,
    pub(in crate::subsystems::android::display) buffer: u64,
    pub(in crate::subsystems::android::display) generation: i32,
    pub(in crate::subsystems::android::display) producer_id: i32,
    pub(in crate::subsystems::android::display) number: i64,
    pub(in crate::subsystems::android::display) crop: [i32; 4],
    pub(in crate::subsystems::android::display) destination: [i32; 4],
}

fn expect(r: &mut Reader<'_>, expected: i32) -> io::Result<()> {
    let actual = r.i32()?;
    if actual != expected {
        eprintln!(
            "surfaceflinger: unsupported drawing field at {} expected={expected} actual={actual}",
            r.position() - 4
        );
        return Err(unsupported());
    }
    Ok(())
}

fn rect(r: &mut Reader<'_>) -> io::Result<[i32; 4]> {
    Ok([r.i32()?, r.i32()?, r.i32()?, r.i32()?])
}

// Android 15 SurfaceComposerClient::doUncacheBufferTransaction.
// Only a single eviction, with no display, layer, input or listener changes.
pub(in crate::subsystems::android::display) fn eviction(
    r: &mut Reader<'_>,
) -> io::Result<(u32, u64)> {
    if blob_with_size(r)?.len() != 40 {
        return Err(invalid());
    }
    // Object count alone cannot distinguish a cache token and listener
    // from a layer and apply token. A layer is never an eviction, even
    // if its transaction also contains an uncache command.
    match r.i32()? {
        0 => {}
        1 => {
            let (id, what) = layer_header(r)?;
            eprintln!(
                "surfaceflinger: refused producer layer={} changes={what:#x} outside buffer submission",
                id.sequence()
            );
            return Err(unsupported());
        }
        _ => return Err(unsupported()),
    }
    empty(r)?;
    expect(r, 0x20)?;
    r.handle()?;
    empty(r)?;
    empty(r)?;
    if r.i64()? < 0 {
        return Err(invalid());
    }
    expect(r, 1)?;
    expect(r, 1)?;
    let listener = r.handle()?;
    let buffer = r.i64()? as u64;
    empty(r)?;
    empty(r)?;
    r.i64()?;
    empty(r)?;
    if !r.is_empty() {
        return Err(invalid());
    }
    Ok((listener, buffer))
}

pub(in crate::subsystems::android::display) fn parse(
    r: &mut Reader<'_>,
    what: u64,
    pid: u32,
    size: Option<u64>,
    cached: impl FnOnce(u64) -> Option<(i32, [i32; 2], i32)>,
) -> io::Result<Frame> {
    const BUFFER: u64 = 0x200000;
    const CALLBACKS: u64 = 0x20000000;
    const BUFFER_CROP: u64 = 0x2000;
    const DESTINATION: u64 = 1 << 32;
    const ALLOWED: u64 = BUFFER
        | CALLBACKS
        | BUFFER_CROP
        | DESTINATION
        | 0x40000
        | 0x80000
        | 0x800000
        | 0x1000000
        | 0x2000000
        | 0x4000000
        | (1 << 44);
    if what & !ALLOWED != 0 || what & (BUFFER | CALLBACKS) != BUFFER | CALLBACKS {
        return Err(unsupported());
    }
    r.take(56)?; // unchanged position, z, stack, flags, matrix and crop
    empty(r)?;
    empty(r)?; // relative and parent
    r.take(16)?;
    empty(r)?; // color, absent input window
    blob(r)?;
    empty(r)?;
    empty(r)?; // identity transform
    let dataspace = r.i32()?;
    blob(r)?; // HDR metadata
    blob(r)?; // damage, consumed as a full invalidation
    let api = r.i32()?;
    if what & 0x4000000 != 0 && api != 2 {
        return Err(unsupported());
    }
    empty(r)?; // sideband
    r.take(72)?;
    expect(r, 1)?;
    empty(r)?; // no metadata mutation
    r.take(24)?;
    expect(r, 1)?;
    let listener = r.handle()?;
    let callbacks = r.list(|r| {
        expect(r, 1)?;
        let id = r.i64()?;
        let kind = r.i32()?;
        if id <= 0 || !(0..=1).contains(&kind) {
            return Err(unsupported());
        }
        Ok((id, kind))
    })?;
    if callbacks.len() > 32
        || callbacks.is_empty()
        || callbacks
            .iter()
            .enumerate()
            .any(|(i, (id, _))| callbacks[..i].iter().any(|(prev, _)| prev == id))
    {
        return Err(invalid());
    }
    r.take(40)?;
    empty(r)?;
    r.take(4)?; // no auto refresh
    empty(r)?;
    r.take(40)?; // no blur, unchanged stretch
    let crop = rect(r)?;
    let destination = rect(r)?;
    r.take(8)?;
    expect(r, 1)?;
    expect(r, 1)?; // BufferData
    expect(r, 7)?;
    let allocation = if let Some(size) = size {
        expect(r, 1)?; // fence, frame number, cache insertion
        expect(r, 80)?;
        expect(r, 1)?;
        expect(r, u32::from_be_bytes(*b"GB01") as i32)?;
        let [width, height, stride, format] = rect(r)?;
        if !(1..=16384).contains(&width)
            || !(1..=16384).contains(&height)
            || stride != (width + 3) & !3
            || !matches!(format, 1 | 2)
            || stride as u64 * height as u64 * 4 != size
        {
            return Err(invalid());
        }
        expect(r, 1)?;
        let usage = r.i32()?;
        if !matches!(usage, 0x33 | 0x933) {
            return Err(unsupported());
        }
        expect(r, pid as i32)?;
        let buffer = (u64::from(pid) << 32) | u64::from(r.i32()? as u32);
        let generation = r.i32()?;
        for value in [1, 7, 0, width, height, stride, format, usage] {
            expect(r, value)?;
        }
        if r.i64()? == 0 {
            return Err(invalid());
        }
        r.file_object()?;
        Some((width, height, stride, format, generation, buffer))
    } else {
        empty(r)?;
        None
    };
    // Fence::NO_FENCE is a flattened count of zero with no second fd.
    for value in [1, 4, 0, 0] {
        expect(r, value)?;
    }
    let number = r.i64()?;
    if number <= 0 {
        return Err(invalid());
    }
    for _ in 0..3 {
        if r.handle()? != listener {
            return Err(unsupported());
        }
    }
    let buffer = r.i64()? as u64;
    if buffer >> 32 != u64::from(pid) {
        return Err(invalid());
    }
    empty(r)?;
    let (width, height, stride, format, generation) = match allocation {
        Some((w, h, s, f, g, id)) if id == buffer => (w, h, s, f, g),
        Some(_) => return Err(invalid()),
        None => {
            let (g, [w, h], format) = cached(buffer).ok_or_else(invalid)?;
            (w, h, (w + 3) & !3, format, g)
        }
    };
    r.i64()?; // no barrier
    let producer_id = r.i32()?;
    r.i64()?; // dequeue timestamp
    expect(r, 1)?;
    if blob_with_size(r)?.len() != 12 {
        return Err(invalid());
    }
    expect(r, 1)?;
    if r.nullable_local_binder()?.is_some() {
        return Err(unsupported());
    }
    r.take(16)?;
    empty(r)?; // displays
    if r.i32()? & !0x20 != 0 {
        return Err(unsupported());
    }
    r.handle()?; // apply token
    empty(r)?;
    empty(r)?;
    if r.i64()? < 0 {
        return Err(invalid());
    }
    expect(r, 1)?; // automatic timestamp
    empty(r)?;
    expect(r, 1)?;
    empty(r)?;
    r.i64()?;
    r.list(|r| r.i64())?;
    if !r.is_empty() {
        return Err(invalid());
    }
    Ok(Frame {
        listener,
        callbacks,
        width,
        height,
        stride,
        format,
        dataspace,
        buffer,
        generation,
        producer_id,
        number,
        crop,
        destination,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::binder::wire::Writer;

    #[test]
    fn two_objects_do_not_imply_a_cache_eviction() {
        let mut w = Writer::default();
        let mut offsets = Vec::new();
        w.i32(44);
        w.bytes.resize(44, 0);
        w.i32(0).i32(0).i32(0x20).handle(&mut offsets, 4);
        w.i32(0)
            .i32(0)
            .i64(30)
            .i32(1)
            .i32(1)
            .handle(&mut offsets, 7);
        w.i64(93).i32(0).i32(0).i64(45).i32(0);
        let parse =
            |bytes: &[u8], objects: &[u64]| eviction(&mut Reader::with_objects(bytes, objects));
        assert_eq!(parse(&w.bytes, &offsets).unwrap(), (7, 93));
        for n in 0..w.bytes.len() {
            assert!(parse(&w.bytes[..n], &offsets).is_err());
        }
        let mut layer = Writer::default();
        layer.bytes.extend_from_slice(&w.bytes[..44]);
        let id = (1i64 << 32) + 2;
        layer
            .i32(1)
            .i32(0x7362_2a85)
            .i32(0)
            .i64(id)
            .i64(id)
            .i32(12)
            .i32(2)
            .i64(1);
        let mut objects = vec![48];
        layer.handle(&mut objects, 4);
        assert_eq!(
            parse(&layer.bytes, &objects).unwrap_err().kind(),
            io::ErrorKind::Unsupported
        );
        assert_eq!(
            parse(&layer.bytes, &[]).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        layer.bytes[76..80].copy_from_slice(&3_i32.to_le_bytes());
        assert_eq!(
            parse(&layer.bytes, &objects).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        w.bytes[44..48].copy_from_slice(&1_i32.to_le_bytes());
        assert!(parse(&w.bytes, &offsets).is_err());
    }
}
