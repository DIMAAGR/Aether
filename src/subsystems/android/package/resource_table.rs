//! Bounded simple entries shared by the LocaleConfig and icon readers.
//! Configuration selection remains with each caller.
use super::axml::{self, StringPool};
use crate::shared::codecs::binary::little_endian::{u16_at, u32_at};
use std::io::{self, ErrorKind::InvalidData};

fn chunk<'a>(input: &mut &'a [u8]) -> io::Result<(u16, usize, &'a [u8])> {
    let (kind, header, size) =
        axml::chunk_header(input, 0, input.len()).map_err(|_| InvalidData)?;
    let (bytes, tail) = input.split_at(size);
    *input = tail;
    Ok((kind, header, bytes))
}

pub(super) fn lookup(
    bytes: &[u8],
    resource: u32,
    mut visit: impl FnMut(&[u8], u8, u32) -> io::Result<()>,
) -> io::Result<StringPool<'_>> {
    types(bytes, resource, |ty, header| {
        match entry_value(ty, header, resource as u16)? {
            Some((kind, value)) => visit(&ty[20..header], kind, value),
            None => Ok(()),
        }
    })
}

/// The parent and the `ResTable_map` items of a style, by configuration.
pub(super) fn complex_entries(
    bytes: &[u8],
    resource: u32,
    mut visit: impl FnMut(&[u8], u32, &[u8]) -> io::Result<()>,
) -> io::Result<StringPool<'_>> {
    types(bytes, resource, |ty, header| {
        let Some(entry) = entry(ty, header, resource as u16)? else {
            return Ok(());
        };
        if entry.len() < 16 || u16_at(entry, 0) != 16 || u16_at(entry, 2) & 9 != 1 {
            return Err(InvalidData.into());
        }
        let map = (u32_at(entry, 12) as usize)
            .checked_mul(12)
            .and_then(|size| entry[16..].get(..size))
            .ok_or(InvalidData)?;
        visit(&ty[20..header], u32_at(entry, 8), map)
    })
}

/// A string, or an array of them, that no configuration changes.
pub(super) fn strings(bytes: &[u8], resource: u32) -> Option<Vec<String>> {
    use crate::core::constants::android::resources::TYPE_STRING;
    let plain = |config: &[u8]| config[4..].iter().all(|b| *b == 0);
    let mut found = Vec::new();
    let simple = lookup(bytes, resource, |config, kind, data| {
        found.push((plain(config), vec![(kind, data)]));
        Ok(())
    });
    let pool = simple.or_else(|_| {
        found.clear();
        complex_entries(bytes, resource, |config, _, map| {
            let items = map.chunks_exact(12).map(|item| (item[7], u32_at(item, 8)));
            found.push((plain(config), items.collect()));
            Ok(())
        })
    });
    let (Ok(pool), [(true, items)]) = (pool, &found[..]) else {
        return None;
    };
    (items.iter())
        .map(|&(kind, data)| (kind == TYPE_STRING).then(|| pool.get(data).ok())?)
        .collect()
}

fn types(
    mut bytes: &[u8],
    resource: u32,
    mut visit: impl FnMut(&[u8], usize) -> io::Result<()>,
) -> io::Result<StringPool<'_>> {
    let (kind, header, table) = chunk(&mut bytes)?;
    if kind != 2 || header < 12 || !bytes.is_empty() || u32_at(table, 8) != 1 {
        return Err(InvalidData.into());
    }
    let mut children = &table[header..];
    let (1, header, strings) = chunk(&mut children)? else {
        return Err(InvalidData.into());
    };
    let pool = StringPool::parse(strings, header).map_err(|_| InvalidData)?;
    let (0x0200, header, package) = chunk(&mut children)? else {
        return Err(InvalidData.into());
    };
    if header < 284 || !children.is_empty() || u32_at(package, 8) != resource >> 24 {
        return Err(InvalidData.into());
    }
    let offset = if header >= 288 {
        u32_at(package, 284)
    } else {
        0
    };
    let type_id = ((resource >> 16) & 0xff)
        .checked_sub(offset)
        .filter(|id| *id != 0)
        .ok_or(InvalidData)?;
    let mut contents = &package[header..];
    while !contents.is_empty() {
        let (kind, header, ty) = chunk(&mut contents)?;
        if kind != 0x0201 {
            continue;
        }
        if header < 24 {
            return Err(InvalidData.into());
        }
        if ty[8] as u32 != type_id {
            continue;
        }
        visit(ty, header)?;
    }
    Ok(pool)
}

// ResTable_type. Dense 32-bit offsets are bytes. Dense 16-bit and
// sparse offsets count four-byte words, relative to entriesStart.
fn entry(ty: &[u8], header: usize, key: u16) -> io::Result<Option<&[u8]>> {
    let count = u32_at(ty, 12) as usize;
    let start = u32_at(ty, 16) as usize;
    let flags = ty[9];
    let stride = if flags == 2 { 2 } else { 4 };
    let offsets = ty.get(header..start).ok_or(InvalidData)?;
    if count > 65536
        || count * stride > offsets.len()
        || start % 4 != 0
        || u32_at(ty, 20) as usize != header - 20
    {
        return Err(InvalidData.into());
    }
    let key_at = key as usize;
    let offset = match flags {
        1 => {
            let mut found = None;
            let mut previous = None;
            for pair in offsets[..count * 4].chunks_exact(4) {
                let id = u16_at(pair, 0);
                if previous.is_some_and(|p| p >= id) {
                    return Err(InvalidData.into());
                }
                previous = Some(id);
                if id == key {
                    found = Some(u16_at(pair, 2) as usize * 4);
                }
            }
            found
        }
        0 | 2 if key_at >= count => None,
        0 => {
            let value = u32_at(offsets, key_at * 4);
            (value != u32::MAX).then_some(value as usize)
        }
        2 => {
            let value = u16_at(offsets, key_at * 2);
            (value != u16::MAX).then_some(value as usize * 4)
        }
        _ => return Err(InvalidData.into()),
    };
    let Some(offset) = offset else {
        return Ok(None);
    };
    let entry = ty[start..]
        .get(offset..)
        .filter(|s| s.len() >= 8 && offset % 4 == 0)
        .ok_or(InvalidData)?;
    Ok(Some(entry))
}

pub(super) fn entry_value(ty: &[u8], header: usize, key: u16) -> io::Result<Option<(u8, u32)>> {
    let Some(entry) = entry(ty, header, key)? else {
        return Ok(None);
    };
    let flags = u16_at(entry, 2);
    if flags & 1 != 0 {
        return Err(InvalidData.into());
    }
    if flags & 8 != 0 {
        return Ok(Some(((flags >> 8) as u8, u32_at(entry, 4))));
    }
    if entry.len() < 16 || u16_at(entry, 0) != 8 || u16_at(entry, 8) != 8 {
        return Err(InvalidData.into());
    }
    Ok(Some((entry[11], u32_at(entry, 12))))
}
