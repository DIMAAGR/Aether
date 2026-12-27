//! The Swift window answered each line of the vectors. `-` is no answer.
use super::{
    actions::{keeps_files, web},
    geometry::*,
    input::*,
    pacing::*,
    packet::*,
};
use crate::platforms::macos::{memory::file::shared_memory, unix_rights};
use std::{
    fs::File,
    io::{self, Write},
    os::{fd::AsFd, unix::net::UnixStream},
};

const VECTORS: &str = include_str!("../../../../tests/fixtures/graphics-buffer/window_vectors.txt");

/// As Swift writes them: the bits of a number, so that nothing is rounded.
fn bits(values: &[f64]) -> String {
    let each: Vec<_> = values
        .iter()
        .map(|v| format!("{:x}", v.to_bits()))
        .collect();
    each.join(" ")
}

/// The scalars of one character, in hexadecimal.
fn character(name: &str) -> String {
    let scalar = |s| char::from_u32(u32::from_str_radix(s, 16).unwrap()).unwrap();
    name.split('+').map(scalar).collect()
}

fn answer(kind: &str, input: &[&str]) -> String {
    let n = |i: usize| f64::from_bits(u64::from_str_radix(input[i], 16).unwrap());
    let size = |i: usize| Size {
        width: n(i),
        height: n(i + 1),
    };
    let rect = |i: usize| Rect {
        x: n(i),
        y: n(i + 1),
        size: size(i + 2),
    };
    let place = |r: Rect| bits(&[r.x, r.y, r.size.width, r.size.height]);
    let none = || "-".to_owned();
    match kind {
        "web" => {
            let text = input[0][1..].as_bytes().chunks(2);
            let byte = |pair| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap();
            let text = String::from_utf8(text.map(byte).collect()).unwrap();
            u8::from(web(&text)).to_string()
        }
        "keeps" => u8::from(keeps_files(input[0].parse().unwrap())).to_string(),
        "receipt" => {
            let mut receipt = Receipt::default();
            let told = input.iter().map(|signal| {
                let signal = match signal.split_once(':').unwrap() {
                    ("gpu", ok) => Signal::Gpu(ok == "1"),
                    (_, at) => {
                        Signal::Display(f64::from_bits(u64::from_str_radix(at, 16).unwrap()))
                    }
                };
                match receipt.accept(signal) {
                    Decision::Wait => "wait".into(),
                    Decision::Fail => "fail".into(),
                    Decision::Dropped => "dropped".into(),
                    Decision::Presented(at) => format!("presented:{}", bits(&[at])),
                }
            });
            told.collect::<Vec<String>>().join(" ")
        }
        "drop" => {
            let sight = Sight {
                visible: input[1] == "1",
                presented: input[2] == "1",
                dark: input[3] == "1",
            };
            match after_drop(input[0].parse().unwrap(), sight) {
                Drop::Retry(left) => format!("retry:{left}"),
                Drop::AwaitVisible => "await".into(),
                Drop::Fail => "fail".into(),
            }
        }
        "rest" => {
            let mut limit = RestLimit::default();
            let mut seen = Vec::new();
            for pair in input[1..].chunks(2) {
                let rest = f64::from_bits(u64::from_str_radix(pair[0], 16).unwrap());
                limit.learn(rest, pair[1] == "1", n(0));
                seen.push(limit.seconds());
            }
            bits(&seen)
        }
        "fit" => rect(0).fit(size(4)).map_or_else(none, place),
        "position" => rect(0)
            .fit(size(4))
            .map_or_else(none, |r| r.position(n(6), n(7)).to_string()),
        "desktop" => parse_desktop(input.first().unwrap_or(&""))
            .map_or_else(none, |([w, h], scale)| format!("{w} {h} {scale}")),
        "sampling" => bits(&[sampling(size(0), size(2), n(4))]),
        "canvas" => {
            let limit = [input[2], input[3]].map(|side| side.parse().unwrap());
            desktop_canvas(size(0), limit, n(4)).map_or_else(none, |[w, h]| format!("{w} {h}"))
        }
        "rect" => place(desktop_rect(rect(0), size(4), n(6))),
        "strokes" => strokes(&character(input[0]), input[1] == "1").map_or_else(none, |all| {
            all.iter().map(u64::to_string).collect::<Vec<_>>().join(" ")
        }),
        "silent" => {
            let mut all = input
                .iter()
                .filter(|name| strokes(&character(name), false).is_some());
            all.next().map_or_else(none, |name| (*name).to_owned())
        }
        "wheel" => {
            let mut wheel = Input::default();
            let n = |text: &str| f64::from_bits(u64::from_str_radix(text, 16).unwrap());
            let area = [2, 3, 4, 5].map(|i| n(input[i]));
            let area = Rect {
                x: area[0],
                y: area[1],
                size: Size {
                    width: area[2],
                    height: area[3],
                },
            };
            let sent = input[6..].chunks(4).map(|turn| {
                let [x, y, dx, dy] = [0, 1, 2, 3].map(|i| n(turn[i]));
                wheel
                    .wheel(area, (x, y), (dx, dy), input[0] == "1", n(input[1]))
                    .map_or_else(none, |message| message.to_string())
            });
            sent.collect::<Vec<_>>().join(" ")
        }
        "video" => {
            let shape = video_shape(size(0), size(2), size(4), size(6));
            bits(&[shape.width, shape.height])
        }
        _ => panic!("{kind}"),
    }
}

