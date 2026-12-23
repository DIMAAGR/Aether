use super::*;
use crate::android::display::input_message::{Coords, Origin, Pointer};

fn focus(event_id: i32) -> Outgoing {
    Outgoing::Focus {
        event_id,
        has_focus: true,
    }
}

fn finished(seq: u32) -> Vec<u8> {
    let mut bytes = vec![2, 0, 0, 0];
    bytes.extend_from_slice(&seq.to_le_bytes());
    bytes.extend_from_slice(&[1, 0, 0, 0, 0, 0, 0, 0]);
    bytes.extend_from_slice(&7_i64.to_le_bytes());
    bytes
}

fn connected() -> (Connection, PacketStream) {
    let [server, app] = PacketStream::pair().unwrap();
    (Connection::new(server), app)
}

fn read(app: &PacketStream) -> Vec<u8> {
    let mut buffer = [0; MAX_MESSAGE];
    let packet = app.receive(&mut buffer, false).unwrap().unwrap();
    buffer[..packet.count].to_vec()
}

#[test]
fn events_are_numbered_from_one_and_wait_for_their_finished() {
    let (mut connection, app) = connected();
    let start = Instant::now();
    assert_eq!(connection.publish(&focus(5), start).unwrap(), 1);
    assert_eq!(connection.publish(&focus(6), start).unwrap(), 2);
    assert_eq!(read(&app), focus(5).encode(1).unwrap());
    assert_eq!(read(&app), focus(6).encode(2).unwrap());
    assert_eq!(connection.waiting(), 2);
    // The app may answer out of order; each answer takes its own event.
    app.send(&finished(2)).unwrap();
    let later = start + Duration::from_millis(3);
    assert_eq!(
        connection.receive(later).unwrap(),
        Some(Answer::Finished {
            seq: 2,
            handled: true,
            latency: Duration::from_millis(3)
        })
    );
    app.send(&finished(9)).unwrap();
    assert_eq!(
        connection.receive(later).unwrap(),
        Some(Answer::Unknown { seq: 9 }),
        "ignored, as in r1"
    );
    app.send(&finished(1)).unwrap();
    assert!(matches!(
        connection.receive(later).unwrap(),
        Some(Answer::Finished { seq: 1, .. })
    ));
    assert_eq!(connection.waiting(), 0);
}

#[test]
fn the_oldest_waiting_event_decides_the_anr() {
    let (mut connection, app) = connected();
    let start = Instant::now();
    assert!(!connection.unresponsive(start + Duration::from_secs(60)));
    connection.publish(&focus(1), start).unwrap();
    connection
        .publish(&focus(2), start + Duration::from_secs(4))
        .unwrap();
    assert!(!connection.unresponsive(start + DISPATCHING_TIMEOUT));
    assert!(connection.unresponsive(start + Duration::from_millis(5_001)));
    read(&app);
    app.send(&finished(1)).unwrap();
    let now = start + Duration::from_millis(5_001);
    connection.receive(now).unwrap();
    assert_eq!(
        connection.oldest_wait(now),
        Some(Duration::from_millis(1_001))
    );
    assert!(!connection.unresponsive(now));
}

