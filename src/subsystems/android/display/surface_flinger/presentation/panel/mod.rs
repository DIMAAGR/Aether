//! One selection panel or one local modal surface on the private presenter.
//! Never advance an Android buffer on a geometry-only receipt.
mod overlays;
mod visibility;

use super::*;

pub(super) const TAG: i64 = 1 << 62;
const MODAL_BIT: i64 = 1 << 61;
pub(super) type Geometry = (scene::LayerId, [f32; 4]);
/// Windows drawn over the base and its modal: two selection handles, their
/// toolbar and one more, or dialogs opened over another dialog. The wire
/// names each slot from one, and the scale of a slot carries one plus the
/// amount by which it darkens what is below.
pub(super) const SLOTS: usize = 6;
const SLOT_SHIFT: u32 = 56;

/// Body consumed by window::packet::panel after the separate marker and
/// rights. A short write must finish before the caller records a flight.
/// The last word of a modal body is reserved and stays zero.
fn write_panel(
    endpoint: &mut UnixStream,
    producer: u32,
    wire: i64,
    dims: [i32; 2],
    geometry: Option<Geometry>,
    modal: Option<(u32, f32)>,
) -> io::Result<()> {
    let mut bytes = [0; 48];
    bytes[..4].copy_from_slice(&producer.to_le_bytes());
    bytes[4..12].copy_from_slice(&wire.to_le_bytes());
    for (value, field) in dims.into_iter().zip(bytes[12..20].chunks_exact_mut(4)) {
        field.copy_from_slice(&value.to_le_bytes());
    }
    let pose = geometry.map_or([0.; 4], |g| g.1);
    for (value, field) in pose.into_iter().zip(bytes[20..36].chunks_exact_mut(4)) {
        field.copy_from_slice(&value.to_le_bytes());
    }
    if let Some((base_frame, dim)) = modal {
        bytes[36..40].copy_from_slice(&base_frame.to_le_bytes());
        bytes[40..44].copy_from_slice(&dim.to_le_bytes());
        endpoint.write_all(&bytes)
    } else {
        endpoint.write_all(&bytes[..36])
    }
}

pub(super) struct Overlay {
    pub geometry: Option<Geometry>,
    pub bounds: [i32; 2],
    pub modal: Option<(scene::LayerId, f32)>,
    pub managed_pose: bool,
}

#[derive(Default)]
pub(in crate::subsystems::android::display::surface_flinger) struct Panel {
    serial: i64,
    active: Option<Geometry>,
    flight: Option<(i64, Option<scene::LayerId>)>,
    // The base supplying the actual composition, until its removal receipt.
    modal_base: Option<scene::LayerId>,
    displayed: Option<Geometry>,
    overlays: [Option<Geometry>; SLOTS],
    /// Withdrawn from its slot, still drawn until the receipt.
    leaving: Option<scene::LayerId>,
    /// The overlays that a receipt confirmed on screen.
    revealed: std::collections::BTreeSet<scene::LayerId>,
    /// The last turn went to an overlay. A waiting base frame goes next.
    yielded: bool,
}

#[test]
fn modal_receipts_require_the_exact_family_and_sequence_once() {
    let wire = TAG | MODAL_BIT | 3;
    let mut panel = Panel {
        flight: Some((wire, None)),
        ..Default::default()
    };
    for wrong in [TAG | 3, wire - 1, wire + 1] {
        assert!(panel.take_receipt(wrong).is_err());
        assert!(panel.busy());
    }
    assert_eq!(panel.take_receipt(wire).unwrap(), None);
    assert!(!panel.busy());
    assert!(panel.take_receipt(wire).is_err());
}

