//! Decode bounded requests and encode display replies without granting resources.
use crate::core::constants::android::interfaces::COMPOSER_LISTENER;
use super::*;

pub(super) fn display_query(node: u64, code: u32, pid: u32) -> bool {
    pid != 0
        && node == ROOT
        && matches!(
            code,
            GET_PHYSICAL_DISPLAY_IDS
                | GET_STATIC_DISPLAY_INFO
                | GET_DYNAMIC_DISPLAY_INFO_FROM_ID
                | GET_COMPOSITION_PREFERENCE
        )
}

// Android 15 r1 android.gui parcelables, matching display_device.cpp.
// One internal, non-secure display. No HDR, wide gamut or panel timings.
// Android 15 r1 ITransactionCompletedListener.cpp, Layer::setTransactionCompletedListeners
// (willPresent=false). These are CallbackHandle defaults for a transaction
// without a buffer, latch, release or present fence. The pinned libgui
// serializes both frame numbers (frametimestamps_previousrelease).
pub(super) fn unlatched_stats(group: &scene_wire::Completion, commit: bool) -> Parcel {
    let period = super::super::vsync::Refresh::DEFAULT.period();
    let mut w = Writer::default();
    let mut offsets = Vec::new();
    w.interface(COMPOSER_LISTENER);
    w.i32(1) // SafeInterface ListenerStats present
        .i32(1)
        .i32(1) // one TransactionStats
        .i32(1)
        .i32(1)
        .i64(group.callback)
        .i32(i32::from(commit)) // one ON_COMPLETE or ON_COMMIT
        .i64(-1)
        .i32(0) // no latch or present fence
        .i32(group.surfaces.len() as i32);
    for id in &group.surfaces {
        w.i32(1);
        push_binder(&mut w, &mut offsets, id.binder());
        w.i32(0)
            .i64(-1) // no acquire fence or time
            .i32(0)
            .i32(0)
            .i32(0) // no release fence, transform hint or acquired buffers
            .i32(1)
            .i64(0)
            .i64(0)
            .i32(0) // frame history, no GPU fence
            .i64(0)
            .i64(period)
            .i64(period) // CompositorTiming defaults
            .i64(0)
            .i64(0)
            .i32(0) // refresh, dequeue, jank count
            .i32(1)
            .i64(0)
            .i64(0); // ReleaseCallbackId::INVALID_ID
    }
    Parcel::new(w.bytes, offsets)
}

pub(super) fn write_display_query(reply: &mut Writer, code: u32, config: DisplayConfiguration) {
    let dpi = config.density_dpi as f32;
    let hz = config.refresh.hz().to_bits() as i32;
    reply.parcelable(|info| match code {
        GET_STATIC_DISPLAY_INFO => {
            info.i32(0)
                .i32((dpi / 160.0).to_bits() as i32)
                .i32(0)
                .i32(0)
                .i32(0);
        }
        GET_DYNAMIC_DISPLAY_INFO_FROM_ID => {
            info.i32(1).parcelable(|mode| {
                mode.i32(0).parcelable(|size| {
                    size.i32(config.width as i32).i32(config.height as i32);
                });
                mode.i32(dpi.to_bits() as i32)
                    .i32(dpi.to_bits() as i32)
                    .i32(0)
                    .i32(hz)
                    .i32(hz)
                    .i64(0)
                    .i64(0)
                    .i64(0)
                    .i32(0);
            });
            info.i32(0).i32(hz).i32(1).i32(0).i32(0);
            info.parcelable(|hdr| {
                let unknown = (-1.0f32).to_bits() as i32;
                hdr.i32(0).i32(unknown).i32(unknown).i32(unknown);
            });
            info.i32(0).i32(0).i32(-1);
        }
        GET_COMPOSITION_PREFERENCE => {
            const SRGB: i32 = 0x0881_0000;
            const RGBA_8888: i32 = 1;
            info.i32(SRGB).i32(RGBA_8888).i32(SRGB).i32(RGBA_8888);
        }
        _ => unreachable!(),
    });
}

pub(super) fn surface_client_call(call: &Call<'_>, windows: &WindowAuthority<'_>) -> bool {
    call.pid != 0
        && ((call.node == ROOT
            && matches!(call.code, CREATE_CONNECTION | GET_MAX_ACQUIRED_BUFFER_COUNT))
            || ((matches!(call.code, PING | INTERFACE)
                // Only an application anchors layers below its own window.
                || (call.code == CREATE_SURFACE && call.uid >= FIRST_APPLICATION_UID))
                && windows.owns(call.node, call.pid, call.uid)))
}

pub(super) fn read_boost(request: &mut Reader<'_>, objects: &[u64]) -> Result<i32, i32> {
    let boost = request.i32().map_err(|_| EX_BAD_PARCELABLE)?;
    if !objects.is_empty() || !request.is_empty() {
        return Err(EX_BAD_PARCELABLE);
    }
    Ok(boost)
}

pub(super) fn scene_exception(error: scene::Error) -> i32 {
    match error {
        scene::Error::Missing => EX_SERVICE_SPECIFIC,
        scene::Error::Owner => EX_SECURITY,
        scene::Error::Unsupported => EX_UNSUPPORTED_OPERATION,
        scene::Error::Invalid => EX_BAD_PARCELABLE,
        scene::Error::Capacity => EX_ILLEGAL_STATE,
    }
}

pub(super) fn read_creation(request: &mut Reader<'_>) -> io::Result<scene::Creation> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let name = request.string()?;
    let flags = request.i32()? as u32;
    let parent = request
        .nullable_local_binder()?
        .map(|node| scene::LayerId::from_binder(node).ok_or_else(invalid))
        .transpose()?;
    // LayerMetadata is a C++ parcelable. Its payload is the map as written
    // by gui::LayerMetadata, preceded by the AIDL non-null marker.
    if request.i32()? != 1 || name.len() > 1024 {
        return Err(invalid());
    }
    let entries = request.list(|reader| {
        let key = reader.i32()? as u32;
        let len = usize::try_from(reader.i32()?).map_err(|_| invalid())?;
        Ok((key, reader.take(len)?.to_vec()))
    })?;
    let count = entries.len();
    let metadata: BTreeMap<_, _> = entries.into_iter().collect();
    if !request.is_empty() || metadata.len() != count {
        return Err(invalid());
    }
    Ok(scene::Creation {
        name,
        flags,
        parent,
        metadata,
    })
}

pub(super) fn encode_update(
    display: Option<DisplayConfiguration>,
    windows: &[scene::InputWindow],
    id: i64,
    timestamp: i64,
) -> Parcel {
    let mut offsets = Vec::new();
    let mut payload = Writer::default();
    payload.interface(LISTENER).i32(1);
    // Container and no-fill layers have no input window unless one is supplied.
    payload.i32(windows.len() as i32);
    for window in windows {
        scene_wire::write_window(&mut payload, &mut offsets, window);
    }
    payload.i32(i32::from(display.is_some()));
    if let Some(display) = display {
        payload
            .i32(0)
            .i32(display.width as i32)
            .i32(display.height as i32);
        for value in [1.0_f32, 0.0, 0.0, 0.0, 1.0, 0.0] {
            payload.i32(value.to_bits() as i32);
        }
    }
    // This wire field correlates acknowledgement of logical updates. The
    // headless implementation does not issue presentation or vsync events.
    payload.i64(id).i64(timestamp);
    Parcel::new(payload.bytes, offsets)
}
