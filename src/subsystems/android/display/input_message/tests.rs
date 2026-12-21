//! Offsets and sizes from r1 `libs/input/tests/StructLayout_test.cpp`,
//! counted from the body (the header is 8 bytes).
use super::*;

fn origin() -> Origin {
    Origin {
        event_id: 0x0101_0101,
        event_time: 0x0202_0202_0202_0202,
        device_id: 0x0303_0303,
        source: 0x0404_0404,
        display_id: 0x0505_0505,
    }
}

fn at<const N: usize>(message: &[u8], offset: usize) -> [u8; N] {
    field(message, HEADER_SIZE + offset)
}

fn i32_at(message: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(at(message, offset))
}

fn i64_at(message: &[u8], offset: usize) -> i64 {
    i64::from_le_bytes(at(message, offset))
}

fn f32_at(message: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(at(message, offset))
}

fn assert_origin(message: &[u8]) {
    assert_eq!(i32_at(message, 0), 0x0101_0101);
    assert_eq!(i64_at(message, 8), 0x0202_0202_0202_0202);
    assert_eq!(i32_at(message, 16), 0x0303_0303);
    assert_eq!(i32_at(message, 20), 0x0404_0404);
    assert_eq!(i32_at(message, 24), 0x0505_0505);
    assert_eq!(at::<32>(message, 28), [0; 32], "hmac stays zero");
}

fn touch(id: i32, x: f32, y: f32) -> Pointer {
    let mut coords = Coords::default();
    coords.set(1, y).unwrap();
    coords.set(0, x).unwrap();
    coords.set(2, 1.0).unwrap();
    Pointer {
        id,
        tool_type: 1,
        coords,
    }
}