#[test]
fn modal_input_waits_for_opening_and_removal_but_not_repaints() {
    let id = scene::LayerId::from_binder((1 << 32) + 2).unwrap();
    let base = scene::LayerId::from_binder((1 << 32) + 1).unwrap();
    let wire = TAG | MODAL_BIT | 1;
    let mut p = Panel {
        active: Some((id, [0., 0., 1., 1.])),
        modal_base: Some(base),
        flight: Some((wire, Some(id))),
        ..Default::default()
    };
    assert!(!p.accepts_input(Some(id)));
    assert!(!p.accepts_input(None));
    assert!(p.holds_dialog(id));
    p.take_receipt(wire).unwrap();
    assert!(p.accepts_input(Some(id)));
    p.flight = Some((wire + 1, Some(id)));
    assert!(p.accepts_input(Some(id)));
    p.take_receipt(wire + 1).unwrap();
    p.active = Some((id, [0., 0., 1., 0.8]));
    p.flight = Some((wire + 2, None));
    p.take_receipt(wire + 2).unwrap();
    assert!(p.holds_dialog(id));
    assert!(p.accepts_input(Some(id)));
    p.flight = Some((wire + 3, None));
    p.active = None;
    assert!(!p.accepts_input(None));
    assert!(p.holds_dialog(id));
    assert!(p.uses_base(base));
    p.take_receipt(wire + 3).unwrap();
    assert!(!p.holds_dialog(id));
    assert!(!p.uses_base(base));
    assert!(p.accepts_input(None));
    assert!(!p.accepts_input(Some(id)));
}

#[test]
fn managed_pose_updates_without_returning_a_buffer_or_authorizing_early_input() {
    use super::tests::{UID, frame};
    let base = scene::LayerId::from_binder((1 << 32) + 2).unwrap();
    let dialog = scene::LayerId::from_binder((1 << 32) + 4).unwrap();
    let producer = 84u32;
    let buffer = (u64::from(producer) << 32) | 1;
    let mut main = Queue::new(&frame(buffer, 37), false, UID);
    main.previous = Some((buffer, 37));
    main.serial = 37;
    let mut popup = Queue::new(&frame(buffer + 1, 5), false, UID);
    popup.previous = Some((buffer + 1, 5));
    let mut queues = BTreeMap::from([(base, main), (dialog, popup)]);
    let old = (dialog, [535.65, 104., 0.93, 0.28]);
    let new = (dialog, [518., 104., 1., 1.]);
    let mut panel = Panel {
        serial: 1,
        active: Some(old),
        modal_base: Some(base),
        displayed: Some(old),
        ..Default::default()
    };
    assert!(panel.accepts_managed_pose(old));
    assert!(!panel.accepts_managed_pose(new));
    let (mut endpoint, mut peer) = UnixStream::pair().unwrap();
    let overlay = |managed_pose| Overlay {
        geometry: Some(new),
        bounds: [557, 336],
        modal: Some((base, 0.)),
        managed_pose,
    };
    assert!(
        !panel
            .update(
                overlay(false),
                producer,
                &mut queues,
                &mut endpoint,
                |_, _, _| panic!("unexpected callback"),
                true
            )
            .unwrap()
    );
    assert!(
        panel
            .update(
                overlay(true),
                producer,
                &mut queues,
                &mut endpoint,
                |_, _, _| panic!("unexpected callback"),
                true
            )
            .unwrap()
    );
    let mut packet = [0; 49];
    peer.read_exact(&mut packet).unwrap();
    assert_eq!(packet[0], 2);
    assert_eq!(
        u32::from_le_bytes(packet[1..5].try_into().unwrap()),
        producer
    );
    assert_eq!(
        i64::from_le_bytes(packet[5..13].try_into().unwrap()),
        TAG | MODAL_BIT | 2
    );
    assert_eq!(&packet[13..21], &[0; 8]);
    assert_eq!(f32::from_le_bytes(packet[21..25].try_into().unwrap()), 518.);
    assert_eq!(u32::from_le_bytes(packet[37..41].try_into().unwrap()), 37);
    assert!(!panel.accepts_managed_pose(new));
    assert!(!panel.accepts_managed_pose(old));
    assert_eq!(panel.take_receipt(TAG | MODAL_BIT | 2).unwrap(), None);
    assert!(panel.accepts_managed_pose(new));
    assert_eq!(queues[&dialog].previous, Some((buffer + 1, 5)));
    assert!(queues[&dialog].frames.is_empty());
}

