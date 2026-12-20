use super::*;
use crate::subsystems::android::activity::tests::{CAPTURES, field, hex, masked};

const TYPE_BINDER: u32 = 0x7362_2a85;
const TYPE_HANDLE: u32 = 0x7368_2a85;
/// The app's `IWindow`, as a handle of the authority.
const WINDOW: u32 = 9;
/// The activity token: a node of the activity authority.
const ACTIVITY_TOKEN: u64 = 4;
/// `1 / CompatibilityInfo.applicationScale` of the capture (AET-170).
const INVERSE_SCALE: f32 = 1.0 / 0.9;

fn line(id: &str, dir: &str) -> (Vec<u8>, Vec<u64>) {
    let line = CAPTURES
        .lines()
        .find(|l| field(l, "id") == Some(id) && field(l, "dir") == Some(dir))
        .unwrap();
    let objects = match field(line, "objects").unwrap() {
        "-" => Vec::new(),
        list => list.split(',').map(|o| o.parse().unwrap()).collect(),
    };
    (hex(field(line, "hex").unwrap()), objects)
}

/// The request as the broker hands it over: the app's binders become
/// handles, and its handle to the activity token becomes the node.
fn received(bytes: &[u8], objects: &[u64]) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    for &offset in objects {
        let at = offset as usize;
        let kind = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let mut object = Writer::default();
        match kind {
            TYPE_BINDER => {
                object
                    .i32(TYPE_HANDLE as i32)
                    .i32(0)
                    .i32(WINDOW as i32)
                    .i32(0)
                    .i64(0);
            }
            TYPE_HANDLE => {
                object
                    .i32(TYPE_BINDER as i32)
                    .i32(0)
                    .i64(ACTIVITY_TOKEN as i64)
                    .i64(ACTIVITY_TOKEN as i64);
            }
            other => panic!("object type {other:#x}"),
        }
        bytes[at..at + 24].copy_from_slice(&object.bytes);
    }
    bytes
}

/// Request `id` up to its layout parameters, which are returned.
fn layout_params<'a>(reader: &mut Reader<'a>) -> LayoutParams {
    reader.interface(SESSION).unwrap();
    assert_eq!(reader.binder().unwrap(), Binder::Handle(WINDOW));
    assert_eq!(reader.i32().unwrap(), 1);
    LayoutParams::read(reader).unwrap()
}

fn word(reader: &mut Reader<'_>) -> i32 {
    reader.i32().unwrap()
}

#[test]
fn the_captured_layout_params_are_read_to_the_end() {
    // addToDisplayAsUser, then the two relayouts.
    let (bytes, objects) = line("54", "request");
    let parcel = received(&bytes, &objects);
    let mut reader = Reader::with_objects(&parcel, &objects);
    let params = layout_params(&mut reader);
    assert_eq!((params.width, params.height, params.kind), (-1, -1, 1));
    assert_eq!(params.token, Binder::Local(ACTIVITY_TOKEN));
    assert_eq!(params.window_context_token, Binder::Null);
    assert_eq!(
        params.package_name.as_deref(),
        Some("dev.aether.probes.counter")
    );
    assert_eq!(
        params.title.as_deref(),
        Some("dev.aether.probes.counter/dev.aether.visualprobes.CounterActivity")
    );
    assert_eq!(params.accessibility_title.as_deref(), Some("Counter Probe"));
    assert_eq!((params.format, params.soft_input_mode), (-1, 0x100));
    assert!(params.frame_rate_boost_on_touch && params.frame_rate_power_savings_balanced);
    // View visibility, layer stack, user, requested visible types and the
    // length of the size compat scale.
    let rest: Vec<i32> = (0..5).map(|_| word(&mut reader)).collect();
    assert_eq!(rest, [4, 0, 0, -9, 1]);
    assert!(reader.is_empty());

    for (id, seq) in [("61", 1), ("70", 2)] {
        let (bytes, objects) = line(id, "request");
        let parcel = received(&bytes, &objects);
        let mut reader = Reader::with_objects(&parcel, &objects);
        let relayout = layout_params(&mut reader);
        assert_eq!(relayout.token, params.token);
        // Requested size, visibility, flags, sequence and last sync.
        let rest: Vec<i32> = (0..6).map(|_| word(&mut reader)).collect();
        assert_eq!(rest, [1200, 2667, 0, 0, seq, 0], "relayout {id}");
        assert!(reader.is_empty());
    }
}

#[test]
fn spans_and_system_bar_insets_are_refused() {
    let (bytes, objects) = line("54", "request");
    let parcel = received(&bytes, &objects);
    let mut reader = Reader::with_objects(&parcel, &objects);
    layout_params(&mut reader);
    let end = parcel.len() - 5 * 4;
    // The provided insets array sits 5 words before the end of the params.
    let mut insets = parcel.clone();
    let at = end - 4 * 7;
    assert_eq!(&insets[at..at + 4], &(-1i32).to_le_bytes());
    insets[at..at + 4].copy_from_slice(&0i32.to_le_bytes());
    let mut reader = Reader::with_objects(&insets, &objects);
    reader.interface(SESSION).unwrap();
    reader.binder().unwrap();
    reader.i32().unwrap();
    assert_eq!(
        LayoutParams::read(&mut reader).unwrap_err().kind(),
        io::ErrorKind::Unsupported
    );
}

fn channel() -> InputChannel {
    InputChannel {
        name: "fbe42f6 dev.aether.probes.counter/dev.aether.visualprobes.CounterActivity (client)"
            .into(),
        token: 10,
    }
}

