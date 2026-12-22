//! Read a base APK application label and icon without executing package code.
//! Only locally generated SVG or a bounded PNG crosses into the host.
use super::{
    DEVICE_SDK, MAX_ENTRY_SIZE, MAX_MANIFEST_SIZE,
    axml::{self, Attribute, Event, Value},
    manifest::{self, AndroidAttr},
    resource_table,
};
use crate::shared::codecs::{binary::little_endian::u16_at, zip::ZipArchive};
use std::{
    fmt::Write,
    io::{self, ErrorKind::InvalidData},
};

/// The layer below the foreground of an adaptive icon.
enum Background {
    Color(u32),
    Vector(Vec<Event>),
}

const ICON: AndroidAttr = AndroidAttr {
    name: "icon",
    id: 0x0101_0002,
};

pub(crate) fn launcher_metadata(apk: &[u8]) -> io::Result<(Option<String>, io::Result<Vec<u8>>)> {
    let archive = ZipArchive::parse(apk).map_err(|_| InvalidData)?;
    let read = |name: &str, limit| {
        let entry = archive.find(name).ok_or(InvalidData)?;
        archive
            .read(entry, limit)
            .map_err(|_| io::Error::from(InvalidData))
    };
    let manifest = manifest::parse(&read("AndroidManifest.xml", MAX_MANIFEST_SIZE)?)
        .map_err(|_| InvalidData)?;
    let attrs = manifest
        .declared
        .application
        .as_deref()
        .ok_or(InvalidData)?;
    let table = read("resources.arsc", MAX_ENTRY_SIZE);
    let label = match manifest::find(
        attrs,
        AndroidAttr {
            name: "label",
            id: 0x0101_0001,
        },
    ) {
        Some(Value::Str(text)) => Some(text.clone()),
        Some(Value::Reference(id)) => {
            table
                .as_ref()
                .ok()
                .and_then(|bytes| match resolve(bytes, *id) {
                    Ok(Value::Str(text)) => Some(text),
                    _ => None,
                })
        }
        _ => None,
    };
    // An unsupported drawable must not discard a valid application label.
    let icon = (|| {
        let table = table?;
        let resource = |id| resolve(&table, id);
        let Value::Str(path) = resource(reference(manifest::find(attrs, ICON))?)? else {
            return Err(InvalidData.into());
        };
        if !path.starts_with("res/") {
            return Err(InvalidData.into());
        }
        if path.ends_with(".png") {
            let bytes = read(&path, 4 << 20)?;
            check_png(&bytes)?;
            return Ok(bytes.into_owned());
        }
        let drawable = |path: &str| {
            if !path.starts_with("res/") || !path.ends_with(".xml") {
                return Err(io::Error::from(InvalidData));
            }
            axml::drawable(&read(path, 128 << 10)?).map_err(|_| io::Error::from(InvalidData))
        };
        let mut events = drawable(&path)?;
        let mut background = None;
        if matches!(events.first(),Some(Event::Start{name,..}) if name=="adaptive-icon") {
            let layer = |tag: &str| {
                events.iter().find_map(|e| match e {
                    Event::Start { name, attributes } if name == tag => {
                        attr(attributes, "drawable")
                    }
                    _ => None,
                })
            };
            background = Some(match color(&table, layer("background")) {
                Ok(c) => Background::Color(c),
                Err(_) => {
                    let Value::Str(path) = resource(reference(layer("background"))?)? else {
                        return Err(InvalidData.into());
                    };
                    Background::Vector(drawable(&path)?)
                }
            });
            let Value::Str(path) = resource(reference(layer("foreground"))?)? else {
                return Err(InvalidData.into());
            };
            events = drawable(&path)?;
        }
        vector(&table, &events, background.as_ref())
    })();
    Ok((label, icon))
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

fn check_png(bytes: &[u8]) -> io::Result<()> {
    if bytes.len() < 24 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR") {
        return Err(InvalidData.into());
    }
    for dimension in bytes[16..24].chunks_exact(4) {
        if !(1..=2048).contains(&u32::from_be_bytes(dimension.try_into().unwrap())) {
            return Err(InvalidData.into());
        }
    }
    Ok(())
}

fn attr<'a>(attrs: &'a [Attribute], name: &str) -> Option<&'a Value> {
    attrs.iter().find(|a| a.name == name).map(|a| &a.value)
}

fn reference(value: Option<&Value>) -> io::Result<u32> {
    match value {
        Some(Value::Reference(id)) => Ok(*id),
        _ => Err(InvalidData.into()),
    }
}

fn color(table: &[u8], value: Option<&Value>) -> io::Result<u32> {
    match value {
        Some(Value::Color(c)) => Ok(*c),
        Some(Value::Reference(id)) => match resolve(table, *id)? {
            Value::Color(c) => Ok(c),
            _ => Err(InvalidData.into()),
        },
        _ => Err(InvalidData.into()),
    }
}

fn number(attrs: &[Attribute], name: &str, default: f32) -> io::Result<f32> {
    let n = match attr(attrs, name) {
        Some(Value::FloatBits(bits)) => f32::from_bits(*bits),
        Some(Value::Int(n)) => *n as f32,
        None => default,
        _ => return Err(InvalidData.into()),
    };
    if n.is_finite() && n.abs() <= 65536.0 {
        Ok(n)
    } else {
        Err(InvalidData.into())
    }
}

fn path_data(path: &str) -> bool {
    path.starts_with(['M', 'm'])
        && path.len() <= 65536
        && path
            .bytes()
            .all(|c| c.is_ascii_digit() || b" .,+-eEMmLlHhVvCcSsQqTtAaZz\t\r\n".contains(&c))
}

