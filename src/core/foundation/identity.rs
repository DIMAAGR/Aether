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

pub(crate) use crate::shared::algorithms::digest::hex;
