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

const ICON: AndroidAttr = AndroidAttr {
    name: "icon",
    id: 0x0101_0002,
};

pub(crate) fn launcher_metadata(apk: &[u8]) -> io::Result<(Option<String>, io::Result<Vec<u8>>)> {
    let archive = ZipArchive::parse(apk).map_err(|_| InvalidData)?;
    let entry = archive.find("AndroidManifest.xml").ok_or(InvalidData)?;
    let bytes = archive
        .read(entry, MAX_MANIFEST_SIZE)
        .map_err(|_| InvalidData)?;
    let manifest = manifest::parse(&bytes).map_err(|_| InvalidData)?;
    let (label, icon) = launcher_fields(&archive, &manifest, true)?;
    Ok((label, icon.ok_or(InvalidData)?))
}

/// A permissions query already validated this archive and parsed its
/// manifest. An absent icon means the caller did not ask for one. Keep a
/// decoding error separate so it cannot erase a usable application label.
pub(super) fn launcher_fields(
    archive: &ZipArchive<'_>,
    manifest: &super::Manifest,
    icons: bool,
) -> io::Result<(Option<String>, Option<io::Result<Vec<u8>>>)> {
    let read = |name: &str, limit| {
        let entry = archive.find(name).ok_or(InvalidData)?;
        archive
            .read(entry, limit)
            .map_err(|_| io::Error::from(InvalidData))
    };
    let attrs = manifest
        .declared
        .application
        .as_deref()
        .ok_or(InvalidData)?;
    let value = manifest::find(
        attrs,
        AndroidAttr {
            name: "label",
            id: 0x0101_0001,
        },
    );
    // Only a reference or a requested drawable needs the resource table.
    // Return a literal label directly, even when the table is absent.
    let literal = match value {
        Some(Value::Str(text)) => Some(text.clone()),
        _ => None,
    };
    if !icons && !matches!(value, Some(Value::Reference(_))) {
        return Ok((literal, None));
    }
    let table = read("resources.arsc", MAX_ENTRY_SIZE);
    let label = match value {
        Some(Value::Reference(id)) => {
            table
                .as_ref()
                .ok()
                .and_then(|bytes| match resolve(bytes, *id) {
                    Ok(Value::Str(text)) => Some(text),
                    _ => None,
                })
        }
        _ => literal,
    };
    if !icons {
        return Ok((label, None));
    }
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
        let events = drawable(&path)?;
        let mut background = None;
        let mut foreground = None;
        if matches!(events.first(),Some(Event::Start{name,..}) if name=="adaptive-icon") {
            let layer = |tag: &str| {
                let value = events.iter().find_map(|e| match e {
                    Event::Start { name, attributes } if name == tag => {
                        attr(attributes, "drawable")
                    }
                    _ => None,
                });
                // A literal path is not a drawable reference. Resolve each
                // reference once, whether it names a color or an image.
                let resolved = match value {
                    Some(Value::Color(color)) => Value::Color(*color),
                    _ => resource(reference(value)?)?,
                };
                match resolved {
                    Value::Color(color) => Ok(Layer::Color(color)),
                    Value::Str(path) if path.starts_with("res/") && path.ends_with(".png") => {
                        let bytes = read(&path, 1 << 20)?;
                        check_png(&bytes)?;
                        Ok(Layer::Bitmap(bytes.into_owned()))
                    }
                    Value::Str(path) => Ok(Layer::Vector(drawable(&path)?)),
                    _ => Err(io::Error::from(InvalidData)),
                }
            };
            background = Some(layer("background")?);
            foreground = Some(layer("foreground")?);
        }
        let foreground = foreground.unwrap_or(Layer::Vector(events));
        let source = Source {
            table: &table,
            drawable: &drawable,
        };
        vector(&source, &foreground, background.as_ref())
    })();
    Ok((label, Some(icon)))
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

