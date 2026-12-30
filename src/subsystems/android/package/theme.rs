//! `ActivityInfo.isTranslucentOrFloating` of a declared theme: whether the
//! Activity below stays on screen. r1 `ActivityRecord` reads it from the
//! style in the resources of the app, never from the window.

use crate::core::constants::android::resources::{TYPE_INT_BOOLEAN, TYPE_REFERENCE};

use super::resource_table::{complex_entries, lookup};
use crate::shared::codecs::binary::little_endian::{u16_at, u32_at};

const WINDOW_IS_FLOATING: u32 = 0x0101_0057;
const WINDOW_IS_TRANSLUCENT: u32 = 0x0101_0058;
const SDK: u16 = 35;
const MAX_DEPTH: usize = 64;

/// The public styles of the r1 platform that say so on a phone, since a theme
/// often ends in one. Those `WhenLarge` do not.
const PLATFORM: [u32; 51] = [
    0x0103_000b, 0x0103_000f, 0x0103_0010, 0x0103_0011, 0x0103_0054, 0x0103_0055, 0x0103_0059,
    0x0103_005a, 0x0103_0061, 0x0103_0062, 0x0103_006f, 0x0103_0070, 0x0103_0071, 0x0103_0072,
    0x0103_0073, 0x0103_0074, 0x0103_0075, 0x0103_0076, 0x0103_007b, 0x0103_007c, 0x0103_007f,
    0x0103_012e, 0x0103_012f, 0x0103_0130, 0x0103_0131, 0x0103_0132, 0x0103_0133, 0x0103_0134,
    0x0103_0135, 0x0103_013a, 0x0103_013b, 0x0103_013e, 0x0103_0225, 0x0103_0226, 0x0103_0227,
    0x0103_0228, 0x0103_0229, 0x0103_022d, 0x0103_0232, 0x0103_0234, 0x0103_0239, 0x0103_023a,
    0x0103_023b, 0x0103_023c, 0x0103_023d, 0x0103_0245, 0x0103_0246, 0x0103_02d1, 0x0103_02d2,
    0x0103_02d6, 0x0103_02d7,
];

/// The version of a configuration qualified by nothing else. Night, size and
/// language are not matched: a theme that turns translucent with them keeps
/// the answer of its default.
fn version(config: &[u8]) -> Option<u16> {
    let plain = |bytes: &[u8]| bytes.iter().all(|b| *b == 0);
    let sdk = config.get(24..26).map_or(0, |b| u16_at(b, 0));
    (plain(config.get(4..24)?) && plain(config.get(28..).unwrap_or(&[])) && sdk <= SDK)
        .then_some(sdk)
}

fn boolean(table: &[u8], mut kind: u8, mut data: u32) -> Option<bool> {
    for _ in 0..8 {
        match kind {
            TYPE_INT_BOOLEAN => return Some(data != 0),
            TYPE_REFERENCE => {
                let mut best: Option<(u16, u8, u32)> = None;
                lookup(table, data, |config, kind, data| {
                    if let Some(sdk) = version(config)
                        && best.is_none_or(|(other, ..)| sdk >= other)
                    {
                        best = Some((sdk, kind, data));
                    }
                    Ok(())
                })
                .ok()?;
                (_, kind, data) = best?;
            }
            _ => return None,
        }
    }
    None
}