#[test]
fn retired_modal_and_queued_buffers_drain_before_the_next_base() {
    use super::tests::{UID, frame};

    let base = scene::LayerId::from_binder((1 << 32) + 2).unwrap();
    let dialog = scene::LayerId::from_binder((1 << 32) + 4).unwrap();
    let next = scene::LayerId::from_binder((1 << 32) + 6).unwrap();
    let pid = 84u32;
    let buffer = |n| (u64::from(pid) << 32) | n;
    let file = File::open("/dev/null").unwrap();
    for in_flight in [true, false] {
        let mut base_queue = Queue::new(&frame(buffer(1), 37), true, UID);
        base_queue.previous = Some((buffer(1), 37));
        base_queue.serial = 37;
        base_queue.held = Some(Arc::new(file.try_clone().unwrap()));
        base_queue.withdraw();
        let rgba = |n| Frame {
            format: 1,
            ..frame(buffer(n), n as i64)
        };
        let mut popup = Queue::new(&rgba(5), true, UID);
        popup.previous = Some((buffer(5), 5));
        popup.held = Some(Arc::new(file.try_clone().unwrap()));
        if in_flight {
            popup
                .enqueue_charged(
                    rgba(6),
                    Some(&file),
                    Some(Arc::new(file.try_clone().unwrap())),
                    |_, _| Ok(None),
                )
                .unwrap();
            popup.in_flight = Some(12);
        }
        popup.enqueue(rgba(7), Some(&file)).unwrap();
        let wire = TAG | MODAL_BIT | 6;
        let mut panel = Panel {
            serial: 6,
            active: Some((dialog, [0., 0., 1., 1.])),
            flight: in_flight.then_some((wire, Some(dialog))),
            modal_base: Some(base),
            displayed: Some((dialog, [0., 0., 1., 1.])),
            ..Default::default()
        };
        let mut queues = BTreeMap::from([(base, base_queue), (dialog, popup)]);
        assert!(!panel.idle_for_switch());
        assert!(panel.uses_base(base));
        assert!(!panel.uses_base(next));
        assert!(panel.holds_dialog(dialog));

        // An eviction of the removed layer can release only its cache
        // reference. The queued reader and the previous held credit remain.
        let popup = queues.get_mut(&dialog).unwrap();
        let reader = Arc::downgrade(&popup.frames.back().unwrap().1);
        assert!(!popup.evict(UID + 1, 12, buffer(7)));
        assert!(!popup.evict(UID, 13, buffer(7)));
        assert!(!popup.evict(UID, 12, (u64::from(pid + 1) << 32) | 7));
        assert!(popup.evict(UID, 12, buffer(7)));
        assert!(!popup.evict(UID, 12, buffer(7)));
        assert!(reader.upgrade().is_some());

        let (mut socket, mut peer) = UnixStream::pair().unwrap();
        socket.set_nonblocking(true).unwrap();
        let mut sent = Vec::new();
        let mut drain = |queues: &mut BTreeMap<_, _>, panel: &mut Panel| {
            super::drain_offer(
                base,
                queues,
                panel,
                &mut socket,
                |listener, code, parcel| {
                    sent.push((listener, code, parcel));
                    Ok(())
                },
            )
        };
        if in_flight {
            assert!(matches!(
                drain(&mut queues, &mut panel).unwrap(),
                super::DrainProgress::Waiting
            ));
            peer.write_all(&(wire + 1).to_le_bytes()).unwrap();
            assert!(drain(&mut queues, &mut panel).is_err());
            assert!(panel.busy());
            peer.write_all(&wire.to_le_bytes()).unwrap();
            assert!(matches!(
                drain(&mut queues, &mut panel).unwrap(),
                super::DrainProgress::Confirmed(None)
            ));
            assert_eq!(queues[&dialog].previous, Some((buffer(6), 6)));
        }
        assert!(matches!(
            drain(&mut queues, &mut panel).unwrap(),
            super::DrainProgress::Waiting
        ));
        assert!(panel.holds_dialog(dialog) && panel.uses_base(base));
        assert!(queues[&base].held.is_some());
        assert!(queues[&dialog].held.is_some());
        assert_eq!(queues[&dialog].frames.len(), 1);
        let mut removal = [0u8; 49];
        peer.read_exact(&mut removal).unwrap();
        assert_eq!(removal[0], 2); // no new file or Android buffer
        assert_eq!(u32::from_le_bytes(removal[1..5].try_into().unwrap()), pid);
        assert_eq!(
            i64::from_le_bytes(removal[5..13].try_into().unwrap()),
            wire + 1
        );
        assert_eq!(u32::from_le_bytes(removal[33..37].try_into().unwrap()), 0);
        assert_eq!(u32::from_le_bytes(removal[37..41].try_into().unwrap()), 37);

        peer.write_all(&wire.to_le_bytes()).unwrap();
        assert!(drain(&mut queues, &mut panel).is_err());
        assert!(panel.holds_dialog(dialog));
        peer.write_all(&(wire + 1).to_le_bytes()).unwrap();
        assert!(
            matches!(drain(&mut queues, &mut panel).unwrap(), super::DrainProgress::Confirmed(Some(id)) if id == dialog)
        );
        assert!(panel.idle_for_switch());
        assert!(!panel.holds_dialog(dialog));
        let popup = queues.get_mut(&dialog).unwrap();
        popup.withdraw();
        let mut released = Vec::new();
        popup
            .release_hidden(dialog, |listener, code, parcel| {
                released.push((listener, code, parcel));
                Ok(())
            })
            .unwrap();
        assert_eq!(released[0].1, 2); // last frame seen by Metal
        assert_eq!(released[1].2.bytes, release(&rgba(7)).bytes);
        assert_eq!(released[2].1, 1); // callback without latch
        assert_eq!(released.len(), 3);
        assert!(reader.upgrade().is_none());
        assert!(popup.held.is_none());
        assert!(queues[&base].held.is_some());
        assert!(matches!(
            drain(&mut queues, &mut panel).unwrap(),
            super::DrainProgress::Complete
        ));
        assert!(queues[&base].held.is_none());
        assert!(queues[&base].released);
        assert_eq!(next_serial(37, 1).unwrap(), 38);
        assert_eq!(
            sent.last().unwrap().2.bytes,
            release(&frame(buffer(1), 37)).bytes
        );
    }
}

