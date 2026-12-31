//! Window replies, object offsets and the corresponding draw acknowledgement.
use super::layout::{bad, unsupported};
use super::*;

impl DisplayShape {
    pub(crate) fn write(&self, writer: &mut Writer) {
        let (width, height) = (self.width, self.height);
        let spec = format!("M0,0 L{width},0 L{width},{height} L0,{height} Z");
        writer
            .string8(Some(&spec))
            .i32(width)
            .i32(height)
            .f32(1.0) // physical pixel ratio
            .i32(0) // rotation
            .i32(0) // offset x
            .i32(0) // offset y
            .f32(self.scale);
    }
}

impl Cutout {
    fn write(&self, writer: &mut Writer) {
        let Self::NoneScaled(scale) = self else {
            writer.i32(0);
            return;
        };
        let empty = |writer: &mut Writer| {
            writer.i32(1);
            Rect::default().write(writer);
        };
        writer.i32(1);
        empty(writer); // safe insets
        writer.i32(4); // bounds, one per side
        for _ in 0..4 {
            empty(writer);
        }
        empty(writer); // waterfall insets
        writer
            .i32(0)
            .i32(0)
            .i32(0)
            .i32(0) // display and physical sizes
            .f32(0.0) // density
            .string("") // cutout spec
            .i32(0) // rotation
            .f32(*scale)
            .f32(0.0) // physical pixel ratio
            .i32(-1); // no side overrides
    }
}

impl InsetsState {
    /// What the app sees of a `width` × `height` display through the
    /// inverse of its compat scale.
    pub(crate) fn for_display(width: i32, height: i32, inverse_scale: f32) -> Self {
        let frame = scaled(
            Rect {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            },
            inverse_scale,
        );
        Self {
            display_frame: frame,
            cutout: if inverse_scale == 1.0 {
                Cutout::None
            } else {
                Cutout::NoneScaled(inverse_scale)
            },
            rounded_corner_frame: frame,
            shape: DisplayShape {
                width,
                height,
                scale: inverse_scale,
            },
        }
    }

    pub(crate) fn write(&self, writer: &mut Writer) {
        self.display_frame.write(writer);
        self.cutout.write(writer);
        writer.i32(1).i32(0); // no rounded corners
        self.rounded_corner_frame.write(writer);
        // No privacy indicator bounds, for the four rotations.
        writer.i32(1).i32(4).i32(0).i32(0).i32(0).i32(0).i32(0);
        writer.i32(1);
        self.shape.write(writer);
        writer.i32(0); // sources
    }
}

impl InputChannel {
    /// The socket goes with the parcel as its file.
    pub(crate) fn write(&self, writer: &mut Writer, offsets: &mut Vec<u64>) {
        // Present, then the native object.
        writer.i32(1).i32(1);
        let start = writer.bytes.len();
        writer.i32(0);
        writer.string(&self.name);
        // A non-null `ParcelFileDescriptor` without a comm channel.
        writer.i32(1).i32(0);
        offsets.push(writer.bytes.len() as u64);
        writer.i32(TYPE_FD as i32).i32(0).i64(0).i64(1);
        push_binder(writer, offsets, self.token);
        let size = (writer.bytes.len() - start) as i32;
        writer.bytes[start..start + 4].copy_from_slice(&size.to_le_bytes());
    }
}

impl ClientWindowFrames {
    pub(crate) fn write(&self, writer: &mut Writer) {
        self.frame.write(writer);
        self.display_frame.write(writer);
        self.parent_frame.write(writer);
        writer.i32(i32::from(self.attached_frame.is_some()));
        if let Some(frame) = self.attached_frame {
            frame.write(writer);
        }
        writer.i32(0).f32(self.compat_scale);
    }
}

impl SurfaceControl {
    pub(crate) fn write(&self, writer: &mut Writer, offsets: &mut Vec<u64>) {
        let (width, height) = (self.width as i32, self.height as i32);
        writer
            .string8(Some(&self.name))
            .i32(width)
            .i32(height)
            .i32(1);
        push_binder(writer, offsets, self.client);
        push_binder(writer, offsets, self.layer);
        writer
            .i32(self.layer_id)
            .string(&format!("{}#{}", self.name, self.layer_id))
            .i32(self.transform_hint as i32)
            .i32(width)
            .i32(height)
            .i32(self.format);
    }
}

