//! Canonical identity text for policy, admission and installation receipts.
//! This checks representation only. Authentication stays with each caller.

/// Match the exact spelling produced by integer Display without allocating.
pub(crate) fn matches_decimal(field: &str, expected: i64) -> bool {
    if expected == 0 {
        return field == "0";
    }
    let digits = field.strip_prefix('-').unwrap_or(field);
    !field.starts_with('+') && !digits.starts_with('0') && field.parse() == Ok(expected)
}

pub(crate) use crate::shared::algorithms::digest::{hex, hex_text};

/// Canonical lowercase UUID text. Version and variant depend on the issuer.
pub(crate) fn uuid_text(value: &[u8]) -> bool {
    if value.len() != 36 {
        return false;
    }
    let Ok(text) = std::str::from_utf8(value) else {
        return false;
    };
    let mut fields = text.split('-');
    [8, 4, 4, 4, 12]
        .into_iter()
        .all(|len| fields.next().is_some_and(|field| hex_text(field, len)))
        && fields.next().is_none()
}
