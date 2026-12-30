//! Presentation timestamps, callbacks and the corresponding wire offers.
use crate::core::constants::units::NANOS_PER_SECOND;
use crate::core::constants::android::interfaces::COMPOSER_LISTENER;
use super::*;

pub(super) fn now() -> io::Result<i64> {
    let (seconds, nanos) = clock_time(Clock::Monotonic)?;
    Ok(seconds * NANOS_PER_SECOND as i64 + nanos)
}

/// AET-152 interaction timeline on the guest CLOCK_MONOTONIC, the clock of
/// FrameworkProbe and the presenter's calibration line. Audit builds only.
#[cfg(feature = "counter-audit")]
pub(in super::super) fn timing(stage: &str, layer: scene::LayerId, key: (&str, i64), at: Option<i64>) {
    if let Some(ns) = at.or_else(|| now().ok()) {
        eprintln!(
            "surfaceflinger: timing {stage} layer={} {}={} ns={ns}",
            layer.sequence(),
            key.0,
            key.1
        );
    }
}

#[cfg(not(feature = "counter-audit"))]
#[inline(always)]
pub(in super::super) fn timing(_: &str, _: scene::LayerId, _: (&str, i64), _: Option<i64>) {}

// Android 15 r1 ITransactionCompletedListener.cpp. NO_FENCE is represented
// by an absent fence after synchronous completion. The *previous* buffer is
// named here only when it was not already released at the successor's latch.
pub(in super::super) fn stats(
    layer: scene::LayerId,
    frame: &Frame,
    previous: Option<(u64, i64)>,
    release: bool,
    latch: i64,
    commit: bool,
) -> Option<Parcel> {
    let mut ids = frame
        .callbacks
        .iter()
        .filter(|(_, kind)| *kind == i32::from(commit))
        .peekable();
    ids.peek()?;
    let mut w = Writer::default();
    let mut offsets = Vec::new();
    w.interface(COMPOSER_LISTENER);
    w.i32(1).i32(1).i32(1);
    w.counted(ids, |w, &(id, kind)| {
        w.i32(1).i64(id).i32(kind);
    });
    w.i64(latch).i32(0).i32(1).i32(1);
    push_binder(&mut w, &mut offsets, layer.binder());
    let (buffer, number) = previous.unwrap_or_default();
    // The previous number is also sent independently of the release pair.
    let (released_buffer, released_number) = if release && !commit {
        (buffer as i64, number)
    } else {
        (0, 0)
    };
    let period = Refresh::DEFAULT.period();
    w.i32(0)
        .i64(-1)
        .i32(0)
        .i32(0)
        .i32(super::super::super::vsync::max_acquired_buffers(Refresh::DEFAULT))
        .i32(1)
        .i64(frame.number)
        .i64(number)
        .i32(0)
        .i64(0)
        .i64(period)
        .i64(period)
        .i64(latch)
        .i64(0)
        .i32(0)
        .i32(1)
        .i64(released_buffer)
        .i64(released_number);
    Some(Parcel::new(w.bytes, offsets))
}

/// One base image for the interactive presenter, with its explicit extent
/// even for legacy sizes. The receipt names the session serial in the low
/// word. Android callbacks keep the frame number.
fn offer(
    endpoint: &mut UnixStream,
    file: &File,
    producer: u32,
    [w, h]: [i32; 2],
    serial: u32,
) -> io::Result<()> {
    unix_rights::send_marked_file(endpoint.as_fd(), file)?;
    let mut packet = [0; 12];
    packet[..4].copy_from_slice(&producer.to_le_bytes());
    let wire = (1i64 << 61) | (i64::from(w) << 48) | (i64::from(h) << 32) | i64::from(serial);
    packet[4..].copy_from_slice(&wire.to_le_bytes());
    endpoint.write_all(&packet)
}