#[test]
fn the_captured_add_to_display_reply_is_written() {
    let (expected, expected_objects) = line("54", "reply");
    let insets = InsetsState::for_display(1080, 2400, INVERSE_SCALE);
    let (bytes, offsets) = add_to_display_reply(3, &channel(), &insets, None, 1.0);
    assert_eq!(offsets, expected_objects);
    same(&bytes, &expected, &offsets, "addToDisplayAsUser");
}

fn shift(offsets: &[u64]) -> Vec<u64> {
    offsets.iter().map(|o| o + 8).collect()
}

/// Equal under the mask, or the first byte that differs.
fn same(bytes: &[u8], expected: &[u8], offsets: &[u64], what: &str) {
    let ours = masked(&[&[0; 8][..], bytes].concat(), &shift(offsets));
    let theirs = masked(&[&[0; 8][..], expected].concat(), &shift(offsets));
    let first = ours.iter().zip(&theirs).position(|(a, b)| a != b);
    assert_eq!(
        (first.map(|at| at - 8), ours.len()),
        (None, theirs.len()),
        "{what}"
    );
}

#[test]
fn the_captured_relayout_replies_are_written() {
    // The first relayout reports a new surface and frames; the second, nothing new.
    for (id, result) in [("61", 3), ("70", 0)] {
        let (expected, expected_objects) = line(id, "reply");
        let mut reader = Reader::new(&expected[72..]);
        let configurations: Vec<Configuration> = (0..3)
            .map(|_| Configuration::read(&mut reader).unwrap())
            .collect();
        let display = Rect {
            left: 0,
            top: 0,
            right: 1200,
            bottom: 2667,
        };
        let surface = SurfaceControl {
            client: 5,
            layer: (1 << 32) + 49,
            layer_id: 49,
            name: "dev.aether.probes.counter/dev.aether.visualprobes.CounterActivity".into(),
            transform_hint: 0,
            width: 0,
            height: 0,
            format: -3,
        };
        let bounds = Rect {
            left: 0,
            top: 0,
            right: 1080,
            bottom: 2400,
        };
        let window = ActivityWindowInfo {
            embedded: false,
            task_bounds: bounds,
            task_fragment_bounds: bounds,
        };
        let relayout = Relayout {
            result,
            frames: ClientWindowFrames {
                frame: display,
                display_frame: display,
                parent_frame: Rect::default(),
                attached_frame: None,
                compat_scale: 1.0,
            },
            configurations: [&configurations[0], &configurations[1], &configurations[2]],
            surface: Some(&surface),
            insets: InsetsState::for_display(1080, 2400, INVERSE_SCALE),
            sync_seq_id: -1,
            window: &window,
        };
        let (bytes, offsets) = relayout.write();
        assert_eq!(offsets, expected_objects, "relayout {id}");
        same(&bytes, &expected, &offsets, id);
    }
}

#[test]
fn an_unscaled_app_sees_the_display_without_cutout() {
    let insets = InsetsState::for_display(1080, 2400, 1.0);
    assert_eq!(insets.cutout, Cutout::None);
    assert_eq!(insets.display_frame.right, 1080);
    assert_eq!(insets.shape.scale, 1.0);
    let scaled = InsetsState::for_display(1080, 2400, INVERSE_SCALE);
    assert_eq!(
        (scaled.display_frame.right, scaled.display_frame.bottom),
        (1200, 2667)
    );
}

#[test]
fn the_captured_post_draw_transaction_changes_nothing() {
    let (bytes, objects) = line("64", "request");
    let parcel = received(&bytes, &objects);
    let mut reader = Reader::with_objects(&parcel, &objects);
    reader.interface(SESSION).unwrap();
    assert_eq!(reader.binder().unwrap(), Binder::Handle(WINDOW));
    // It names the one app transaction it merged; then the sequence.
    assert_eq!(post_draw_transaction(&mut reader).unwrap(), 1);
    assert_eq!(word(&mut reader), 0);
    assert!(reader.is_empty());

    // A layer state in it is refused: nothing in this recorte applies one.
    const LAYER_STATES: usize = 100 + 124;
    let mut changed = parcel.clone();
    assert_eq!(
        &changed[LAYER_STATES..LAYER_STATES + 4],
        &0i32.to_le_bytes()
    );
    changed[LAYER_STATES..LAYER_STATES + 4].copy_from_slice(&1i32.to_le_bytes());
    let mut reader = Reader::with_objects(&changed, &objects);
    reader.interface(SESSION).unwrap();
    reader.binder().unwrap();
    assert_eq!(
        post_draw_transaction(&mut reader).unwrap_err().kind(),
        io::ErrorKind::Unsupported
    );
}

#[test]
fn the_captured_back_callbacks_are_read() {
    let read = |id| {
        let (bytes, objects) = line(id, "request");
        let parcel = received(&bytes, &objects);
        let mut reader = Reader::with_objects(&parcel, &objects);
        reader.interface(SESSION).unwrap();
        assert_eq!(reader.binder().unwrap(), Binder::Handle(WINDOW));
        let info = BackCallback::read(&mut reader).unwrap();
        assert!(reader.is_empty());
        info
    };
    // Registered while the activity starts, cleared before `remove`.
    assert_eq!(
        read("59"),
        Some(BackCallback {
            callback: Binder::Handle(WINDOW),
            priority: 0,
            animation: false,
        })
    );
    assert_eq!(read("79"), None);
}
