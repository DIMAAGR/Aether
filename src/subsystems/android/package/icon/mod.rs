//! Read a base APK application label and icon without executing package code.
//! Only locally generated SVG or a bounded PNG crosses into the host.
mod metadata;
mod vector;

use super::{
    DEVICE_SDK,
    axml::{Attribute, Event, Value},
    resource_table,
};
use crate::shared::codecs::binary::little_endian::u16_at;
use std::io::{self, ErrorKind::InvalidData};

pub(super) use metadata::launcher_fields;
pub(crate) use metadata::launcher_metadata;
#[cfg(test)]
use {
    metadata::check_png,
    vector::{base64, gradient, path_data, vector},
};

/// What the drawables of an icon refer to.
struct Source<'a> {
    table: &'a [u8],
    drawable: &'a dyn Fn(&str) -> io::Result<Vec<Event>>,
}

/// A layer of an adaptive icon, or the whole of a plain one.
enum Layer {
    Color(u32),
    Vector(Vec<Event>),
    Bitmap(Vec<u8>),
}

// Only unqualified, density and supported SDK variants. Prefer anydpi
// adaptive vectors, then the largest raster available for a Retina icon.
fn resolve(table: &[u8], mut id: u32) -> io::Result<Value> {
    for _ in 0..8 {
        let mut best = None;
        let pool = resource_table::lookup(table, id, |config, kind, data| {
            if config.len() < 28
                || config[4..]
                    .iter()
                    .enumerate()
                    .any(|(i, b)| *b != 0 && !matches!(i + 4, 14 | 15 | 24 | 25))
            {
                return Ok(());
            }
            let density = u16_at(config, 14);
            let sdk = u16_at(config, 24);
            let rank = (density == 0xfffe, density, sdk);
            if i32::from(sdk) <= DEVICE_SDK && best.is_none_or(|(r, _, _)| rank > r) {
                best = Some((rank, kind, data));
            }
            Ok(())
        })?;
        let (_, kind, data) = best.ok_or(InvalidData)?;
        match kind {
            1 => id = data,
            3 => {
                return pool
                    .get(data)
                    .map(Value::Str)
                    .map_err(|_| InvalidData.into());
            }
            0x1c..=0x1f => return Ok(Value::Color(data)),
            _ => return Err(InvalidData.into()),
        }
    }
    Err(InvalidData.into())
}

