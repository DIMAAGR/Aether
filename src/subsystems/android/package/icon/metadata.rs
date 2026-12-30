//! A label request can stop before loading a drawable. Keep drawing errors
//! in the nested result so the caller can still use the application label.
use crate::core::constants::android::apk::{MANIFEST_ENTRY, RESOURCES_ENTRY};
use super::super::{
    MAX_ENTRY_SIZE, MAX_MANIFEST_SIZE, Manifest,
    axml::{self, Event, Value},
    manifest::{self, AndroidAttr},
};
use super::{Layer, Source, attr, resolve, vector::vector};
use crate::shared::codecs::zip::ZipArchive;
use std::io::{self, ErrorKind::InvalidData};

const ICON: AndroidAttr = AndroidAttr {
    name: "icon",
    id: 0x0101_0002,
};

pub(crate) fn launcher_metadata(apk: &[u8]) -> io::Result<(Option<String>, io::Result<Vec<u8>>)> {
    let archive = ZipArchive::parse(apk).map_err(|_| InvalidData)?;
    let entry = archive.find(MANIFEST_ENTRY).ok_or(InvalidData)?;
    let bytes = archive
        .read(entry, MAX_MANIFEST_SIZE)
        .map_err(|_| InvalidData)?;
    let manifest = manifest::parse(&bytes).map_err(|_| InvalidData)?;
    let (label, icon) = launcher_fields(&archive, &manifest, true)?;
    Ok((label, icon.ok_or(InvalidData)?))
}

/// A permissions query already validated this archive and parsed its
/// manifest. An absent icon means the caller did not ask for one. Keep a
/// decoding error separate so it cannot erase a usable application label.
pub(in super::super) fn launcher_fields(
    archive: &ZipArchive<'_>,
    manifest: &Manifest,
    icons: bool,
) -> io::Result<(Option<String>, Option<io::Result<Vec<u8>>>)> {
    let read = |name: &str, limit| {
        let entry = archive.find(name).ok_or(InvalidData)?;
        archive
            .read(entry, limit)
            .map_err(|_| io::Error::from(InvalidData))
    };
    let attrs = manifest
        .declared
        .application
        .as_deref()
        .ok_or(InvalidData)?;
    let value = manifest::find(
        attrs,
        AndroidAttr {
            name: "label",
            id: 0x0101_0001,
        },
    );
    // Only a reference or a requested drawable needs the resource table.
    // Return a literal label directly, even when the table is absent.
    let literal = match value {
        Some(Value::Str(text)) => Some(text.clone()),
        _ => None,
    };
    if !icons && !matches!(value, Some(Value::Reference(_))) {
        return Ok((literal, None));
    }
    let table = read(RESOURCES_ENTRY, MAX_ENTRY_SIZE);
    let label = match value {
        Some(Value::Reference(id)) => {
            table
                .as_ref()
                .ok()
                .and_then(|bytes| match resolve(bytes, *id) {
                    Ok(Value::Str(text)) => Some(text),
                    _ => None,
                })
        }
        _ => literal,
    };
    if !icons {
        return Ok((label, None));
    }
    // An unsupported drawable must not discard a valid application label.
    let icon = (|| {
        let table = table?;
        let resource = |id| resolve(&table, id);
        let Value::Str(path) = resource(reference(manifest::find(attrs, ICON))?)? else {
            return Err(InvalidData.into());
        };
        if !path.starts_with("res/") {
            return Err(InvalidData.into());
        }
        if path.ends_with(".png") {
            let bytes = read(&path, 4 << 20)?;
            check_png(&bytes)?;
            return Ok(bytes.into_owned());
        }
        let drawable = |path: &str| {
            if !path.starts_with("res/") || !path.ends_with(".xml") {
                return Err(io::Error::from(InvalidData));
            }
            axml::drawable(&read(path, 128 << 10)?).map_err(|_| io::Error::from(InvalidData))
        };
        let events = drawable(&path)?;
        let mut background = None;
        let mut foreground = None;
        if matches!(events.first(),Some(Event::Start{name,..}) if name=="adaptive-icon") {
            let layer = |tag: &str| {
                let value = events.iter().find_map(|e| match e {
                    Event::Start { name, attributes } if name == tag => {
                        attr(attributes, "drawable")
                    }
                    _ => None,
                });
                // A literal path is not a drawable reference. Resolve each
                // reference once, whether it names a color or an image.
                let resolved = match value {
                    Some(Value::Color(color)) => Value::Color(*color),
                    _ => resource(reference(value)?)?,
                };
                match resolved {
                    Value::Color(color) => Ok(Layer::Color(color)),
                    Value::Str(path) if path.starts_with("res/") && path.ends_with(".png") => {
                        let bytes = read(&path, 1 << 20)?;
                        check_png(&bytes)?;
                        Ok(Layer::Bitmap(bytes.into_owned()))
                    }
                    Value::Str(path) => Ok(Layer::Vector(drawable(&path)?)),
                    _ => Err(io::Error::from(InvalidData)),
                }
            };
            background = Some(layer("background")?);
            foreground = Some(layer("foreground")?);
        }
        let foreground = foreground.unwrap_or(Layer::Vector(events));
        let source = Source {
            table: &table,
            drawable: &drawable,
        };
        vector(&source, &foreground, background.as_ref())
    })();
    Ok((label, Some(icon)))
}

pub(super) fn check_png(bytes: &[u8]) -> io::Result<()> {
    if bytes.len() < 24 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR") {
        return Err(InvalidData.into());
    }
    for dimension in bytes[16..24].chunks_exact(4) {
        if !(1..=2048).contains(&u32::from_be_bytes(dimension.try_into().unwrap())) {
            return Err(InvalidData.into());
        }
    }
    Ok(())
}

fn reference(value: Option<&Value>) -> io::Result<u32> {
    match value {
        Some(Value::Reference(id)) => Ok(*id),
        _ => Err(InvalidData.into()),
    }
}