#[test]
fn overlays_take_one_step_per_receipt_and_leave_only_after_theirs() {
    use super::tests::{UID, frame};
    let id = |n: u64| scene::LayerId::from_binder((1 << 32) + n).unwrap();
    let producer = 84u32;
    let buffer = u64::from(producer) << 32;
    let queue = |n: u64| {
        let mut q = Queue::new(&frame(buffer | n, 5), false, UID);
        q.previous = Some((buffer | n, 5));
        q
    };
    let mut queues = BTreeMap::from([(id(2), queue(2)), (id(3), queue(3))]);
    let old = (id(2), [10., 20., 1., 1.]);
    let moved = (id(2), [-30., 24., 1., 1.]);
    let mut panel = Panel {
        overlays: [None, Some(old), None, None, None, None],
        ..Default::default()
    };
    let (mut endpoint, mut peer) = UnixStream::pair().unwrap();
    let mut step = |panel: &mut Panel, wanted: &[Geometry], idle| {
        panel
            .update_overlays(
                (wanted, [1080, 2400]),
                producer,
                &mut queues,
                &mut endpoint,
                |_, _, _| panic!("unexpected callback"),
                idle,
            )
            .unwrap()
    };
    assert!(!step(&mut panel, &[old], true));
    assert!(step(&mut panel, &[moved], true));
    let mut packet = [0; 37];
    peer.read_exact(&mut packet).unwrap();
    let wire = i64::from_le_bytes(packet[5..13].try_into().unwrap());
    assert_eq!(wire, TAG | (2 << SLOT_SHIFT) | 1);
    assert_eq!(packet[21..25], (-30f32).to_le_bytes());
    assert!(panel.busy());
    assert!(panel.take_receipt(wire).unwrap().is_none());
    // A waiting base frame goes before the next step.
    assert!(!step(&mut panel, &[], false));
    assert!(panel.holds_dialog(id(2)));
    assert!(step(&mut panel, &[], true));
    peer.read_exact(&mut packet).unwrap();
    assert_eq!(packet[13..], [0; 24]);
    assert!(panel.holds_dialog(id(2)));
    let wire = i64::from_le_bytes(packet[5..13].try_into().unwrap());
    let removed = panel
        .confirm(wire, &mut BTreeMap::new(), |_, _, _| Ok(()))
        .unwrap();
    assert_eq!(removed, Some(id(2)));
    assert!(!panel.holds_dialog(id(2)));
}