/// The square viewport of a vector drawable.
fn viewport(events: &[Event]) -> io::Result<f32> {
    let Some(Event::Start { name, attributes }) = events.first() else {
        return Err(InvalidData.into());
    };
    if name != "vector" || !matches!(events.last(), Some(Event::End{name}) if name=="vector") {
        return Err(InvalidData.into());
    }
    let width = number(attributes, "viewportWidth", 0.0)?;
    let height = number(attributes, "viewportHeight", 0.0)?;
    if width < 1. || width != height {
        return Err(InvalidData.into());
    }
    Ok(width)
}

fn vector(table: &[u8], events: &[Event], background: Option<&Background>) -> io::Result<Vec<u8>> {
    let width = viewport(events)?;
    let mut svg = String::from(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">"#,
    );
    if let Some(background) = background {
        // AdaptiveIconDrawable shows the center 72dp of 108dp layers.
        svg.push_str(r#"<defs><clipPath id="mask"><rect x="100" y="100" width="824" height="824" rx="184"/></clipPath></defs><g clip-path="url(#mask)">"#);
        let layer = |svg: &mut String, width: f32| {
            write!(
                svg,
                r#"<g transform="translate(-106 -106) scale({})">"#,
                1236.0 / width
            )
            .unwrap();
        };
        match background {
            Background::Color(c) => {
                if c >> 24 != 255 {
                    return Err(InvalidData.into());
                }
                write!(
                    svg,
                    r##"<rect width="1024" height="1024" fill="#{:06x}"/>"##,
                    c & 0xffffff
                )
                .unwrap();
            }
            Background::Vector(events) => {
                layer(&mut svg, viewport(events)?);
                paths(table, events, &mut svg)?;
                svg.push_str("</g>");
            }
        }
        layer(&mut svg, width);
    } else {
        write!(svg, r#"<g transform="scale({})">"#, 1024.0 / width).unwrap();
    }
    paths(table, events, &mut svg)?;
    svg.push_str("</g>");
    if background.is_some() {
        svg.push_str("</g>")
    }
    svg.push_str("</svg>");
    Ok(svg.into_bytes())
}

/// The contents of a vector drawable whose `viewport` was checked.
fn paths(table: &[u8], events: &[Event], svg: &mut String) -> io::Result<()> {
    let mut depth = 0usize;
    let mut paths = 0;
    let mut references = 0;
    for event in &events[1..] {
        match event {
            Event::Start {
                name,
                attributes: a,
            } if name == "group" && depth < 8 => {
                let (x, y) = (number(a, "translateX", 0.)?, number(a, "translateY", 0.)?);
                let (sx, sy) = (number(a, "scaleX", 1.)?, number(a, "scaleY", 1.)?);
                if ["pivotX", "pivotY", "rotation"]
                    .iter()
                    .any(|name| attr(a, name).is_some())
                {
                    return Err(InvalidData.into());
                }
                write!(
                    svg,
                    r#"<g transform="translate({x} {y}) scale({sx} {sy})">"#
                )
                .unwrap();
                depth += 1;
            }
            Event::End { name } if name == "group" && depth > 0 => {
                svg.push_str("</g>");
                depth -= 1;
            }
            Event::Start {
                name,
                attributes: a,
            } if name == "path" => {
                let Some(Value::Str(data)) = attr(a, "pathData") else {
                    return Err(InvalidData.into());
                };
                if !path_data(data) || attr(a, "strokeColor").is_some() {
                    return Err(InvalidData.into());
                }
                let fill = attr(a, "fillColor");
                if matches!(fill, Some(Value::Reference(_))) {
                    references += 1;
                    if references > 16 {
                        return Err(InvalidData.into());
                    }
                }
                let c = color(table, fill)?;
                let alpha = (c >> 24) as f32 / 255. * number(a, "fillAlpha", 1.)?;
                let rule = if matches!(attr(a, "fillType"), Some(Value::Int(1))) {
                    "evenodd"
                } else {
                    "nonzero"
                };
                write!(svg,r##"<path fill="#{:06x}" fill-opacity="{alpha}" fill-rule="{rule}" d="{data}"/>"##,c&0xffffff).unwrap();
                paths += 1;
            }
            Event::End { name } if matches!(name.as_str(), "path" | "vector") => {}
            _ => return Err(InvalidData.into()),
        }
        if svg.len() > 256 << 10 {
            return Err(InvalidData.into());
        }
    }
    if depth != 0 || paths == 0 {
        return Err(InvalidData.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let markup =
            String::from_utf8(vector(&[], &events, Some(&Background::Color(0xff204080))).unwrap())
                .unwrap();
        assert!(markup.contains("#204080"));
        assert!(markup.contains("#ff0000"));
        assert!(markup.contains("fill-opacity=\"0.50"));
        assert!(vector(&[], &events, Some(&Background::Color(0x00204080))).is_err());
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
            Background::Vector(layer)
        };
        let markup = vector(&[], &events, Some(&square(108))).unwrap();
        let markup = String::from_utf8(markup).unwrap();
        assert!(markup.find("#106d20").unwrap() < markup.find("#ff0000").unwrap());
        assert!(markup.contains(&format!("scale({})", 1236f32 / 108.)));
        assert_eq!(markup.matches("<g").count(), markup.matches("</g>").count());
        assert!(vector(&[], &events, Some(&square(100))).is_err());
        events.pop();
        assert!(vector(&[], &events, None).is_err());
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