#[test]
fn answers_what_the_swift_window_answers() {
    let mut kinds = std::collections::BTreeMap::new();
    for line in VECTORS.lines() {
        let (question, expected) = line.split_once(" = ").unwrap();
        let mut fields = question.split(' ').filter(|field| !field.is_empty());
        let kind = fields.next().unwrap();
        let input: Vec<_> = fields.collect();
        assert_eq!(answer(kind, &input), expected, "{line}");
        *kinds.entry(kind).or_insert(0) += 1;
    }
    assert_eq!(kinds.len(), 15, "{kinds:?}");
}

const AREA: Rect = Rect {
    x: 10.0,
    y: 20.0,
    size: Size {
        width: 100.0,
        height: 200.0,
    },
};

#[test]
fn everything_pressed_is_released_once() {
    let mut input = Input::default();
    let (down, up, repeat) = (4 << 32, 5 << 32, 6 << 32);
    let a = u64::from(b'a');
    assert_eq!(input.key_down(0, &["a"], false), [down | a]);
    assert!(input.key_down(0, &["a"], false).is_empty());
    assert_eq!(input.key_repeat(0), Some(repeat | a));
    // The same letter from another key, with shift, lets go of the first.
    let upper = u64::from(b'A') | 1 << 16;
    assert_eq!(input.key_down(1, &["A"], true), [up | a, down | upper]);
    assert_eq!((input.key_up(0), input.key_repeat(0)), (None, None));
    assert_eq!(input.key_up(1), Some(up | upper));
    // The accent goes down and up, and only the letter stays.
    let accent = u64::from(b'e') | 3 << 16;
    let e = u64::from(b'e');
    assert_eq!(
        input.key_down(2, &["é"], false),
        [down | accent, up | accent, down | e]
    );
    assert!(input.key_down(3, &["\u{1f600}"], false).is_empty());
    assert_eq!(input.key_up(3), None);

    let at = input.touch_down(AREA, 60.0, 120.0).unwrap();
    assert_eq!(input.cancel(), [up | e, 3 << 32 | at]);
    assert!(input.cancel().is_empty());
}

#[test]
fn a_letter_and_its_capital_are_one_key() {
    // The ends of the alphabet, and the neighbors that are not letters.
    for (small, capital, same) in [
        ("a", "A", true),
        ("z", "Z", true),
        ("`", "@", false),
        ("{", "[", false),
    ] {
        let mut input = Input::default();
        input.key_down(0, &[small], false);
        let sent = input.key_down(1, &[capital], true);
        assert_eq!(sent.len(), if same { 2 } else { 1 }, "{capital}");
        assert_eq!(input.key_up(0).is_none(), same, "{capital}");
    }
}

