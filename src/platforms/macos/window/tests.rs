//! The Swift window answered each line of the vectors. `-` is no answer.
use super::{geometry::*, pacing::*};

const VECTORS: &str = include_str!("../../../../tests/fixtures/graphics-buffer/window_vectors.txt");

/// As Swift writes them: the bits of a number, so that nothing is rounded.
fn bits(values: &[f64]) -> String {
    let each: Vec<_> = values
        .iter()
        .map(|v| format!("{:x}", v.to_bits()))
        .collect();
    each.join(" ")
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
    assert_eq!(kinds.len(), 10, "{kinds:?}");
}