fn attr<'a>(attrs: &'a [Attribute], name: &str) -> Option<&'a Value> {
    attrs.iter().find(|a| a.name == name).map(|a| &a.value)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTHING: Source<'static> = Source {
        table: &[],
        drawable: &|_| Err(InvalidData.into()),
    };

    fn field(name: &str, value: Value) -> Attribute {
        Attribute {
            name: name.to_owned(),
            value,
            namespace: None,
            resource_id: None,
        }
    }

    #[test]
    fn adaptive_icon_keeps_its_background_and_transparent_path() {
        let mut events = vec![
            Event::Start {
                name: "vector".into(),
                attributes: vec![
                    field("viewportHeight", Value::FloatBits(512f32.to_bits())),
                    field("viewportWidth", Value::Int(512)),
                ],
            },
            Event::Start {
                name: "path".into(),
                attributes: vec![
                    field("fillColor", Value::Color(0x80ff0000)),
                    field("pathData", Value::Str("M1 2L3 4Z".into())),
                ],
            },
            Event::End {
                name: "path".into(),
            },
            Event::End {
                name: "vector".into(),
            },
        ];
        let markup = String::from_utf8(
            vector(
                &NOTHING,
                &Layer::Vector(events.to_vec()),
                Some(&Layer::Color(0xff204080)),
            )
            .unwrap(),
        )
        .unwrap();
        assert!(markup.contains("#204080"));
        assert!(markup.contains("#ff0000"));
        assert!(markup.contains("fill-opacity=\"0.50"));
        assert!(
            vector(
                &NOTHING,
                &Layer::Vector(events.to_vec()),
                Some(&Layer::Color(0x00204080))
            )
            .is_err()
        );
        // A vector below the foreground keeps its own viewport and order.
        let square = |side: i64| {
            let mut layer = events.clone();
            if let Event::Start { attributes, .. } = &mut layer[0] {
                *attributes = vec![
                    field("viewportHeight", Value::Int(side)),
                    field("viewportWidth", Value::Int(108)),
                ];
            }
            if let Event::Start { attributes, .. } = &mut layer[1] {
                attributes[0] = field("fillColor", Value::Color(0xff106d20));
            }
            Layer::Vector(layer)
        };
        let markup = vector(
            &NOTHING,
            &Layer::Vector(events.to_vec()),
            Some(&square(108)),
        )
        .unwrap();
        let markup = String::from_utf8(markup).unwrap();
        assert!(markup.find("#106d20").unwrap() < markup.find("#ff0000").unwrap());
        assert!(markup.contains(&format!("scale({})", 1236f32 / 108.)));
        assert_eq!(markup.matches("<g").count(), markup.matches("</g>").count());
        assert!(
            vector(
                &NOTHING,
                &Layer::Vector(events.to_vec()),
                Some(&square(100))
            )
            .is_err()
        );
        events.pop();
        assert!(vector(&NOTHING, &Layer::Vector(events.to_vec()), None).is_err());
    }

    #[test]
    fn a_path_keeps_its_stroke_gradient_and_rotation() {
        let start = |name: &str, attributes| Event::Start {
            name: name.into(),
            attributes,
        };
        let end = |name: &str| Event::End { name: name.into() };
        let item = |offset, color| {
            let offset = field("offset", Value::Int(offset));
            start("item", vec![field("color", Value::Color(color)), offset])
        };
        let mut shape = vec![
            start("gradient", vec![field("endY", Value::Int(108))]),
            item(0, 0xff112233),
            end("item"),
            item(1, 0x80445566),
            end("item"),
            end("gradient"),
        ];
        let mut svg = String::new();
        gradient(&[], &shape, "g1", &mut svg).unwrap();
        assert!(svg.starts_with(r#"<defs><linearGradient id="g1""#) && svg.contains("y2=\"108\""));
        assert!(svg.contains("#112233") && svg.contains("stop-opacity=\"0.50"));
        assert!(svg.ends_with("</linearGradient></defs>"));
        // A sweep has no equal, and a color list is no gradient.
        shape[0] = start("gradient", vec![field("type", Value::Int(2))]);
        assert!(gradient(&[], &shape, "g1", &mut svg).is_err());
        shape[0] = start("selector", vec![]);
        assert!(gradient(&[], &shape, "g1", &mut svg).is_err());

        let side = |name| field(name, Value::Int(24));
        let events = [
            start(
                "vector",
                vec![side("viewportWidth"), side("viewportHeight")],
            ),
            start(
                "group",
                vec![field("rotation", Value::Int(45)), side("pivotX")],
            ),
            start(
                "path",
                vec![
                    field("strokeColor", Value::Color(0xff010203)),
                    field("strokeWidth", Value::Int(2)),
                    field("strokeLineCap", Value::Int(1)),
                    field("pathData", Value::Str("M1 2L3 4".into())),
                ],
            ),
            end("path"),
            end("group"),
            end("vector"),
        ];
        let markup =
            String::from_utf8(vector(&NOTHING, &Layer::Vector(events.to_vec()), None).unwrap())
                .unwrap();
        for part in [
            "translate(24 0) rotate(45) scale(1 1) translate(-24 -0)",
            "fill=\"none\" stroke=\"#010203\"",
            "stroke-width=\"2\"",
            "stroke-linecap=\"round\"",
        ] {
            assert!(markup.contains(part), "{part} in {markup}");
        }
    }

    #[test]
    fn a_bitmap_layer_is_carried_whole() {
        for (bytes, text) in [
            (&b""[..], ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foobar", "Zm9vYmFy"),
        ] {
            let mut encoded = String::new();
            base64(bytes, &mut encoded);
            assert_eq!(encoded, text);
        }
        let foreground = Layer::Bitmap(b"\xff\xfe\xfd".to_vec());
        let markup = vector(&NOTHING, &foreground, Some(&Layer::Color(!0))).unwrap();
        let markup = String::from_utf8(markup).unwrap();
        assert!(markup.contains(r#"width="1236""#) && markup.contains("base64,//79\"/>"));
        assert!(vector(&NOTHING, &foreground, Some(&Layer::Color(0))).is_err());
    }

    #[test]
    fn drawable_input_does_not_supply_markup_or_oversized_bitmaps() {
        assert!(path_data("M1,2l3.5-0.2Z"));
        assert!(!path_data("M1,2\"/><image href='x'/>"));
        assert!(!path_data("M1 &amp;"));
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x80\0\0\0\x80".to_vec();
        check_png(&png).unwrap();
        png[16] = 1;
        assert!(check_png(&png).is_err());
        assert!(check_png(&png[..15]).is_err());
        assert!(launcher_metadata(&[]).is_err());
    }
}
