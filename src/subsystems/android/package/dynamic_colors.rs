//! The colors SystemUI derives from the wallpaper. `ThemeOverlayController`
//! publishes them as a fabricated overlay of the framework, and every r1
//! device has it. Without it an app that follows the system palette reads the
//! placeholder values of framework-res, some with no contrast at all.
//!
//! The values are those the reference generates for its default wallpaper.
/// `ResourcesManager.overlayPathToIdmapPath` derives the second from the first.
pub(crate) const OVERLAY: &str = "/data/resource-cache/com.android.systemui-dynamic-AETH.frro";
pub(crate) const IDMAP: &str =
    "/data/resource-cache/data@resource-cache@com.android.systemui-dynamic-AETH.frro@idmap";
use crate::core::constants::android::apk::FRAMEWORK_RES_APK as TARGET;
/// Resource and color, in hexadecimal and in the order of the resources.
const COLORS: &str = include_str!("dynamic_colors.tsv");

const IDMAP_MAGIC: u32 = 0x504d_4449;
const IDMAP_VERSION: u32 = 9;
const FABRICATED_MAGIC: u32 = 0x4f52_5246;
const FABRICATED_VERSION: u32 = 3;
/// `PolicyFlags` PUBLIC | SYSTEM_PARTITION | SIGNATURE, as the reference.
const POLICIES: u32 = 0x13;
const INT_COLOR_ARGB8: u8 = 0x1c;
/// `ResTable_config` of any device: its size and nothing else.
const CONFIG_SIZE: u32 = 64;

fn colors() -> impl Iterator<Item = (u32, u32)> {
    COLORS.lines().map(|row| {
        let (id, color) = row.split_once(' ').expect("pinned color table");
        let hex = |text| u32::from_str_radix(text, 16).expect("pinned color table");
        (hex(id), hex(color))
    })
}

/// Only the header is read. The idmap has every value inline.
pub(crate) fn overlay() -> Vec<u8> {
    [FABRICATED_MAGIC, FABRICATED_VERSION, 0, 0]
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect()
}

/// `idmap2::BinaryStreamVisitor`, with inline entries only.
pub(crate) fn idmap() -> Vec<u8> {
    fn word(out: &mut Vec<u8>, value: u32) {
        out.extend(value.to_le_bytes());
    }
    fn text(out: &mut Vec<u8>, value: &str) {
        word(out, value.len() as u32);
        out.extend(value.as_bytes());
        out.resize(out.len().next_multiple_of(4), 0);
    }
    const ENTRY_BYTES: usize = 12;
    let count = COLORS.lines().count() as u32;
    let section = ENTRY_BYTES * count as usize;
    // The two checksums serve idmap2, which rewrites a stale file.
    let header = [IDMAP_MAGIC, IDMAP_VERSION, 0, 0, POLICIES, 1];
    let strings = [TARGET, OVERLAY, "dynamic", ""];
    let data = [0, count, count, 1, 0, 0];
    // An empty string pool: its length and header, no strings.
    let pool = [0x1c, 0x001c_0001, 0x1c, 0, 0, 0x100, 0x1c, 0];
    let words = header.len() + strings.len() + data.len() + pool.len();
    let padded = strings
        .iter()
        .map(|s| s.len().next_multiple_of(4))
        .sum::<usize>();
    let mut out = Vec::with_capacity(4 * words + padded + 2 * section + CONFIG_SIZE as usize);
    for value in header {
        word(&mut out, value);
    }
    for value in strings {
        text(&mut out, value);
    }
    for value in data {
        word(&mut out, value);
    }
    // The idmap stores all keys before the values. Reserve those slots
    // so each row can supply both fields without a second hex conversion.
    let keys = out.len();
    out.resize(keys + section, 0);
    for (index, (id, color)) in colors().enumerate() {
        let at = keys + ENTRY_BYTES * index;
        out[at..at + 4].copy_from_slice(&id.to_le_bytes());
        out[at + 4..at + 8].copy_from_slice(&(index as u32).to_le_bytes());
        out[at + 8..at + 12].copy_from_slice(&1u32.to_le_bytes());
        word(&mut out, 0);
        out.extend([8, 0, 0, INT_COLOR_ARGB8]);
        word(&mut out, color);
    }
    word(&mut out, CONFIG_SIZE);
    out.resize(out.len() + CONFIG_SIZE as usize - 4, 0);
    for value in pool {
        word(&mut out, value);
    }
    out
}

/// What a session publishes, readable by every app.
pub(crate) fn files() -> [(&'static str, Vec<u8>); 2] {
    [(OVERLAY, overlay()), (IDMAP, idmap())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_idmap_has_the_layout_of_the_reference() {
        let bytes = idmap();
        // The reference file has the same names, so the same length.
        assert_eq!(bytes.len(), 3672);
        assert_eq!(&bytes[..8], b"IDMP\x09\0\0\0");
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        assert_eq!(word(24), TARGET.len() as u32);
        assert_eq!(
            [144, 148, 152, 156, 160, 164].map(word),
            [0, 142, 142, 1, 0, 0]
        );
        // system_primary_container_light.
        assert_eq!([168, 172, 176].map(word), [0x0106_005e, 0, 1]);
        assert_eq!([1872, 1876, 1880].map(word), [0, 0x1c00_0008, 0xffda_e2ff]);
        assert_eq!(word(bytes.len() - 32), 28);
    }

    #[test]
    fn the_paths_follow_the_client_and_the_colors_are_ordered() {
        let derived = format!(
            "/data/resource-cache/{}@idmap",
            OVERLAY[1..].replace('/', "@")
        );
        assert_eq!(IDMAP, derived);
        assert_eq!(&overlay()[..4], b"FRRO");
        // The loader searches the entries by resource.
        let ids: Vec<_> = colors().map(|(id, _)| id).collect();
        assert!(ids.is_sorted_by(|a, b| a < b));
        assert!(colors().all(|(id, color)| id >> 16 == 0x0106 && color >> 24 != 0));
    }
}
