//! Emit only local SVG shapes, with fixed limits on references and geometry.
use super::{Attribute, Event, Layer, Source, Value, attr, resolve};
use std::{
    fmt::Write,
    io::{self, ErrorKind::InvalidData},
};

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

pub(super) fn path_data(path: &str) -> bool {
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

pub(super) fn vector(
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

pub(super) fn base64(bytes: &[u8], text: &mut String) {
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
pub(super) fn gradient(
    table: &[u8],
    events: &[Event],
    id: &str,
    svg: &mut String,
) -> io::Result<()> {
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
        if svg.len() - start > super::super::apk_limits::MAX_VECTOR_SVG {
            return Err(InvalidData.into());
        }
    }
    if depth != 0 || paths == 0 {
        return Err(InvalidData.into());
    }
    Ok(())
}