#[test]
fn a_stalled_app_cannot_grow_the_queue() {
    let (mut connection, _app) = connected();
    let now = Instant::now();
    for _ in 0..MAX_WAITING {
        connection.publish(&focus(1), now).unwrap();
    }
    assert_eq!(
        connection.publish(&focus(1), now).unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    assert_eq!(connection.waiting(), MAX_WAITING);
}

#[test]
fn a_closed_or_misbehaving_app_breaks_or_is_refused() {
    let (mut connection, app) = connected();
    let now = Instant::now();
    connection.publish(&focus(1), now).unwrap();
    // An app does not send events to its dispatcher.
    app.send(&focus(3).encode(1).unwrap()).unwrap();
    assert!(connection.receive(now).is_err());
    assert!(!connection.broken());
    drop(app);
    crate::shared::testing::eventually(|| match connection.receive(now) {
        Ok(None) => true,
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => false,
        other => panic!("{:?}", other.map(|_| ())),
    });
    assert!(connection.broken());
    assert_eq!(
        connection.publish(&focus(2), now).unwrap_err().kind(),
        io::ErrorKind::BrokenPipe
    );
}

#[test]
fn a_timeline_reports_the_frame_of_an_event() {
    let (mut connection, app) = connected();
    let mut timeline = vec![6, 0, 0, 0, 0, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0];
    timeline.extend_from_slice(&10_i64.to_le_bytes());
    timeline.extend_from_slice(&20_i64.to_le_bytes());
    app.send(&timeline).unwrap();
    assert_eq!(
        connection.receive(Instant::now()).unwrap(),
        Some(Answer::Timeline {
            event_id: 12,
            gpu_completed_time: 10,
            present_time: 20
        })
    );
}

#[test]
fn compositor_wait_tracks_the_oldest_event_and_withdrawal() -> io::Result<()> {
    let (mut connection, app) = connected();
    let start = Instant::now();
    let later = start + Duration::from_millis(1);
    let first = connection.publish(&focus(1), start)?;
    let second = connection.publish(&focus(2), later)?;
    read(&app);
    read(&app);
    app.send(&finished(second))?;
    assert_eq!(
        connection.monitor(later)?.unwrap().1,
        Some(start + DISPATCHING_TIMEOUT)
    );
    app.send(&finished(first))?;
    assert_eq!(connection.monitor(later)?.unwrap().1, None);
    app.shutdown(std::net::Shutdown::Both)?;
    assert!(connection.monitor(later)?.is_none());
    assert!(connection.monitor(later)?.is_none());
    Ok(())
}

#[test]
fn unknown_response_does_not_extend_the_deadline() -> io::Result<()> {
    let (mut connection, app) = connected();
    let start = Instant::now();
    connection.publish(&focus(1), start)?;
    read(&app);
    app.send(&finished(2))?;
    let late = start + DISPATCHING_TIMEOUT + Duration::from_nanos(1);
    assert!(connection.monitor(late)?.is_some());
    assert!(!connection.responsive);
    Ok(())
}

fn motion(action: i32) -> Outgoing {
    let origin = Origin {
        event_id: 3,
        event_time: 7,
        device_id: -1,
        source: 0x1002,
        display_id: 0,
    };
    let identity = [1., 0., 0., 1., 0., 0.];
    Outgoing::Motion(Motion {
        origin,
        action,
        action_button: 0,
        flags: 0,
        meta_state: 0,
        button_state: 0,
        classification: 0,
        edge_flags: 0,
        down_time: 7,
        transform: identity,
        precision: (1., 1.),
        cursor: (f32::NAN, f32::NAN),
        raw_transform: identity,
        pointers: vec![Pointer {
            id: 0,
            tool_type: 0,
            coords: Coords::default(),
        }],
    })
}

fn action(message: &[u8]) -> i32 {
    i32::from_le_bytes(message[68..72].try_into().unwrap())
}

#[test]
fn an_unresponsive_window_keeps_its_app_and_recovers() -> io::Result<()> {
    let (mut connection, app) = connected();
    connection.publish_local(motion(0))?;
    assert_eq!(action(&read(&app)), 0);
    let late = Instant::now() + DISPATCHING_TIMEOUT + Duration::from_millis(1);
    // The gesture is canceled once, and nothing wakes the compositor again.
    assert_eq!(connection.monitor(late)?.unwrap().1, None);
    assert_eq!(connection.monitor(late)?.unwrap().1, None);
    assert_eq!(action(&read(&app)), 3);
    assert_eq!(connection.waiting(), 2);
    // Neither the rest of that gesture nor a new one reaches the app.
    for action in [2, 1, 0, 2] {
        connection.publish_local(motion(action))?;
    }
    assert_eq!(connection.waiting(), 2);
    app.send(&finished(1))?;
    app.send(&finished(2))?;
    connection.monitor(late)?;
    assert!(connection.monitor(late)?.is_some() && connection.responsive);
    // A gesture that started while the window was blocked stays dropped.
    connection.publish_local(motion(1))?;
    assert_eq!(connection.waiting(), 0);
    connection.publish_local(motion(0))?;
    assert_eq!(action(&read(&app)), 0);
    Ok(())
}

#[test]
fn a_full_queue_drops_moves_and_still_ends_the_gesture() -> io::Result<()> {
    let (mut connection, app) = connected();
    connection.publish_local(motion(0))?;
    for _ in 0..2 * MAX_WAITING {
        connection.publish_local(motion(2))?;
    }
    assert_eq!(connection.waiting(), MAX_WAITING);
    connection.publish_local(motion(1))?;
    assert_eq!(connection.waiting(), MAX_WAITING + 1);
    assert!(connection.active_motion.is_none());
    assert!(!connection.broken());
    // The channel holds fewer than that. The rest leaves, in order, as the
    // app catches up.
    let last = MAX_WAITING as u32 + 1;
    for seq in 1..=last {
        let message = read(&app);
        assert_eq!(u32::from_le_bytes(message[4..8].try_into().unwrap()), seq);
        assert_eq!(
            action(&message),
            if seq == last {
                1
            } else {
                i32::from(seq != 1) * 2
            }
        );
        app.send(&finished(seq))?;
        connection.receive(Instant::now())?;
    }
    assert_eq!(connection.waiting(), 0);
    Ok(())
}
