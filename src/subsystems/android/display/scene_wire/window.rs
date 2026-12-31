//! Window endpoints, input authority and the matching listener projection.
use super::*;
use crate::core::constants::android::identity::SYSTEM_UID;
use crate::core::constants::android::probe as probe_ids;

pub(super) fn input_sink(
    r: &mut Reader<'_>,
    screen: super::super::DisplayConfiguration,
    headless: bool,
) -> io::Result<InputSink> {
    if r.i32()? != 1 {
        return Err(unsupported());
    }
    let channel = r.nullable_handle()?;
    let timeout = r.i64()?;
    r.i32()?; // id assigned by the compositor
    let name = r.string()?;
    let flags = r.i32()?;
    let kind = r.i32()?;
    r.take(24)?; // frame and content size derived from the scene
    let inset = r.i32()?;
    let scale = float(r)?;
    r.take(28)?; // alpha and transform are recomputed by SurfaceFlinger
    let occlusion = r.i32()?;
    let pid = r.i32()? as u32;
    let uid = r.i32()?;
    let package = r.string()?;
    let config = r.i32()?;
    let display = r.i32()?;
    let extent = super::super::scene::app_extent(screen, scale);
    let panel = kind == 1002
        && uid == probe_ids::APP_UID as i32
        && package == probe_ids::INPUT
        && flags as u32 == 0x41800208
        && config & !PAUSE_DISPATCHING == 4
        && matches!(occlusion, 0 | 1);
    let managed_popup = kind == 1002
        && uid == probe_ids::APP_UID as i32
        && flags as u32 == MANAGED_MODAL_FLAGS
        && config & !PAUSE_DISPATCHING == WATCH_OUTSIDE_TOUCH
        && matches!(occlusion, 0 | 1)
        && extent.is_some_and(|[w, h]| (0..=w.min(h) / 2).contains(&inset))
        && crate::android::admission::AdmittedApp::visual_package(&package);
    let home_application =
        kind == 2 && home_window(uid as u32, &package, flags) && occlusion == 0 && config == 0;
    let historical_window = headless
        && historical_probe_window(uid as u32, &package, flags)
        && inset == 0
        && scale == 1.
        && name.ends_with(" dev.aether.activityprobe/dev.aether.activityprobe.ProbeActivity");
    let historical_probe = historical_window && kind == 1 && config == 0 && occlusion == 1;
    if let Some(channel) = channel {
        if name.is_empty()
            || name.len() > 512
            || !panel
                && !managed_popup
                && !historical_probe
                && !(home_window(uid as u32, &package, flags) && occlusion == 0)
                && !(uid == probe_ids::APP_UID as i32
                    && visual_flags(flags)
                    && matches!(occlusion, 0 | 1)
                    && crate::android::admission::AdmittedApp::visual_package(&package))
            || (!panel && !managed_popup && !home_application && kind != 1)
            || timeout != 5_000_000_000
            || (!managed_popup && inset != 0)
            || extent.is_none()
            || pid == 0
            || (!panel && !managed_popup && config & !PAUSE_DISPATCHING != 0)
            || display != 0
        {
            eprintln!(
                "surfaceflinger: unsupported input channel uid={uid} pid={pid} kind={kind} flags={flags:#x} timeout={timeout} inset={inset} scale={scale} occlusion={occlusion} config={config:#x} display={display}"
            );
            return Err(unsupported());
        }
        // Keep the outer Reader: the application token is in the same object table.
        let start = r.position();
        let size = r.i32()?;
        let app = r.handle()?;
        let application = r.string()?;
        if application.is_empty()
            || application.len() > 512
            || r.i64()? != 5000
            || r.position() - start != size as u64
        {
            return Err(invalid());
        }
        let [width, height] = extent.ok_or_else(unsupported)?;
        let mut region = Reader::new(blob(r)?);
        let bounds = [
            region.i32()?,
            region.i32()?,
            region.i32()?,
            region.i32()?,
            region.i32()?,
        ];
        let valid_region = if historical_probe {
            bounds == [1, 0, 0, width, height]
        } else if managed_popup {
            let [count, left, top, right, bottom] = bounds;
            count == 1
                && (-width..=width).contains(&left)
                && (-height..=height).contains(&top)
                && (-width..=width).contains(&right)
                && (-height..=height).contains(&bottom)
                && (1..=width).contains(&(right - left))
                && (1..=height).contains(&(bottom - top))
        } else if panel {
            // A selection handle can request an inset or empty local region.
            // It never expands the primary window's input grant.
            let [count, left, top, right, bottom] = bounds;
            count == 1
                && (0..=width).contains(&right)
                && (0..=height).contains(&bottom)
                && (0..=right).contains(&left)
                && (0..=bottom).contains(&top)
        } else {
            bounds == [1, 0, 0, width, height]
                || (uid == probe_ids::APP_UID as i32
                    && matches!(bounds, [1, 0, 0, right, bottom]
                        if (240..=width).contains(&right) && (240..=height).contains(&bottom)))
        };
        if !valid_region {
            eprintln!("surfaceflinger: invalid local region {bounds:?} panel={panel}");
            return Err(unsupported());
        }
        if !region.is_empty() {
            return Err(invalid());
        }
        empty(r)?;
        let crop = surface(r)?;
        let token = r.handle()?;
        no_binder(r)?;
        empty(r)?;
        if [channel, app, token].contains(&0) || channel == app || channel == token || app == token
        {
            return Err(invalid());
        }
        return Ok(InputSink {
            uid: uid as u32,
            name,
            pid,
            config,
            scale,
            endpoint: Endpoint::Channel(Channel {
                flags,
                extent: if managed_popup {
                    [0; 2]
                } else {
                    [bounds[3], bounds[4]]
                },
                panel: panel || managed_popup,
                dialog: None,
                home_application,
                managed_popup: managed_popup.then_some(ManagedPopup {
                    inset,
                    region: [bounds[1], bounds[2], bounds[3], bounds[4]],
                }),
                occlusion,
                package,
                handles: [channel, app, token],
                application,
                crop,
            }),
        });
    }
    // WindowState type APPLICATION without an input channel. The app token
    // is a lifetime reference only. It cannot receive focus or touch events.
    const PREVENT_SPLITTING: i32 = 16;
    let passive_modal = flags as u32 == MANAGED_MODAL_FLAGS
        && extent.is_some_and(|[w, h]| (0..=w.min(h) / 2).contains(&inset))
        && crate::android::admission::AdmittedApp::visual_package(&package);
    let passive_config = SINK_CONFIG | NOT_TOUCHABLE | PREVENT_SPLITTING;
    let passive_home = config == (passive_config | PAUSE_DISPATCHING)
        && home_window(uid as u32, &package, flags)
        && inset == 0
        && occlusion == 1;
    let passive_historical = historical_window && config == passive_config && occlusion == 0;
    let passive_app = config == passive_config
        && uid == probe_ids::APP_UID as i32
        && (passive_modal
            || (inset == 0
                && ((package == probe_ids::INPUT && flags == 0x41800208)
                    || (package == probe_ids::ACTIVITY && flags == 0)
                    || (visual_flags(flags)
                        && crate::android::admission::AdmittedApp::visual_package(&package)))));
    if kind == 2
        && pid != 0
        && (passive_home || passive_app || passive_historical)
        && !name.is_empty()
        && name.len() <= 512
        && timeout == 0
        && scale == 1.
        && matches!(occlusion, 0 | 1)
        && display == 0
    {
        let start = r.position();
        let size = r.i32()?;
        let token = r.handle()?;
        let application = r.string()?;
        if token == 0
            || application.is_empty()
            || application.len() > 512
            || r.i64()? != 5000
            || r.position() - start != size as u64
        {
            return Err(invalid());
        }
        let region = blob(r)?;
        if region.len() != 20 || region[0] != 1 || region[1..].iter().any(|&b| b != 0) {
            return Err(unsupported());
        }
        empty(r)?;
        no_binder(r)?;
        let window = r.nullable_handle()?;
        if window.is_some() != (flags != 0) || window == Some(token) || window == Some(0) {
            return Err(invalid());
        }
        no_binder(r)?;
        empty(r)?;
        return Ok(InputSink {
            uid: uid as u32,
            name,
            pid,
            config,
            scale,
            endpoint: Endpoint::Passive {
                package,
                flags,
                handles: [token, window.unwrap_or_default()],
                application,
                occlusion,
                modal_inset: passive_modal.then_some(inset),
            },
        });
    }
    if name.is_empty()
        || name.len() > 512
        || flags != 0
        || kind != INPUT_CONSUMER
        || timeout != 0
        || inset != 0
        || !scale.is_finite()
        || scale < 0.0
        || occlusion != 0
        || uid != SYSTEM_UID as i32
        || pid == 0
        || package != "<null>"
        || display != 0
        || config & !NOT_TOUCHABLE != SINK_CONFIG
    {
        eprintln!(
            "surfaceflinger: unsupported sink type={kind} flags={flags} config={config} pid={pid} uid={uid} display={display} occlusion={occlusion} scale={scale}"
        );
        return Err(unsupported());
    }
    // InputApplicationInfo is an inline size-prefixed AIDL value.
    let mut app = Reader::new(blob_with_size(r)?);
    no_binder(&mut app)?;
    if !app.string()?.is_empty() || app.i64()? != 0 || !app.is_empty() {
        return Err(unsupported());
    }
    let region = blob(r)?;
    if region.len() != 20 || region[0] != 1 || region[1..].iter().any(|&b| b != 0) || r.i32()? != 1
    {
        return Err(unsupported());
    }
    for _ in 0..3 {
        no_binder(r)?;
    }
    empty(r)?;
    Ok(InputSink {
        uid: uid as u32,
        endpoint: Endpoint::Consumer,
        name,
        pid,
        config,
        scale,
    })
}