/// Whether the Activity with `theme` leaves the one below visible. A style
/// that cannot be read does not, like the default of the attribute.
pub(super) fn see_through(table: &[u8], theme: u32) -> bool {
    let mut style = theme;
    let (mut floating, mut translucent) = (None, None);
    for _ in 0..MAX_DEPTH {
        if style >> 24 == 1 {
            // It does not say which, and what the app set itself prevails.
            return floating == Some(true)
                || translucent == Some(true)
                || (floating.is_none() || translucent.is_none()) && PLATFORM.contains(&style);
        }
        let mut best: Option<(u16, u32, [Option<(u8, u32)>; 2])> = None;
        let read = complex_entries(table, style, |config, parent, map| {
            if let Some(sdk) = version(config)
                && best.as_ref().is_none_or(|(other, ..)| sdk >= *other)
            {
                let value = |name| {
                    (map.chunks_exact(12))
                        .find(|item| u32_at(item, 0) == name)
                        .map(|item| (item[7], u32_at(item, 8)))
                };
                let values = [value(WINDOW_IS_FLOATING), value(WINDOW_IS_TRANSLUCENT)];
                best = Some((sdk, parent, values));
            }
            Ok(())
        });
        let (Ok(_), Some((_, parent, values))) = (read, best) else {
            break;
        };
        for (slot, value) in [&mut floating, &mut translucent].into_iter().zip(values) {
            if slot.is_none()
                && let Some((kind, data)) = value
            {
                *slot = Some(boolean(table, kind, data).unwrap_or(false));
            }
        }
        if floating.is_some() && translucent.is_some() || parent == 0 {
            break;
        }
        style = parent;
    }
    floating == Some(true) || translucent == Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(kind: u16, header: usize, mut data: Vec<u8>) -> Vec<u8> {
        let size = data.len() as u32;
        data[..2].copy_from_slice(&kind.to_le_bytes());
        data[2..4].copy_from_slice(&(header as u16).to_le_bytes());
        data[4..8].copy_from_slice(&size.to_le_bytes());
        data
    }

    /// Styles of type 1, entries from 0, all in the configuration `sdk`.
    fn styles(sdk: u16, night: bool, items: &[(u32, &[(u32, u8, u32)])]) -> Vec<u8> {
        const HEADER: usize = 20 + 64;
        let mut offsets = Vec::new();
        let mut entries: Vec<u8> = Vec::new();
        for (parent, values) in items {
            offsets.extend((entries.len() as u32).to_le_bytes());
            for word in [16 | 1 << 16, 0, *parent, values.len() as u32] {
                entries.extend(word.to_le_bytes());
            }
            for (name, kind, data) in *values {
                entries.extend(name.to_le_bytes());
                entries.extend([8, 0, 0, *kind]);
                entries.extend(data.to_le_bytes());
            }
        }
        let mut ty = vec![0; HEADER];
        ty[8] = 1;
        ty[12..16].copy_from_slice(&(items.len() as u32).to_le_bytes());
        ty[16..20].copy_from_slice(&((HEADER + offsets.len()) as u32).to_le_bytes());
        ty[20..24].copy_from_slice(&64u32.to_le_bytes());
        ty[20 + 24..20 + 26].copy_from_slice(&sdk.to_le_bytes());
        // `uiMode` is the second byte of the screen configuration.
        ty[20 + 29] = if night { 0x20 } else { 0 };
        ty.extend(offsets);
        ty.extend(entries);
        chunk(0x0201, HEADER, ty)
    }

    fn table(types: &[Vec<u8>]) -> Vec<u8> {
        let mut pool = vec![0; 28];
        pool[20..24].copy_from_slice(&28u32.to_le_bytes());
        let mut package = vec![0; 288];
        package[8] = 0x7f;
        types.iter().for_each(|ty| package.extend(ty));
        let mut table = vec![0; 12];
        table[8] = 1;
        table.extend(chunk(1, 28, pool));
        table.extend(chunk(0x0200, 288, package));
        chunk(2, 12, table)
    }

    const TRUE: (u8, u32) = (TYPE_INT_BOOLEAN, u32::MAX);
    const FALSE: (u8, u32) = (TYPE_INT_BOOLEAN, 0);
    fn set(name: u32, (kind, data): (u8, u32)) -> (u32, u8, u32) {
        (name, kind, data)
    }

    #[test]
    fn a_theme_is_see_through_by_itself_or_by_a_parent_until_it_says_otherwise() {
        let clear = [set(WINDOW_IS_TRANSLUCENT, TRUE)];
        let solid = [set(WINDOW_IS_TRANSLUCENT, FALSE)];
        let floats = [set(WINDOW_IS_FLOATING, TRUE)];
        let both = [set(WINDOW_IS_FLOATING, FALSE), set(WINDOW_IS_TRANSLUCENT, FALSE)];
        let table = table(&[styles(0, false, &[
            (0, &clear),
            (0x7f01_0000, &[]),
            (0x7f01_0000, &solid),
            (0x0103_0128, &floats),
            (0x0103_000f, &[]),
            (0x0103_000f, &both),
            (0x0103_0128, &[]),
            (0x7f01_0007, &[]),
        ])]);
        let read = |entry: u32| see_through(&table, 0x7f01_0000 | entry);
        assert_eq!(
            [0, 1, 2, 3, 4, 5, 6, 7].map(read),
            [true, true, false, true, true, false, false, false]
        );
        assert!(!read(99));
        assert!(see_through(&table, 0x0103_0010) && !see_through(&table, 0x0103_0128));
        for end in 0..table.len() {
            see_through(&table[..end], 0x7f01_0001);
        }
    }

    #[test]
    fn the_newest_version_wins_and_other_qualifiers_do_not_count() {
        let clear = [set(WINDOW_IS_TRANSLUCENT, TRUE)];
        let solid = [set(WINDOW_IS_TRANSLUCENT, FALSE)];
        let one = |sdk, night, item: &[_]| styles(sdk, night, &[(0, item)]);
        let read = |types: &[Vec<u8>]| see_through(&table(types), 0x7f01_0000);
        assert!(read(&[one(0, false, &solid), one(21, false, &clear)]));
        assert!(!read(&[one(21, false, &solid), one(0, false, &clear)]));
        assert!(read(&[one(0, false, &clear), one(36, false, &solid)]));
        assert!(!read(&[one(0, false, &solid), one(0, true, &clear)]));
    }
}
