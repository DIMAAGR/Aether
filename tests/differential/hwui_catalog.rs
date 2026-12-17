//! Resolve only the ordered visual closure. Other profiles can legitimately
//! carry several versions of the same path in the shared image catalog.
use std::collections::HashMap;

pub(super) const CLOSURE: &str = include_str!("activity-hwui.lock");
const ART: &str = include_str!("../../src/subsystems/linux/arch/aarch64_darwin/art-images.tsv");
const WINDOW: &str = include_str!("window-manager-files.lock");

type Entry<'a> = (&'a str, &'a str, bool);

pub(super) fn selected() -> Result<Vec<Entry<'static>>, &'static str> {
    resolve(CLOSURE, ART, WINDOW)
}

fn resolve<'a>(
    closure: &'a str,
    art: &'a str,
    window: &str,
) -> Result<Vec<Entry<'a>>, &'static str> {
    let mut paths = HashMap::new();
    for name in closure.lines() {
        if paths.insert(name, (None, false)).is_some() {
            return Err("HWUI duplicado");
        }
    }
    for row in art.lines() {
        let mut fields = row.split_ascii_whitespace();
        if let Some(name) = fields.next_back()
            && let Some((pin, _)) = paths.get_mut(name)
        {
            let digest = fields.next().ok_or("HWUI sem hash")?;
            if pin.replace(digest).is_some() {
                return Err("HWUI com hash ambíguo");
            }
        }
    }
    for row in window.lines() {
        if let Some(name) = row
            .strip_prefix("file ")
            .and_then(|s| s.split_ascii_whitespace().next())
            && let Some((_, source)) = paths.get_mut(name)
        {
            *source = true;
        }
    }
    closure
        .lines()
        .map(|name| {
            let (pin, source) = paths[name];
            Ok((name, pin.ok_or("HWUI sem hash")?, source))
        })
        .collect()
}

#[cfg(test)]
pub(super) fn baseline() -> Vec<Entry<'static>> {
    CLOSURE
        .lines()
        .map(|guest| {
            let mut rows = ART
                .lines()
                .filter(|row| row.split_ascii_whitespace().last() == Some(guest));
            let pin = rows
                .next()
                .unwrap()
                .split_ascii_whitespace()
                .next()
                .unwrap();
            assert!(rows.next().is_none());
            let source = WINDOW.lines().any(|row| {
                row.starts_with("file ") && row.split_ascii_whitespace().nth(1) == Some(guest)
            });
            (guest, pin, source)
        })
        .collect()
}

#[test]
fn ordered_selection_matches_all_original_sources() {
    let entries = selected().unwrap();
    assert_eq!(entries.len(), 195);
    assert_eq!(entries, baseline());
    assert!(resolve("x", "a y", "").is_err());
    assert!(resolve("x", "a x\nb x", "").is_err());
    assert!(resolve("x\nx", "a x", "").is_err());
    assert_eq!(
        resolve("x", "a x\nb y\nc y", "dir x").unwrap(),
        [("x", "a", false)]
    );
}
