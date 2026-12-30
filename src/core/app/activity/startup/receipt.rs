//! Compare the first presentation with the worker and the complete
//! withdrawal protocol. Only the session owner may publish these marks.
use super::{invalid, io};
use crate::core::foundation::identity::matches_decimal;

pub(super) fn parse(pid: u32, broker: &str, preview: &str) -> io::Result<[i64; 6]> {
    let mut times = [0; 6];
    let same_pid = |field: &str| matches_decimal(field, i64::from(pid));
    for line in broker.lines().filter_map(|l| l.strip_prefix("startup ")) {
        let mut fields = line.split_ascii_whitespace();
        if !fields.next().is_some_and(same_pid) {
            return Err(invalid());
        }
        let name = fields.next().ok_or_else(invalid)?;
        let index = ["attach", "bind", "bound", "schedule"]
            .iter()
            .position(|&s| s == name)
            .ok_or_else(invalid)?;
        if times[index] != 0 {
            return Err(invalid());
        }
        times[index] = fields
            .next()
            .and_then(|v| v.parse().ok())
            .filter(|&n| n > 0)
            .ok_or_else(invalid)?;
        if fields.next().is_some() {
            return Err(invalid());
        }
    }
    let mut startup = None;
    // Keep only the first receipt, the three withdrawal events and one
    // overflow slot. An app can animate through idle and withdrawal.
    let mut first = None;
    let mut lifecycle = [None; 4];
    let mut slots = lifecycle.iter_mut();
    for line in preview.lines() {
        if let Some(mark) = line.strip_prefix("startup pid=") {
            if startup.replace(mark).is_some() {
                return Err(invalid());
            }
        } else if let Some(receipt) = line.strip_prefix("presented=") {
            first.get_or_insert(receipt);
        } else if line.starts_with("bench idle ") || matches!(line, "close sent" | "revoked") {
            if first.is_none() {
                return Err(invalid());
            }
            if let Some(slot) = slots.next() {
                *slot = Some(line);
            }
        }
    }
    let mut fields = startup.ok_or_else(invalid)?.split_ascii_whitespace();
    if !fields.next().is_some_and(same_pid) {
        return Err(invalid());
    }
    let mut value = |key: &str| {
        fields
            .next()
            .and_then(|s| s.strip_prefix(key)?.parse::<i64>().ok())
            .filter(|&n| n > 0)
            .ok_or_else(invalid)
    };
    let frame = value("frame=")?;
    times[4] = value("received=")?;
    times[5] = value("presented=")?;
    let receipt = first
        .and_then(|s| s.split_once(" time="))
        .ok_or_else(invalid)?;
    let [idle, close, revoked, extra] = lifecycle;
    match idle {
        Some("bench idle completed") => (),
        Some("bench idle interrupted") => {
            return Err(io::Error::other("bench · interação durante o repouso"));
        }
        _ => return Err(invalid()),
    }
    if close != Some("close sent") || revoked != Some("revoked") || extra.is_some() {
        return Err(invalid());
    }
    let time = receipt.1.parse::<f64>().map_err(|_| invalid())?;
    if fields.next().is_some()
        || frame >= 1 << 62
        || !matches_decimal(receipt.0, frame)
        || !time.is_finite()
        || times[5] != (time * 1e9) as i64
        || !preview.ends_with("revoked\n")
        || times.contains(&0)
        || !times.is_sorted()
    {
        return Err(invalid());
    }
    Ok(times)
}