#[test]
fn a_finger_starts_inside_and_may_leave() {
    let mut input = Input::default();
    for (x, y) in [
        (9.9, 100.0),
        (110.0, 100.0),
        (50.0, 220.0),
        (f64::NAN, 100.0),
    ] {
        assert_eq!(input.touch_down(AREA, x, y), None);
    }
    assert_eq!(input.touch_move(AREA, 60.0, 120.0), None);
    assert_eq!(input.touch_up(AREA, 60.0, 120.0), None);
    let middle = 32768 << 16 | 32768;
    assert_eq!(input.touch_down(AREA, 60.0, 120.0), Some(middle));
    assert_eq!(input.touch_down(AREA, 60.0, 120.0), None, "a second finger");
    // The wheel does not turn under a finger.
    assert_eq!(
        input.wheel(AREA, (60.0, 120.0), (0.0, 9.0), true, 100.0),
        None
    );
    assert_eq!(input.touch_move(AREA, -500.0, 900.0), Some(2 << 32));
    assert_eq!(input.touch_up(AREA, 60.0, 120.0), Some(1 << 32 | middle));
    assert_eq!(input.touch_move(AREA, 60.0, 120.0), None);
}

#[test]
fn command_edits_and_goes_back() {
    let both = |chord: u64| Some([4 << 32 | chord, 5 << 32 | chord]);
    assert_eq!(shortcut('C'), both(u64::from(b'c') | 2 << 16));
    assert_eq!(shortcut('['), both(27));
    for other in ['q', 'w', 'z', ']', 'ç'] {
        assert_eq!(shortcut(other), None);
    }
}

const PACKETS: &str = include_str!("../../../../tests/fixtures/graphics-buffer/packet_vectors.txt");
const PRODUCER: u32 = 42;

/// `r` and `w` with the pages of the memory to read or write, `f` for a file.
fn right(name: &str) -> File {
    let pages = || name[1..].parse::<u64>().unwrap() * 16384;
    match &name[..1] {
        "r" => shared_memory(pages(), true).unwrap().1.unwrap(),
        "w" => shared_memory(pages(), false).unwrap().0,
        _ => File::open("/dev/null").unwrap(),
    }
}

/// A channel that holds one packet and has ended.
fn sent(marker: u8, rights: &str, body: &[u8]) -> UnixStream {
    let (mut core, window) = UnixStream::pair().unwrap();
    let files: Vec<_> = rights
        .split(',')
        .filter(|name| *name != "-")
        .map(right)
        .collect();
    let files: Vec<_> = files.iter().map(AsFd::as_fd).collect();
    assert_eq!(
        unix_rights::send(core.as_fd(), &[marker], &files).unwrap(),
        1
    );
    core.write_all(body).unwrap();
    window
}

/// The bytes that the Core wrote for a layer, but nothing for an unused crop.
fn bytes(layer: &Layer) -> Vec<u8> {
    let (words, crop) = match layer.content {
        Content::Color(color) => ([0, 0, 0, 0, 1, color], [0; 4]),
        Content::Picture {
            picture,
            crop,
            opaque,
        } => (
            [
                picture.token as u32,
                (picture.token >> 32) as u32,
                picture.slot,
                picture.generation,
                u32::from(opaque) * 2,
                0,
            ],
            crop,
        ),
    };
    let places = layer
        .clip
        .iter()
        .chain(&crop)
        .map(|side| side.cast_unsigned());
    let frame = layer.frame.iter().map(|side| side.to_bits());
    let all = words.into_iter().chain(frame).chain(places);
    all.chain([layer.alpha.to_bits(), 0])
        .flat_map(u32::to_le_bytes)
        .collect()
}