#[cfg(test)]
pub(super) fn null_binder(w: &mut Writer) {
    // Focus and window reports share the Binder writer's null object layout.
    w.null_binder();
}

pub(in super::super) fn write_window(w: &mut Writer, offsets: &mut Vec<u64>, window: &InputWindow) {
    let sink = &window.sink;
    w.i32(1);
    let channel = sink.endpoint.channel();
    let managed = channel.and_then(|c| c.managed_popup.map(|popup| (c, popup)));
    let passive = matches!(sink.endpoint, Endpoint::Passive { .. });
    if let Some(c) = channel {
        w.handle(offsets, c.handles[0]);
    } else {
        w.null_binder();
    }
    w.i64(if channel.is_some() { 5_000_000_000 } else { 0 })
        .i32(window.layer.sequence())
        .string(&sink.name)
        .i32(match &sink.endpoint {
            Endpoint::Channel(channel) => channel.flags,
            Endpoint::Passive { flags, .. } => *flags,
            Endpoint::Consumer => 0,
        })
        .i32(if managed.is_some() {
            1002
        } else if channel.is_some_and(|c| c.dialog.is_some() || c.home_application) {
            2
        } else if channel.is_some_and(|c| c.panel) {
            1002
        } else if passive {
            2
        } else if channel.is_some() {
            1
        } else {
            INPUT_CONSUMER
        });
    let mut translation = [0.; 2];
    let mut input_inverse = window.inverse_scale;
    if let Some((c, popup)) = managed {
        // The attached modal's buffer dimensions are committed by the
        // presenter, and the scene resolves the content frame and input origin.
        for edge in c.managed_frame(c.extent).unwrap_or([0; 4]) {
            w.i32(edge);
        }
        w.i32(c.extent[0]).i32(c.extent[1]).i32(popup.inset);
        if let Some(pose) = c.dialog.and_then(|dialog| dialog.managed_pose) {
            input_inverse = 1. / pose.scale;
            translation = pose
                .content_origin(popup.inset)
                .map(|edge| -edge * input_inverse);
        }
    } else {
        // The established primary/selection contract: inherited bounds and
        // identity translation for the unbuffered projection.
        let inset = match &sink.endpoint {
            Endpoint::Passive { modal_inset, .. } => modal_inset.unwrap_or(0),
            _ => 0,
        };
        w.i64(0).i64(0).i32(-1).i32(-1).i32(inset);
    }
    for value in [
        sink.scale,
        window.alpha,
        input_inverse,
        0.,
        translation[0],
        0.,
        input_inverse,
        translation[1],
    ] {
        w.i32(value.to_bits() as i32);
    }
    // WindowState uses USE_OPACITY while animating. Never weaken the
    // requested occlusion policy by dropping it during serialization.
    w.i32(match &sink.endpoint {
        Endpoint::Passive { occlusion, .. } => *occlusion,
        Endpoint::Channel(channel) => channel.occlusion,
        _ => 0,
    })
    .i32(sink.pid as i32)
    .i32(sink.uid as i32)
    .string(if let Endpoint::Passive { package, .. } = &sink.endpoint {
        package
    } else if let Some(channel) = channel {
        &channel.package
    } else {
        "<null>"
    })
    .i32(
        sink.config
            | if window.hidden || managed.is_some_and(|(c, _)| c.extent == [0; 2]) {
                NOT_VISIBLE
            } else {
                0
            },
    )
    .i32(0);
    let app = match &sink.endpoint {
        Endpoint::Consumer => None,
        Endpoint::Passive {
            handles,
            application,
            ..
        } => Some((handles[0], application)),
        Endpoint::Channel(c) => Some((c.handles[1], &c.application)),
    };
    if let Some((token, application)) = app {
        let start = w.bytes.len();
        w.i32(0);
        w.handle(offsets, token);
        w.string(application).i64(5000);
        let length = (w.bytes.len() - start) as i32;
        w.bytes[start..start + 4].copy_from_slice(&length.to_le_bytes());
    } else {
        w.i32(48);
        w.null_binder();
        w.string("").i64(0);
    }
    w.i32(20).i32(1);
    for edge in window.region {
        w.i32(edge);
    }
    w.i32(i32::from(matches!(sink.endpoint, Endpoint::Consumer)));
    w.null_binder(); // RequestedLayerState clears the resolved crop reference.
    if let Some(c) = channel {
        w.handle(offsets, c.handles[2]);
    } else if let Endpoint::Passive { handles, .. } = &sink.endpoint
        && handles[1] != 0
    {
        w.handle(offsets, handles[1]);
    } else {
        w.null_binder();
    }
    w.null_binder();
    w.i32(i32::from(window.can_occlude));
}

// The signed application window can acquire and release KEEP_SCREEN_ON.
// This bit changes neither focus nor input permissions. Preserve all flags
// when serializing the scene back to the input listener.
pub(super) fn visual_flags(flags: i32) -> bool {
    const KEEP_SCREEN_ON: u32 = 0x80;
    (flags as u32 & !KEEP_SCREEN_ON) == 0x81810120
}