fn vector(
    source: &Source<'_>,
    foreground: &Layer,
    background: Option<&Layer>,
) -> io::Result<Vec<u8>> {
    let mut svg = String::from(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1024" height="1024" viewBox="0 0 1024 1024">"#,
    );
    if let Some(background) = background {
        if matches!(background, Layer::Color(c) if c >> 24 != 255) {
            return Err(InvalidData.into());
        }
        // AdaptiveIconDrawable shows the center 72dp of 108dp layers.
        svg.push_str(r#"<defs><clipPath id="mask"><rect x="100" y="100" width="824" height="824" rx="184"/></clipPath></defs><g clip-path="url(#mask)">"#);
        for layer in [background, foreground] {
            svg.push_str(r#"<g transform="translate(-106 -106)">"#);
            draw(source, layer, 1236.0, &mut svg)?;
            svg.push_str("</g>");
        }
        svg.push_str("</g>");
    } else {
        draw(source, foreground, 1024.0, &mut svg)?;
    }
    svg.push_str("</svg>");
    Ok(svg.into_bytes())
}

/// One layer over a square of this side.
fn draw(source: &Source<'_>, layer: &Layer, side: f32, svg: &mut String) -> io::Result<()> {
    match layer {
        Layer::Color(c) => {
            let (color, opacity) = (c & 0xffffff, (c >> 24) as f32 / 255.);
            write!(
                svg,
                r##"<rect width="{side}" height="{side}" fill="#{color:06x}" fill-opacity="{opacity}"/>"##
            )
            .unwrap();
        }
        Layer::Vector(events) => {
            write!(
                svg,
                r#"<g transform="scale({})">"#,
                side / viewport(events)?
            )
            .unwrap();
            paths(source, events, svg)?;
            svg.push_str("</g>");
        }
        Layer::Bitmap(bytes) => {
            write!(
                svg,
                r#"<image width="{side}" height="{side}" xlink:href="data:image/png;base64,"#
            )
            .unwrap();
            base64(bytes, svg);
            svg.push_str(r#""/>"#);
        }
    }
    Ok(())
}

fn base64(bytes: &[u8], text: &mut String) {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    for group in bytes.chunks(3) {
        let mut word = [0; 4];
        word[1..=group.len()].copy_from_slice(group);
        let word = u32::from_be_bytes(word);
        for digit in 0..4 {
            text.push(if digit <= group.len() {
                char::from(DIGITS[(word >> (18 - 6 * digit) & 63) as usize])
            } else {
                '='
            });
        }
    }
}

/// The `fill` or `stroke` of a path, as attributes. A gradient is defined
/// before the path that uses it.
fn paint(
    source: &Source<'_>,
    value: Option<&Value>,
    alpha: f32,
    kind: &str,
    svg: &mut String,
) -> io::Result<String> {
    let resolved = match value {
        None => return Ok(format!(r#" {kind}="none""#)),
        Some(Value::Reference(id)) => resolve(source.table, *id)?,
        Some(value) => value.clone(),
    };
    match resolved {
        Value::Color(c) if c >> 24 == 0 => Ok(format!(r#" {kind}="none""#)),
        Value::Color(c) => {
            let opacity = (c >> 24) as f32 / 255. * alpha;
            let color = c & 0xffffff;
            Ok(format!(
                r##" {kind}="#{color:06x}" {kind}-opacity="{opacity}""##
            ))
        }
        Value::Str(path) => {
            // The length is new for each one: this one adds to it.
            let id = format!("g{}", svg.len());
            gradient(source.table, &(source.drawable)(&path)?, &id, svg)?;
            Ok(format!(r#" {kind}="url(#{id})" {kind}-opacity="{alpha}""#))
        }
        _ => Err(InvalidData.into()),
    }
}

/// `GradientColor`, linear or radial, in the units of the viewport.
fn gradient(table: &[u8], events: &[Event], id: &str, svg: &mut String) -> io::Result<()> {
    let Some(Event::Start { name, attributes }) = events.first() else {
        return Err(InvalidData.into());
    };
    if name != "gradient" {
        return Err(InvalidData.into());
    }
    let at = |name| number(attributes, name, 0.);
    let spread = match attr(attributes, "tileMode") {
        None | Some(Value::Int(-1 | 0)) => "pad",
        Some(Value::Int(1)) => "repeat",
        Some(Value::Int(2)) => "reflect",
        _ => return Err(InvalidData.into()),
    };
    let common = format!(r#"id="{id}" gradientUnits="userSpaceOnUse" spreadMethod="{spread}""#);
    let tag = match attr(attributes, "type") {
        None | Some(Value::Int(0)) => {
            let (x1, y1, x2, y2) = (at("startX")?, at("startY")?, at("endX")?, at("endY")?);
            write!(
                svg,
                r#"<defs><linearGradient {common} x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}">"#
            )
            .unwrap();
            "linearGradient"
        }
        Some(Value::Int(1)) => {
            let (x, y, radius) = (at("centerX")?, at("centerY")?, at("gradientRadius")?);
            write!(
                svg,
                r#"<defs><radialGradient {common} cx="{x}" cy="{y}" r="{radius}">"#
            )
            .unwrap();
            "radialGradient"
        }
        _ => return Err(InvalidData.into()),
    };
    let mut stops = Vec::new();
    for event in &events[1..] {
        if let Event::Start { name, attributes } = event {
            if name != "item" || stops.len() == 16 {
                return Err(InvalidData.into());
            }
            let color = color(table, attr(attributes, "color"))?;
            stops.push((number(attributes, "offset", 0.)?, color));
        }
    }
    // The items win over the colors of the gradient itself.
    if stops.is_empty() {
        for (offset, name) in [(0., "startColor"), (0.5, "centerColor"), (1., "endColor")] {
            if let Some(value) = attr(attributes, name) {
                stops.push((offset, color(table, Some(value))?));
            }
        }
    }
    if stops.is_empty() {
        return Err(InvalidData.into());
    }
    for (offset, color) in stops {
        let opacity = (color >> 24) as f32 / 255.;
        let color = color & 0xffffff;
        write!(
            svg,
            r##"<stop offset="{offset}" stop-color="#{color:06x}" stop-opacity="{opacity}"/>"##
        )
        .unwrap();
    }
    write!(svg, "</{tag}></defs>").unwrap();
    Ok(())
}

/// The contents of a vector drawable whose `viewport` was checked.
fn paths(source: &Source<'_>, events: &[Event], svg: &mut String) -> io::Result<()> {
    let start = svg.len();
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
                let (px, py) = (number(a, "pivotX", 0.)?, number(a, "pivotY", 0.)?);
                let rotation = number(a, "rotation", 0.)?;
                let (x, y) = (x + px, y + py);
                write!(
                    svg,
                    r#"<g transform="translate({x} {y}) rotate({rotation}) scale({sx} {sy}) translate({} {})">"#,
                    -px, -py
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
                if !path_data(data) {
                    return Err(InvalidData.into());
                }
                // Charge both references before resolving either paint.
                let fill = attr(a, "fillColor");
                let stroke = attr(a, "strokeColor");
                for value in [fill, stroke] {
                    references += usize::from(matches!(value, Some(Value::Reference(_))));
                }
                if references > 32 {
                    return Err(InvalidData.into());
                }
                let fill = paint(source, fill, number(a, "fillAlpha", 1.)?, "fill", svg)?;
                let stroke = paint(source, stroke, number(a, "strokeAlpha", 1.)?, "stroke", svg)?;
                let rule = if matches!(attr(a, "fillType"), Some(Value::Int(1))) {
                    "evenodd"
                } else {
                    "nonzero"
                };
                write!(svg, r#"<path{fill}{stroke} fill-rule="{rule}""#).unwrap();
                if !stroke.contains("none") {
                    let choice = |name, options: [&'static str; 3]| match attr(a, name) {
                        None => Ok(options[0]),
                        Some(Value::Int(n @ 0..=2)) => Ok(options[*n as usize]),
                        _ => Err(io::Error::from(InvalidData)),
                    };
                    write!(
                        svg,
                        r#" stroke-width="{}" stroke-miterlimit="{}" stroke-linecap="{}" stroke-linejoin="{}""#,
                        number(a, "strokeWidth", 0.)?,
                        number(a, "strokeMiterLimit", 4.)?,
                        choice("strokeLineCap", ["butt", "round", "square"])?,
                        choice("strokeLineJoin", ["miter", "round", "bevel"])?,
                    )
                    .unwrap();
                }
                write!(svg, r#" d="{data}"/>"#).unwrap();
                paths += 1;
            }
            Event::End { name } if matches!(name.as_str(), "path" | "vector") => {}
            _ => return Err(InvalidData.into()),
        }
        if svg.len() - start > 256 << 10 {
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
