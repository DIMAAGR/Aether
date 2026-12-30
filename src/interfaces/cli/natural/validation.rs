//! Validation invariants shared by natural command translation and `explain`.

use std::ops::RangeInclusive;

/// What the Core accepts for a session that closes by itself.
pub(crate) const HOLD_SECONDS: RangeInclusive<u16> = 1..=300;
/// `PackageInstaller.PACKAGE_SOURCE_*` in Android 15.
pub(crate) const PACKAGE_SOURCES: RangeInclusive<i32> = 0..=5;

pub(crate) fn check_hold_seconds(seconds: u32) -> Result<u16, String> {
    u16::try_from(seconds)
        .ok()
        .filter(|seconds| HOLD_SECONDS.contains(seconds))
        .ok_or_else(|| {
            let (least, most) = (HOLD_SECONDS.start(), HOLD_SECONDS.end());
            format!("duration must be between {least} and {most} seconds (got {seconds})")
        })
}

pub(crate) fn check_tool_timeout(seconds: u32) -> Result<u32, String> {
    if (1..=3600).contains(&seconds) {
        Ok(seconds)
    } else {
        Err(format!(
            "timeout must be between 1 and 3600 seconds (got {seconds})"
        ))
    }
}

pub(crate) fn check_repeat(count: u32) -> Result<u16, String> {
    if (1..=u16::MAX as u32).contains(&count) {
        Ok(count as u16)
    } else {
        Err(format!("repeat count must be >= 1 (got {count})"))
    }
}

pub(crate) fn check_zoom(raw: &str) -> Result<u16, String> {
    let cleaned = raw.strip_suffix('%').unwrap_or(raw);
    let value: u16 = cleaned
        .parse()
        .map_err(|_| format!("invalid display zoom `{raw}` (expected 100%, 125%, 150%, or 200%)"))?;
    if aether::display::ZOOM_LEVELS.contains(&u32::from(value)) {
        Ok(value)
    } else {
        Err(format!(
            "unsupported display zoom `{value}%` (expected 100%, 125%, 150%, or 200%)"
        ))
    }
}

pub(crate) fn check_package_source(raw: &str) -> Result<i32, String> {
    let v: i32 = raw
        .parse()
        .map_err(|_| format!("invalid package source `{raw}` (expected 0..=5)"))?;
    if PACKAGE_SOURCES.contains(&v) {
        Ok(v)
    } else {
        Err(format!("package source out of range `{v}` (expected 0..=5)"))
    }
}

pub(crate) fn check_no_control(label: &str, value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err(format!("expected a non-empty {label}"));
    }
    if value.chars().any(char::is_control) {
        return Err(format!("{label} must not contain control characters"));
    }
    Ok(())
}

/// Ensures natural syntax never smuggles `--yes` or silent confirmation flags.
pub(crate) fn reject_implicit_yes(word: &str) -> Result<(), String> {
    if ["yes", "force", "auto-confirm", "silent", "silently", "unattended"]
        .iter()
        .any(|denied| word.eq_ignore_ascii_case(denied))
    {
        return Err(format!(
            "natural syntax never implies confirmation (`{word}`). Use explicit `--yes` or confirm interactively"
        ));
    }
    Ok(())
}