fn motion(pointers: Vec<Pointer>) -> Motion {
    Motion {
        origin: origin(),
        action: 2,
        action_button: 3,
        flags: 4,
        meta_state: 5,
        button_state: 6,
        classification: 7,
        edge_flags: 8,
        down_time: 9,
        transform: [1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
        precision: (7.0, 8.0),
        cursor: (9.0, 10.0),
        raw_transform: [11.0, 12.0, 13.0, 14.0, 15.0, 16.0],
        pointers,
    }
}

#[test]
fn a_key_follows_the_r1_layout() {
    let message = Outgoing::Key(Key {
        origin: origin(),
        action: 1,
        flags: 2,
        key_code: 3,
        scan_code: 4,
        meta_state: 5,
        repeat_count: 6,
        down_time: 7,
    })
    .encode(42)
    .unwrap();
    assert_eq!(message.len(), 8 + 96);
    assert_eq!(&message[..8], &[0, 0, 0, 0, 42, 0, 0, 0]);
    assert_origin(&message);
    let fields: Vec<i32> = [60, 64, 68, 72, 76, 80]
        .iter()
        .map(|offset| i32_at(&message, *offset))
        .collect();
    assert_eq!(fields, [1, 2, 3, 4, 5, 6]);
    assert_eq!(i32_at(&message, 84), 0, "empty2");
    assert_eq!(i64_at(&message, 88), 7);
}

#[test]
fn a_motion_carries_only_its_pointers() {
    let message = Outgoing::Motion(motion(vec![touch(0, 540.0, 1200.0)]))
        .encode(7)
        .unwrap();
    // CalculateSinglePointerInputMessageSize: 8 + 160 + 144.
    assert_eq!(message.len(), 8 + 160 + 144);
    assert_eq!(u32::from_le_bytes(field(&message, 0)), 1);
    assert_origin(&message);
    assert_eq!(i32_at(&message, 4), 1, "pointerCount");
    let fields: Vec<i32> = [60, 64, 68, 72, 76]
        .iter()
        .map(|offset| i32_at(&message, *offset))
        .collect();
    assert_eq!(fields, [2, 3, 4, 5, 6]);
    assert_eq!(
        at::<4>(&message, 80),
        [7, 0, 0, 0],
        "classification, empty2"
    );
    assert_eq!(i32_at(&message, 84), 8);
    assert_eq!(i64_at(&message, 88), 9);
    let terms: Vec<f32> = (0..16)
        .map(|index| f32_at(&message, 96 + 4 * index))
        .collect();
    assert_eq!(terms, (1..=16).map(|term| term as f32).collect::<Vec<_>>());
    // Pointer: properties (id, toolType), then PointerCoords at 8.
    assert_eq!(i32_at(&message, 160), 0);
    assert_eq!(i32_at(&message, 164), 1);
    assert_eq!(
        u64::from_le_bytes(at(&message, 168)),
        0xe000_0000_0000_0000,
        "axes X, Y and PRESSURE, as r1 BitSet64 marks them"
    );
    assert_eq!(f32_at(&message, 176), 540.0);
    assert_eq!(f32_at(&message, 180), 1200.0);
    assert_eq!(f32_at(&message, 184), 1.0);
    assert_eq!(message[8 + 160 + 136], 0, "isResampled");
}

#[test]
fn every_pointer_fits_the_largest_datagram() {
    let pointers = (0..16).map(|id| touch(id, id as f32, 0.0)).collect();
    let message = Outgoing::Motion(motion(pointers)).encode(1).unwrap();
    // sizeof(InputMessage) == 2472, the body 160 + 144 * 16.
    assert_eq!(message.len(), 2472);
    assert_eq!(MAX_MESSAGE, 2472);
    assert_eq!(i32_at(&message, 160 + 144 * 15), 15);
    assert_eq!(f32_at(&message, 160 + 144 * 15 + 16), 15.0);
}

#[test]
fn focus_and_touch_mode_are_eight_bytes() {
    let focus = Outgoing::Focus {
        event_id: 3,
        has_focus: true,
    }
    .encode(5)
    .unwrap();
    assert_eq!(focus, [3, 0, 0, 0, 5, 0, 0, 0, 3, 0, 0, 0, 1, 0, 0, 0]);
    let touch_mode = Outgoing::TouchMode {
        event_id: 4,
        in_touch_mode: true,
    }
    .encode(6)
    .unwrap();
    assert_eq!(touch_mode, [7, 0, 0, 0, 6, 0, 0, 0, 4, 0, 0, 0, 1, 0, 0, 0]);
}

#[test]
fn a_motion_needs_one_to_sixteen_pointers() {
    assert!(Outgoing::Motion(motion(Vec::new())).encode(1).is_err());
    let pointers = (0..17).map(|id| touch(id, 0.0, 0.0)).collect();
    assert!(Outgoing::Motion(motion(pointers)).encode(1).is_err());
}

#[test]
fn coords_keep_the_axes_in_order() {
    let mut coords = Coords::default();
    coords.set(9, 0.5).unwrap();
    coords.set(0, 1.0).unwrap();
    coords.set(9, 0.25).unwrap();
    assert_eq!(coords.get(0), Some(1.0));
    assert_eq!(coords.get(9), Some(0.25));
    assert_eq!(coords.get(1), None);
    assert_eq!(coords.values, [1.0, 0.25]);
    assert!(coords.set(64, 0.0).is_err());
    let mut full = Coords::default();
    for axis in 0..30 {
        full.set(axis, axis as f32).unwrap();
    }
    assert!(full.set(30, 0.0).is_err(), "r1 holds 30 values");
    assert!(full.set(29, 1.0).is_ok(), "a set axis is replaced");
}

#[test]
fn the_app_answers_are_read() {
    let mut finished = vec![2, 0, 0, 0, 9, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0];
    finished.extend_from_slice(&1_000_i64.to_le_bytes());
    assert_eq!(
        Response::decode(&finished).unwrap(),
        Response::Finished {
            seq: 9,
            handled: true,
            consume_time: 1_000
        }
    );
    let mut timeline = vec![6, 0, 0, 0, 0, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0];
    timeline.extend_from_slice(&10_i64.to_le_bytes());
    timeline.extend_from_slice(&20_i64.to_le_bytes());
    assert_eq!(
        Response::decode(&timeline).unwrap(),
        Response::Timeline {
            event_id: 12,
            gpu_completed_time: 10,
            present_time: 20
        }
    );
}

#[test]
fn malformed_answers_are_refused() {
    let mut finished = vec![2, 0, 0, 0, 9, 0, 0, 0];
    finished.extend_from_slice(&[0; 15]);
    assert!(Response::decode(&finished).is_err(), "short finished");
    let mut early = vec![6, 0, 0, 0, 0, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0];
    early.extend_from_slice(&20_i64.to_le_bytes());
    early.extend_from_slice(&20_i64.to_le_bytes());
    assert!(
        Response::decode(&early).is_err(),
        "presented before the GPU"
    );
    let key = Outgoing::Key(Key {
        origin: origin(),
        action: 0,
        flags: 0,
        key_code: 0,
        scan_code: 0,
        meta_state: 0,
        repeat_count: 0,
        down_time: 0,
    })
    .encode(1)
    .unwrap();
    assert!(
        Response::decode(&key).is_err(),
        "events are not an app's to send"
    );
    assert!(
        Response::decode(&[8, 0, 0, 0, 0, 0, 0, 0]).is_err(),
        "unknown type"
    );
    assert!(Response::decode(&[2, 0, 0]).is_err(), "no header");
}