/// Merged transaction ids a post-draw transaction may name.
const MAX_MERGED: u32 = 64;

/// The `SurfaceControl.Transaction` of `finishDrawing`, as Java writes it
/// (absent or present) and native `Transaction::writeToParcel` lays it out.
/// r1 merges it into the window's draw; this recorte accepts only one that
/// changes nothing: no display, layer, callback, focus, report-listener or
/// uncache entry. The reference's first draw sends such a transaction, which
/// only names the app's transactions it merged. Returns how many it names.
pub(crate) fn post_draw_transaction(r: &mut Reader<'_>) -> io::Result<u32> {
    if r.i32()? != 1 {
        return Err(bad());
    }
    if r.i32()? == 0 {
        return Ok(0);
    }
    let _id = r.i64()?;
    let _nest = r.i32()?;
    for _ in 0..3 {
        // Animation, early wakeup start and end.
        r.strict_bool()?;
    }
    let _desired_present_time = r.i64()?;
    let _auto_timestamp = r.strict_bool()?;
    // FrameTimelineInfo, a sized parcelable.
    let size = usize::try_from(r.i32()?).map_err(|_| bad())?;
    r.take(size.checked_sub(4).ok_or_else(bad)?)?;
    let _apply_token = r.binder()?;
    for _ in 0..3 {
        // Display states, listener callbacks and layer states.
        if r.i32()? != 0 {
            return Err(unsupported());
        }
    }
    // Focus requests (a parcelable vector, null or empty) and the
    // window-infos-reported listeners.
    if !matches!(r.i32()?, 0 | -1) || r.i32()? != 0 {
        return Err(unsupported());
    }
    // Buffers to uncache.
    if r.i32()? != 0 {
        return Err(unsupported());
    }
    let merged = u32::try_from(r.i32()?).map_err(|_| bad())?;
    if merged > MAX_MERGED {
        return Err(bad());
    }
    for _ in 0..merged {
        r.i64()?;
    }
    Ok(merged)
}

impl BackCallback {
    /// The nullable parcelable of `setOnBackInvokedCallbackInfo`.
    pub(crate) fn read(r: &mut Reader<'_>) -> io::Result<Option<Self>> {
        match r.i32()? {
            0 => Ok(None),
            1 => Ok(Some(Self {
                callback: r.binder()?,
                priority: r.i32()?,
                animation: r.strict_bool()?,
            })),
            _ => Err(bad()),
        }
    }
}

/// The `addToDisplayAsUser` reply: result, channel, insets, no active
/// controls, optional attached frame and the size compat scale.
pub(crate) fn add_to_display_reply(
    result: i32,
    channel: &InputChannel,
    insets: &InsetsState,
    attached: Option<Rect>,
    size_compat_scale: f32,
) -> (Vec<u8>, Vec<u64>) {
    let mut writer = Writer::default();
    let mut offsets = Vec::new();
    writer.i32(0).i32(result);
    channel.write(&mut writer, &mut offsets);
    writer.i32(1);
    insets.write(&mut writer);
    writer.i32(1).i32(-1); // no controls
    writer.i32(1);
    // WMS uses an invalid Rect for a missing out parameter.
    attached
        .unwrap_or(Rect {
            left: 0,
            top: 0,
            right: -1,
            bottom: -1,
        })
        .write(&mut writer);
    writer.i32(1).f32(size_compat_scale);
    (writer.bytes, offsets)
}

impl Relayout<'_> {
    pub(crate) fn write(&self) -> (Vec<u8>, Vec<u64>) {
        let mut writer = Writer::default();
        let mut offsets = Vec::new();
        writer.i32(0).i32(self.result).i32(1);
        self.frames.write(&mut writer);
        for configuration in self.configurations {
            configuration.write(&mut writer);
        }
        if let Some(surface) = self.surface {
            surface.write(&mut writer, &mut offsets);
        } else {
            // r1 SurfaceControl with no native object. No Binder grants.
            writer.string8(None).i32(0).i32(0).i32(0);
        }
        self.insets.write(&mut writer);
        writer.i32(-1); // no controls
        writer.i32(self.sync_seq_id);
        writer.i32(1);
        self.window.write(&mut writer);
        (writer.bytes, offsets)
    }
}