/// The pixels of a frame, wherever they are. A buffer that only names its
/// picture is never handed on as one.
pub(in super::super) fn readable(frame: &Frame, file: &Arc<File>) -> io::Result<Arc<File>> {
    match &frame.slot {
        Some(slot) => slot.pixels(frame.stride),
        None => Ok(Arc::clone(file)),
    }
}

/// Tells the producers of app layers. One that is gone keeps nobody else from
/// going on.
pub(super) fn answer(
    messages: Vec<super::super::app_layers::Message>,
    mut send: impl FnMut(u32, u32, Parcel) -> io::Result<()>,
) {
    for (listener, code, parcel) in messages {
        if let Err(error) = send(listener, code, parcel) {
            eprintln!("surfaceflinger: app layer callback failed {error}");
        }
    }
}

pub(super) fn show_whole(
    endpoint: &mut UnixStream,
    whole: &Whole,
    producer: u32,
    serial: u32,
    asked: &mut bool,
) -> io::Result<()> {
    #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
    let send = |endpoint: &mut UnixStream, [w, h]: [i32; 2], scene: &[u8]| {
        let wire = (1i64 << 61) | (i64::from(w) << 48) | (i64::from(h) << 32) | i64::from(serial);
        let mut packet = vec![6];
        packet.extend(producer.to_le_bytes());
        packet.extend(wire.to_le_bytes());
        packet.extend(scene);
        endpoint.write_all(&packet)
    };
    match whole {
        Whole::Image(image) => show(endpoint, image, producer, serial),
        // The window prepares while this process mixes, so no frame waits for
        // it. One that cannot never answers, and nothing changes.
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        Whole::Mixed(image) => {
            if !*asked {
                send(endpoint, image.size, &[0; 4])?;
                *asked = true;
            }
            show(endpoint, image, producer, serial)
        }
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        Whole::Scene(size, scene) => send(endpoint, *size, scene),
    }
}

/// Offers a base image from where it is.
pub(super) fn show(endpoint: &mut UnixStream, image: &Image, producer: u32, serial: u32) -> io::Result<()> {
    #[cfg(all(target_os = "macos", feature = "keystore"))]
    if let Some(slot) = &image.slot {
        return offer_iosurface(endpoint, producer, image.size, serial, slot.meta());
    }
    offer(endpoint, &image.file, producer, image.size, serial)
}

#[cfg(all(target_os = "macos", feature = "keystore"))]
fn offer_iosurface(
    endpoint: &mut UnixStream,
    producer: u32,
    [w, h]: [i32; 2],
    serial: u32,
    meta: crate::platforms::iosurface_hub::SlotMeta,
) -> io::Result<()> {
    let mut pkt = [0u8; 37];
    pkt[0] = 5;
    pkt[1..5].copy_from_slice(&producer.to_le_bytes());
    let wire = (1i64 << 61) | (i64::from(w) << 48) | (i64::from(h) << 32) | i64::from(serial);
    pkt[5..13].copy_from_slice(&wire.to_le_bytes());
    pkt[13..21].copy_from_slice(&meta.token.to_le_bytes());
    pkt[21..25].copy_from_slice(&meta.slot.to_le_bytes());
    pkt[25..29].copy_from_slice(&meta.generation.to_le_bytes());
    pkt[29..33].copy_from_slice(&meta.bytes_per_row.to_le_bytes());
    pkt[33..37].copy_from_slice(&meta.opaque.to_le_bytes());
    endpoint.write_all(&pkt)
}

/// The shape of the video on screen for the window of the Mac, or zeros to
/// give back its own. It carries no image and has no receipt.
pub(super) fn shape(endpoint: &mut UnixStream, producer: u32, [w, h]: [i32; 2]) -> io::Result<()> {
    eprintln!("surfaceflinger: picture producer={producer} shape={w}x{h}");
    let mut packet = [4; 13];
    packet[1..5].copy_from_slice(&producer.to_le_bytes());
    let wire = 1i64 << 32 | i64::from(w) << 16 | i64::from(h);
    packet[5..].copy_from_slice(&wire.to_le_bytes());
    endpoint.write_all(&packet)
}
