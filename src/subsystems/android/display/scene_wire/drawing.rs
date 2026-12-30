//! Android 15 r1 layer_state_t and BufferData, first CPU submission.
//! Validate the entire transaction before retaining any reference. The broker
//! has already matched the flattened native handle to the issued region.
use super::*;
use crate::android::graphics_allocator::{GRAPHIC_BUFFER_MAGIC, USAGES, pixel_bytes};
use crate::core::constants::android::window::MAX_BUFFER_EDGE;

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
    /// The picture is in GPU memory, and the buffer only names it.
    pub(in crate::subsystems::android::display) slot:
        Option<std::sync::Arc<super::super::SharedSlot>>,
}

pub(super) fn expect(r: &mut Reader<'_>, expected: i32) -> io::Result<()> {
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

pub(super) fn rect(r: &mut Reader<'_>) -> io::Result<[i32; 4]> {
    Ok([r.i32()?, r.i32()?, r.i32()?, r.i32()?])
}

use crate::core::constants::android::window::LAYER_DESTINATION as DESTINATION;
/// Lists of callbacks in one frame.
pub(in crate::subsystems::android::display) const MAX_LISTS: usize = 4;

#[derive(Debug, PartialEq)]
pub(in crate::subsystems::android::display) enum Control {
    Evict(u32, u64),
    Configure(LayerId, [i32; 2]),
}

// r1 BLASTBufferQueue::update on a new surface. Only backpressure
// and a full destination at the origin, with no buffer or callbacks.
fn configure(r: &mut Reader<'_>) -> io::Result<Control> {
    let (id, what) = layer_header(r)?;
    if what != FLAGS | DESTINATION {
        return Err(unsupported());
    }
    r.take(16)?;
    expect(r, 0x100)?; // eEnableBackpressure
    expect(r, 0x100)?;
    r.take(32)?;
    let _ = drawing_fields(r)?;
    empty(r)?; // no listeners
    let (_, [x, y, w, h]) = frame_rects(r)?;
    if x != 0
        || y != 0
        || !(1..=MAX_BUFFER_EDGE).contains(&w)
        || !(1..=MAX_BUFFER_EDGE).contains(&h)
    {
        return Err(invalid());
    }
    empty(r)?; // no BufferData
    transaction_end(r, End::Setup)?;
    Ok(Control::Configure(id, [w, h]))
}

pub(in crate::subsystems::android::display) fn control(r: &mut Reader<'_>) -> io::Result<Control> {
    if blob_with_size(r)?.len() != 40 {
        return Err(invalid());
    }
    // Both operations carry two objects. Only a transaction with no
    // layer changes can be a doUncacheBufferTransaction.
    match r.i32()? {
        0 => {}
        1 => return configure(r),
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
    Ok(Control::Evict(listener, buffer))
}

#[derive(Debug, PartialEq)]
pub(in crate::subsystems::android::display) enum Synchronous {
    Empty,
    Opacity(LayerId, bool),
    /// Where a window lets a SurfaceView below it show. It changes no pixel.
    Hint(LayerId),
    /// A callback with no layer, `ON_COMMIT` or `ON_COMPLETE`.
    Callback {
        listener: u32,
        callback: i64,
        commit: bool,
    },
}

/// `eTransparentRegionChanged`.
const TRANSPARENT_REGION: u64 = 1 << 5;

// r1 ISurfaceComposer::setTransactionState. No display, input, wakeup,
// timing or cache effects. The apply token is borrowed only.
pub(in crate::subsystems::android::display) fn synchronous(
    r: &mut Reader<'_>,
) -> io::Result<Synchronous> {
    if r.i32()? != 44
        || r.i64()? != -1
        || r.i32()? != 0
        || r.i64()? != 0
        || r.i32()? != 0
        || r.i64()? != -1
        || r.i64()? != 0
    {
        return Err(unsupported());
    }
    match r.i32()? {
        0 => (),
        1 => {
            let (id, what) = layer_header(r)?;
            if !matches!(what, FLAGS | TRANSPARENT_REGION) {
                return Err(unsupported());
            }
            r.take(16)?;
            let flags = r.i32()?;
            const OPAQUE: i32 = 2;
            let hint = what == TRANSPARENT_REGION;
            if flags & !OPAQUE != 0 || r.i32()? != if hint { 0 } else { OPAQUE } {
                return Err(unsupported());
            }
            r.take(32)?;
            drawing_fields(r)?;
            empty(r)?;
            frame_rects(r)?;
            empty(r)?;
            transaction_end(r, End::Opacity)?;
            return Ok(if hint {
                Synchronous::Hint(id)
            } else {
                Synchronous::Opacity(id, flags != 0)
            });
        }
        _ => return Err(unsupported()),
    }
    empty(r)?;
    empty(r)?;
    if r.handle()? == 0 {
        return Err(invalid());
    }
    empty(r)?;
    empty(r)?;
    if r.i64()? != 0 {
        return Err(unsupported());
    }
    expect(r, 1)?;
    empty(r)?;
    let request = match r.i32()? {
        0 => {
            empty(r)?;
            Synchronous::Empty
        }
        1 => {
            expect(r, 1)?;
            let listener = r.handle()?;
            expect(r, 1)?;
            expect(r, 1)?;
            let callback = r.i64()?;
            // CallbackId::Type. ON_COMPLETE with jank data (2) is not offered.
            let kind = r.i32()?;
            if listener == 0 || callback <= 0 || !matches!(kind, 0 | 1) {
                return Err(unsupported());
            }
            Synchronous::Callback {
                listener,
                callback,
                commit: kind == 1,
            }
        }
        _ => return Err(unsupported()),
    };
    r.i64()?;
    // Read every merged ID, retaining only zero-sized values. A short ID
    // must still fail at its original cursor position.
    r.list(|r| r.i64().map(drop))?;
    if !r.is_empty() {
        return Err(invalid());
    }
    Ok(request)
}

fn drawing_fields(r: &mut Reader<'_>) -> io::Result<(i32, i32)> {
    empty(r)?;
    empty(r)?; // relative and parent
    r.take(16)?;
    empty(r)?; // color, absent input window
    blob(r)?;
    empty(r)?;
    empty(r)?; // identity transform
    let dataspace = r.i32()?;
    blob(r)?; // HDR metadata
    let damage = blob(r)?; // damage, still consumed as a full invalidation until Z05
    log_damage_if_traced(damage);
    let api = r.i32()?;
    empty(r)?; // sideband
    r.take(72)?;
    expect(r, 1)?;
    empty(r)?; // no metadata mutation
    r.take(24)?;
    Ok((dataspace, api))
}

fn log_damage_if_traced(raw: &[u8]) {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ENABLED
        .get_or_init(|| std::env::var_os("AETHER_TRACE_DAMAGE").as_deref() == Some("1".as_ref()))
    {
        return;
    }
    let mut r = Reader::new(raw);
    if let (Ok(count), Ok(l), Ok(t), Ok(ri), Ok(b)) = (r.i32(), r.i32(), r.i32(), r.i32(), r.i32())
    {
        eprintln!(
            "surfaceflinger: damage count={count} rect=[{l},{t},{ri},{b}] bytes={}",
            raw.len()
        );
    } else {
        eprintln!(
            "surfaceflinger: damage empty_or_unparsed bytes={}",
            raw.len()
        );
    }
}

fn frame_rects(r: &mut Reader<'_>) -> io::Result<([i32; 4], [i32; 4])> {
    r.take(40)?;
    empty(r)?;
    r.take(4)?; // no auto refresh
    empty(r)?;
    r.take(40)?; // no blur, unchanged stretch
    let crop = rect(r)?;
    let destination = rect(r)?;
    r.take(8)?;
    Ok((crop, destination))
}

#[derive(Clone, Copy)]
enum End {
    Setup,
    Opacity,
    Frame,
}

fn transaction_end(r: &mut Reader<'_>, kind: End) -> io::Result<()> {
    expect(r, 1)?;
    if blob_with_size(r)?.len() != 12 {
        return Err(invalid());
    }
    expect(r, 1)?;
    if r.nullable_local_binder()?.is_some() {
        return Err(unsupported());
    }
    r.take(4)?;
    // The display reports no HDR headroom, so its ratio stays at one. The
    // desired ratio is only a wish of the renderer.
    if f32::from_bits(r.i32()? as u32) != 1. {
        return Err(unsupported());
    }
    r.take(8)?; // desired ratio and caching hint
    empty(r)?; // displays
    let flags = r.i32()?;
    if !matches!(
        (kind, flags),
        (End::Setup, 0x20) | (End::Opacity, 0) | (End::Frame, 0 | 0x20)
    ) {
        return Err(unsupported());
    }
    if r.handle()? == 0 && matches!(kind, End::Opacity) {
        return Err(invalid());
    } // apply token
    empty(r)?;
    empty(r)?;
    let desired = r.i64()?;
    if desired < 0 || matches!(kind, End::Opacity) && desired != 0 {
        return Err(invalid());
    }
    expect(r, 1)?; // automatic timestamp
    empty(r)?;
    expect(r, 1)?;
    empty(r)?;
    r.i64()?;
    if matches!(kind, End::Setup) {
        empty(r)?;
    } else {
        r.list(|r| r.i64().map(drop))?; // Same merged IDs as synchronous.
    }
    if !r.is_empty() {
        return Err(invalid());
    }
    Ok(())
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
        | (1 << 44)
        | PRODUCER_DISCONNECT
        | EXTENDED_BRIGHTNESS;
    if what & !ALLOWED != 0 || what & (BUFFER | CALLBACKS) != BUFFER | CALLBACKS {
        return Err(unsupported());
    }
    r.take(56)?; // unchanged position, z, stack, flags, matrix and crop
    let (dataspace, api) = drawing_fields(r)?;
    if what & 0x4000000 != 0 && !matches!(api, 1 | 2) {
        return Err(unsupported());
    }
    let (listener, callbacks) = listeners(r)?;
    let (crop, destination) = frame_rects(r)?;
    expect(r, 1)?; // hasBufferData
    let buffer = buffer_data(r, pid, size, listener, cached)?;
    transaction_end(r, End::Frame)?;
    Ok(buffer.frame(listener, callbacks, dataspace, crop, destination))
}

/// The one listener of a frame and its callbacks. A transaction that merged
/// another of the same surface names that listener once for each, and may
/// repeat a callback. It still runs once.
fn listeners(r: &mut Reader<'_>) -> io::Result<(u32, Vec<(i64, i32)>)> {
    let lists = r.list(|r| {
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
        Ok((listener, callbacks))
    })?;
    let Some(&(listener, _)) = lists.first() else {
        return Err(unsupported());
    };
    if lists.len() > MAX_LISTS || lists.iter().any(|(other, _)| *other != listener) {
        return Err(unsupported());
    }
    let mut merged: Vec<(i64, i32)> = Vec::new();
    for (_, callbacks) in lists {
        let first = merged.len();
        for (i, &(id, kind)) in callbacks.iter().enumerate() {
            if callbacks[..i].iter().any(|(known, _)| *known == id) {
                return Err(invalid());
            }
            match merged.iter().position(|(known, _)| *known == id) {
                None => merged.push((id, kind)),
                Some(at) if at < first && merged[at].1 == kind => {}
                Some(_) => return Err(invalid()),
            }
        }
    }
    if merged.is_empty() || merged.len() > 32 {
        return Err(invalid());
    }
    Ok((listener, merged))
}

/// BufferData as its producer sent it, checked against the issued region.
pub(super) struct Submitted {
    width: i32,
    height: i32,
    stride: i32,
    format: i32,
    buffer: u64,
    generation: i32,
    producer_id: i32,
    number: i64,
}

impl Submitted {
    pub(super) fn frame(
        self,
        listener: u32,
        callbacks: Vec<(i64, i32)>,
        dataspace: i32,
        crop: [i32; 4],
        destination: [i32; 4],
    ) -> Frame {
        Frame {
            listener,
            callbacks,
            width: self.width,
            height: self.height,
            stride: self.stride,
            format: self.format,
            dataspace,
            buffer: self.buffer,
            generation: self.generation,
            producer_id: self.producer_id,
            number: self.number,
            crop,
            destination,
            slot: None,
        }
    }
}

/// The parcelable that follows `hasBufferData`.
pub(super) fn buffer_data(
    r: &mut Reader<'_>,
    pid: u32,
    size: Option<u64>,
    listener: u32,
    cached: impl FnOnce(u64) -> Option<(i32, [i32; 2], i32)>,
) -> io::Result<Submitted> {
    expect(r, 1)?; // BufferData
    expect(r, 7)?;
    let allocation = if let Some(size) = size {
        expect(r, 1)?; // fence, frame number, cache insertion
        expect(r, 80)?;
        expect(r, 1)?;
        expect(r, GRAPHIC_BUFFER_MAGIC as i32)?;
        let [width, height, stride, format] = rect(r)?;
        if !(1..=MAX_BUFFER_EDGE).contains(&width)
            || !(1..=MAX_BUFFER_EDGE).contains(&height)
            || stride != (width + 3) & !3
            || pixel_bytes(format).is_none_or(|bytes| stride as u64 * height as u64 * bytes != size)
        {
            return Err(invalid());
        }
        expect(r, 1)?;
        let usage = r.i32()?;
        if usage == 0 || i64::from(usage) & !USAGES != 0 {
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
    Ok(Submitted {
        width,
        height,
        stride,
        format,
        buffer,
        generation,
        producer_id,
        number,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::binder::wire::Writer;

    #[test]
    fn empty_transaction_excludes_all_effects_and_needs_an_apply_token() {
        let mut w = Writer::default();
        let mut offsets = Vec::new();
        w.i32(44).i64(-1).i32(0).i64(0).i32(0).i64(-1).i64(0);
        w.i32(0).i32(0).i32(0).handle(&mut offsets, 4);
        w.i32(0)
            .i32(0)
            .i64(0)
            .i32(1)
            .i32(0)
            .i32(0)
            .i32(0)
            .i64(42)
            .i32(0);
        let parse = |bytes: &[u8]| synchronous(&mut Reader::with_objects(bytes, &offsets));
        parse(&w.bytes).unwrap();
        assert!(synchronous(&mut Reader::new(&w.bytes)).is_err());
        for n in 0..w.bytes.len() {
            assert!(parse(&w.bytes[..n]).is_err());
        }
        for offset in [
            4, 12, 16, 24, 28, 36, 44, 48, 52, 64, 84, 88, 92, 100, 104, 108, 112, 124,
        ] {
            let mut bytes = w.bytes.clone();
            bytes[offset..offset + 4]
                .copy_from_slice(&(if offset == 64 { 0i32 } else { 2 }).to_le_bytes());
            assert!(parse(&bytes).is_err(), "{offset}");
        }
        // One may stand for others that were merged into it.
        let mut merged = w.bytes.clone();
        let end = merged.len() - 4;
        merged[end..].copy_from_slice(&2i32.to_le_bytes());
        assert!(parse(&merged).is_err());
        merged.extend([7i64, 9].map(i64::to_le_bytes).concat());
        assert_eq!(parse(&merged).unwrap(), Synchronous::Empty);
        w.i32(0);
        assert!(parse(&w.bytes).is_err());
    }

    #[test]
    fn a_surface_free_completion_is_not_a_commit_or_a_display_receipt() {
        let mut w = Writer::default();
        let mut offsets = Vec::new();
        w.i32(44).i64(-1).i32(0).i64(0).i32(0).i64(-1).i64(0);
        w.i32(0).i32(0).i32(0).handle(&mut offsets, 4);
        w.i32(0)
            .i32(0)
            .i64(0)
            .i32(1)
            .i32(0)
            .i32(1)
            .i32(1)
            .handle(&mut offsets, 5);
        w.i32(1).i32(1).i64(73).i32(0).i64(42).i32(0);
        let parse = |bytes: &[u8]| synchronous(&mut Reader::with_objects(bytes, &offsets));
        assert_eq!(
            parse(&w.bytes).unwrap(),
            Synchronous::Callback {
                listener: 5,
                callback: 73,
                commit: false
            }
        );
        let mut commit = w.bytes.clone();
        commit[160..164].copy_from_slice(&1i32.to_le_bytes());
        assert!(matches!(
            parse(&commit).unwrap(),
            Synchronous::Callback { commit: true, .. }
        ));
        assert!(synchronous(&mut Reader::with_objects(&w.bytes, &offsets[..1])).is_err());
        for n in 0..w.bytes.len() {
            assert!(parse(&w.bytes[..n]).is_err());
        }
        for (offset, value) in [(124, 0i32), (144, 2), (152, 0), (160, 2)] {
            let mut invalid = w.bytes.clone();
            invalid[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(parse(&invalid).is_err());
        }
        w.i32(0);
        assert!(parse(&w.bytes).is_err());
    }

    #[test]
    fn blast_setup_requires_the_whole_transaction_and_only_backpressure() {
        let mut w = Writer::default();
        let id = (1i64 << 32) + 2;
        w.i32(44);
        w.bytes.resize(44, 0);
        w.i32(1)
            .i32(0x7362_2a85)
            .i32(0)
            .i64(id)
            .i64(id)
            .i32(12)
            .i32(2)
            .i64((FLAGS | DESTINATION) as i64);
        let mut objects = vec![48];
        w.bytes.extend([0; 16]);
        let flags = w.bytes.len();
        w.i32(0x100).i32(0x100);
        w.bytes.extend([0; 32 + 132]);
        w.i32(1).i32(0);
        w.bytes.extend([0; 24 + 4 + 108]);
        let dest = w.bytes.len();
        w.i32(0).i32(0).i32(480).i32(320).i64(0);
        // LayerState.cpp:186. No Parcelable presence word follows false.
        let has_buffer = w.bytes.len();
        w.i32(0);
        w.i32(1).i32(16).i64(0).i32(0).i32(1).null_binder();
        let ratio = w.bytes.len() + 4;
        w.i32(0).i32(1f32.to_bits() as i32).i64(0);
        w.i32(0).i32(0x20).handle(&mut objects, 4);
        w.i32(0)
            .i32(0)
            .i64(30)
            .i32(1)
            .i32(0)
            .i32(1)
            .i32(0)
            .i64(45)
            .i32(0);
        let parse = |bytes: &[u8]| control(&mut Reader::with_objects(bytes, &objects));
        assert_eq!(
            parse(&w.bytes).unwrap(),
            Control::Configure(LayerId::from_binder(id as u64).unwrap(), [480, 320])
        );
        for n in 0..w.bytes.len() {
            assert!(parse(&w.bytes[..n]).is_err());
        }
        // Same LayerState layout for a synchronous opacity update.
        // FrameTimelineInfo has two invalid vsync ids and no input event.
        let mut opacity = w.bytes.clone();
        opacity[4..12].copy_from_slice(&(-1i64).to_le_bytes());
        opacity[28..36].copy_from_slice(&(-1i64).to_le_bytes());
        opacity[80..88].copy_from_slice(&FLAGS.to_le_bytes());
        opacity[flags + 4..flags + 8].copy_from_slice(&2i32.to_le_bytes());
        let token = objects[1] as usize;
        opacity[token - 4..token].fill(0);
        opacity[token + 36..token + 44].fill(0);
        let sync = |bytes: &[u8]| synchronous(&mut Reader::with_objects(bytes, &objects));
        for value in [0i32, 2] {
            opacity[flags..flags + 4].copy_from_slice(&value.to_le_bytes());
            assert_eq!(
                sync(&opacity).unwrap(),
                Synchronous::Opacity(LayerId::from_binder(id as u64).unwrap(), value == 2)
            );
            assert!(parse(&opacity).is_err());
        }
        for offset in [flags, flags + 4, has_buffer, token - 4, token + 36] {
            let mut invalid = opacity.clone();
            invalid[offset..offset + 4].copy_from_slice(&1i32.to_le_bytes());
            assert!(sync(&invalid).is_err());
        }
        // The transparent region is a hint, and changes no flag with it.
        opacity[80..88].copy_from_slice(&TRANSPARENT_REGION.to_le_bytes());
        assert!(sync(&opacity).is_err());
        opacity[flags..flags + 8].fill(0);
        assert_eq!(
            sync(&opacity).unwrap(),
            Synchronous::Hint(LayerId::from_binder(id as u64).unwrap())
        );
        opacity[80..88].copy_from_slice(&(TRANSPARENT_REGION | FLAGS).to_le_bytes());
        assert!(sync(&opacity).is_err());
        let mut extra = w.bytes.clone();
        extra.splice(has_buffer..has_buffer, 1i32.to_le_bytes());
        let mut shifted = objects.clone();
        shifted[1] += 4;
        assert!(control(&mut Reader::with_objects(&extra, &shifted)).is_err());
        for offset in [80, flags, flags + 4, dest, dest + 8, has_buffer, ratio] {
            let mut invalid = w.bytes.clone();
            invalid[offset..offset + 4].copy_from_slice(&(-1i32).to_le_bytes());
            assert!(parse(&invalid).is_err());
        }
        w.i32(0);
        assert!(parse(&w.bytes).is_err());
    }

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
            |bytes: &[u8], objects: &[u64]| control(&mut Reader::with_objects(bytes, objects));
        assert_eq!(parse(&w.bytes, &offsets).unwrap(), Control::Evict(7, 93));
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

    const PID: u32 = 21131;
    const OBJECTS: [u64; 8] = [120, 428, 492, 792, 840, 868, 896, 1032];
    /// Where the second list of callbacks and its two callbacks start.
    const SECOND: usize = 492;

    /// A frame of Fossify Clock while its window changed size twice.
    fn merged() -> Vec<u8> {
        let digits: String =
            include_str!("../../../../../tests/fixtures/quickcore/scene/merged-frame.txt")
                .split_whitespace()
                .collect();
        (0..digits.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap())
            .collect()
    }

    fn read(bytes: &[u8]) -> io::Result<Frame> {
        let mut r = Reader::with_objects(bytes, &OBJECTS);
        r.interface("android.ui.ISurfaceComposer")?;
        let (_, what) = drawing_target(&mut r)?;
        parse(&mut r, what, PID, Some(1080 * 1650 * 4), |_| None)
    }

    #[test]
    fn a_merged_frame_names_its_listener_twice_and_calls_back_once() {
        let frame = read(&merged()).unwrap();
        assert_eq!((frame.width, frame.height), (1080, 1650));
        assert_eq!(frame.listener, 69);
        assert_eq!(frame.callbacks, [(120, 0), (119, 0)]);
    }

    #[test]
    fn a_frame_has_one_listener_and_no_callback_of_two_kinds() {
        let with = |at: usize, value: i32| {
            let mut bytes = merged();
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
            read(&bytes)
        };
        // Another callback in the second list also counts.
        let frame = with(SECOND + 36, 121).unwrap();
        assert_eq!(frame.callbacks, [(120, 0), (119, 0), (121, 0)]);
        assert!(with(SECOND + 8, 70).is_err());
        assert!(with(SECOND + 44, 1).is_err());
        assert!(with(SECOND + 36, 119).is_err());
    }
}
