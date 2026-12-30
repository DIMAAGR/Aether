//! Syntax shared by SystemConfig and CompatChanges. The collectors decide
//! which fields a partition may contribute.

use crate::core::constants::units::MIB;

use std::collections::BTreeSet;
use std::io::{self, ErrorKind};

const MAX_DOCUMENT: usize = MIB as usize;

pub(super) fn invalid(what: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, what.into())
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Token {
    Start {
        name: String,
        attributes: Vec<(String, String)>,
        empty: bool,
    },
    End(String),
}

pub(super) fn unescape(value: &str) -> io::Result<String> {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let end = rest[at..]
            .find(';')
            .ok_or_else(|| invalid("unterminated entity"))?;
        let entity = &rest[at + 1..at + end];
        let decoded = match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ => {
                let code = if let Some(hex) = entity.strip_prefix("#x") {
                    u32::from_str_radix(hex, 16)
                } else if let Some(decimal) = entity.strip_prefix('#') {
                    decimal.parse()
                } else {
                    return Err(invalid(format!("entity &{entity};")));
                };
                code.ok()
                    .and_then(char::from_u32)
                    .ok_or_else(|| invalid(format!("entity &{entity};")))?
            }
        };
        out.push(decoded);
        rest = &rest[at + end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
}

fn tag(body: &str) -> io::Result<Token> {
    if let Some(name) = body.strip_prefix('/') {
        let name = name.trim_end();
        return if is_name(name) {
            Ok(Token::End(name.to_owned()))
        } else {
            Err(invalid("bad end tag"))
        };
    }
    let (body, empty) = match body.strip_suffix('/') {
        Some(body) => (body, true),
        None => (body, false),
    };
    let split = body
        .find(|c: char| c.is_ascii_whitespace())
        .unwrap_or(body.len());
    let name = &body[..split];
    if !is_name(name) {
        return Err(invalid("bad element name"));
    }
    let mut rest = body[split..].trim_start();
    // Keep short tags allocation-free beyond the token itself. Large tags
    // index only their tail, borrowing keys from the XML, not the growing Vec.
    const INLINE: usize = 8;
    let mut extra = BTreeSet::new();
    let mut attributes = Vec::new();
    while !rest.is_empty() {
        let eq = rest
            .find('=')
            .ok_or_else(|| invalid("attribute without value"))?;
        let key = rest[..eq].trim_end();
        if !is_name(key) {
            return Err(invalid("bad attribute name"));
        }
        let value = rest[eq + 1..].trim_start();
        let quote = value
            .chars()
            .next()
            .filter(|c| matches!(c, '"' | '\''))
            .ok_or_else(|| invalid("unquoted attribute"))?;
        let close = value[1..]
            .find(quote)
            .ok_or_else(|| invalid("unterminated attribute"))?;
        let raw = &value[1..1 + close];
        if raw.contains('<') {
            return Err(invalid("'<' in attribute"));
        }
        if attributes
            .iter()
            .take(INLINE)
            .any(|(k, _): &(String, String)| k == key)
            || (attributes.len() >= INLINE && !extra.insert(key))
        {
            return Err(invalid("duplicate attribute"));
        }
        attributes.push((key.to_owned(), unescape(raw)?));
        let after = &value[close + 2..];
        if !after.is_empty() && !after.starts_with(|c: char| c.is_ascii_whitespace()) {
            return Err(invalid("attributes must be separated"));
        }
        rest = after.trim_start();
    }
    Ok(Token::Start {
        name: name.to_owned(),
        attributes,
        empty,
    })
}

pub(super) fn tokens(text: &str) -> io::Result<Vec<Token>> {
    if text.len() > MAX_DOCUMENT {
        return Err(invalid("oversized configuration"));
    }
    let mut out = Vec::new();
    let mut rest = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut first = true;
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        if let Some(body) = rest.strip_prefix("<!--") {
            let end = body
                .find("-->")
                .ok_or_else(|| invalid("unterminated comment"))?;
            rest = &body[end + 3..];
        } else if let Some(body) = rest.strip_prefix("<?") {
            if !first || !body.starts_with("xml") {
                return Err(invalid("processing instruction"));
            }
            let end = body
                .find("?>")
                .ok_or_else(|| invalid("unterminated declaration"))?;
            rest = &body[end + 2..];
        } else if rest.starts_with("<!") {
            return Err(io::Error::new(
                ErrorKind::Unsupported,
                "document type or CDATA in a configuration",
            ));
        } else {
            let end = rest.find('>').ok_or_else(|| invalid("unterminated tag"))?;
            out.push(tag(rest[1..end].trim())?);
            rest = &rest[end + 1..];
        }
        first = false;
    }
    Ok(out)
}