fn told(packet: io::Result<Option<Packet>>) -> String {
    let Ok(packet) = packet else {
        return "-".into();
    };
    match packet.expect("a packet") {
        Packet::Video([w, h]) => format!("video {w} {h}"),
        Packet::Prepare => "prepare".into(),
        Packet::Frame {
            number,
            size: [w, h],
            source,
        } => match source {
            Source::Memory(_) => format!("memory {number} {w} {h}"),
            Source::Surface {
                picture: p,
                bytes_per_row,
                opaque,
            } => format!(
                "surface {number} {w} {h} {:x} {} {} {bytes_per_row} {}",
                p.token,
                p.slot,
                p.generation,
                u8::from(opaque)
            ),
            Source::Layers(layers) => {
                let hash = layers
                    .iter()
                    .flat_map(bytes)
                    .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
                        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
                    });
                format!("layers {number} {w} {h} {} {hash:x}", layers.len())
            }
        },
        Packet::Panel(Panel {
            number,
            pose,
            image,
            size: [w, h],
            modal,
        }) => {
            let [x, y, scale, alpha] = [pose.x, pose.y, pose.scale, pose.alpha].map(f32::to_bits);
            let place = format!("{w} {h} {x:x} {y:x} {scale:x} {alpha:x}");
            let modal = modal.map(|modal| {
                let base = u8::from(modal.base.is_some());
                format!(" {} {base} {:x}", modal.base_frame, modal.dim.to_bits())
            });
            format!(
                "panel {number:x} {} {place}{}",
                u8::from(image.is_some()),
                modal.unwrap_or_default()
            )
        }
    }
}

#[test]
fn reads_packets_as_the_reader_in_c() {
    let (mut marker, mut rights, mut body) = (0, "", Vec::new());
    let mut accepted = 0;
    for line in PACKETS.lines() {
        let (question, expected) = line.split_once(" = ").unwrap();
        let fields: Vec<_> = question.split(' ').collect();
        let window = match fields[..] {
            ["packet", kind, files, hex] => {
                let byte = |at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
                (marker, rights) = (kind.parse().unwrap(), files);
                body = (0..hex.len()).step_by(2).map(byte).collect();
                sent(marker, rights, &body)
            }
            ["marker", other] => sent(other.parse().unwrap(), rights, &body),
            ["rights", others] => sent(marker, others, &body),
            ["cut", length] => sent(marker, rights, &body[..length.parse().unwrap()]),
            ["word", at, value] => {
                let (at, mut other) = (at.parse::<usize>().unwrap() * 4, body.clone());
                let value = u32::from_str_radix(value, 16).unwrap();
                other[at..at + 4].copy_from_slice(&value.to_le_bytes());
                sent(marker, rights, &other)
            }
            _ => panic!("{line}"),
        };
        assert_eq!(told(read(&window, PRODUCER)), expected, "{line}");
        accepted += usize::from(expected != "-");
    }
    assert!(accepted > 2000, "{accepted}");
}

#[test]
fn a_channel_ends_between_packets_only() {
    let (core, window) = UnixStream::pair().unwrap();
    drop(core);
    assert!(read(&window, PRODUCER).unwrap().is_none());
    // The rest of a packet may be late, but not for long.
    let (mut core, window) = UnixStream::pair().unwrap();
    let mut packet = vec![4];
    packet.extend(PRODUCER.to_le_bytes());
    packet.extend((1i64 << 32 | 16 << 16 | 9).to_le_bytes());
    let (first, rest) = packet.split_at(7);
    core.write_all(first).unwrap();
    std::thread::scope(|scope| {
        let reader = scope.spawn(|| read(&window, PRODUCER));
        core.write_all(rest).unwrap();
        assert!(matches!(
            reader.join().unwrap(),
            Ok(Some(Packet::Video([16, 9])))
        ));
    });
    core.write_all(first).unwrap();
    let error = read(&window, PRODUCER).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
}

/// `frame_reader.h` still takes one of 1200 by 2667 from older senders.
#[test]
fn a_frame_without_its_size_is_refused() {
    let bytes = [&PRODUCER.to_le_bytes()[..], &5i64.to_le_bytes()].concat();
    let window = sent(1, "r782", &bytes);
    assert_eq!(told(read(&window, PRODUCER)), "-");
}
