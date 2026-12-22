//! r1 `Intent.writeToParcel` for launcher and provider queries:
//! action, type, identifier, flags, package, component and categories.
//! Only private Activity delivery may relay an opaque extras Bundle.
//! Data URIs, source bounds, selectors, clip data and original
//! intents are refused as unsupported rather than skipped.
use crate::subsystems::android::binder::{
    bundle,
    wire::{Reader, Writer},
};
use std::io::{self, ErrorKind};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Intent {
    pub(crate) action: Option<String>,
    pub(crate) mime_type: Option<String>,
    pub(crate) identifier: Option<String>,
    pub(crate) flags: i32,
    pub(crate) extended_flags: i32,
    pub(crate) package: Option<String>,
    /// `ComponentName`: package and class.
    pub(crate) component: Option<(String, String)>,
    /// `mCategories`, an `ArraySet`: written in `String.hashCode` order.
    pub(crate) categories: Vec<String>,
    pub(crate) content_user_hint: i32,
    pub(crate) extras: Option<bundle::PrivateExtras>,
}

fn unsupported() -> io::Error {
    ErrorKind::Unsupported.into()
}

fn none(reader: &mut Reader<'_>, absent: i32) -> io::Result<()> {
    if reader.i32()? != absent {
        return Err(unsupported());
    }
    Ok(())
}

impl Intent {
    pub(crate) fn read(reader: &mut Reader<'_>) -> io::Result<Self> {
        let intent = Self::read_fields(reader)?;
        none(reader, -1)?; // extras
        none(reader, 0)?; // originalIntent
        Ok(intent)
    }

    #[cfg(test)]
    pub(crate) fn read_private(reader: &mut Reader<'_>) -> io::Result<Self> {
        let mut intent = Self::read_fields(reader)?;
        intent.extras = bundle::PrivateExtras::read(reader)?;
        none(reader, 0)?;
        Ok(intent)
    }

    /// Only the Activity authority may distinguish external VIEW requests
    /// from same-process delivery. Never relay a data URI as an empty intent.
    pub(crate) fn read_activity(reader: &mut Reader<'_>) -> io::Result<(Self, Option<String>)> {
        let action = reader.string8()?;
        let tag = reader.i32()?;
        #[cfg(feature = "counter-audit")]
        if tag != 0 {
            let operation = match action.as_deref() {
                Some("android.intent.action.VIEW") => "view",
                Some("android.settings.APP_LOCALE_SETTINGS") => "app locale",
                Some("android.settings.APPLICATION_DETAILS_SETTINGS") => "app details",
                _ => "other",
            };
            eprintln!("intent: action={operation} URI tag={tag}");
        }
        let data = match tag {
            0 => None,
            2 if action.as_deref() == Some("android.settings.APP_LOCALE_SETTINGS") => Some(
                reader
                    .string8()?
                    .filter(|uri| uri.starts_with("package:") && uri.len() <= 263)
                    .ok_or_else(unsupported)?,
            ),
            1 | 3 if action.as_deref() == Some("android.intent.action.VIEW") => {
                let value = reader.string8()?.ok_or_else(unsupported)?;
                if value.len() > 4095 {
                    return Err(unsupported());
                }
                Some(value)
            }
            _ => return Err(unsupported()),
        };
        let mut intent = Self::read_tail(reader, action)?;
        if data.is_some() {
            none(reader, -1)?; // no extras, grants or nested parcelables
        } else {
            intent.extras = bundle::PrivateExtras::read(reader)?;
        }
        none(reader, 0)?;
        Ok((intent, data))
    }

    /// The Intent of a `PendingIntent`, only compared. The URI, in any form,
    /// stays apart and is never relayed.
    pub(crate) fn read_pending(reader: &mut Reader<'_>) -> io::Result<(Self, Option<String>)> {
        let action = reader.string8()?;
        let data = match reader.i32()? {
            0 => None,
            1..=3 => Some(reader.string8()?.ok_or_else(unsupported)?),
            _ => return Err(ErrorKind::InvalidData.into()),
        };
        let mut intent = Self::read_tail(reader, action)?;
        intent.extras = bundle::PrivateExtras::read(reader)?;
        none(reader, 0)?;
        Ok((intent, data))
    }

    fn read_fields(reader: &mut Reader<'_>) -> io::Result<Self> {
        let action = reader.string8()?;
        none(reader, 0)?;
        Self::read_tail(reader, action)
    }

    fn read_tail(reader: &mut Reader<'_>, action: Option<String>) -> io::Result<Self> {
        let mime_type = reader.string8()?;
        let identifier = reader.string8()?;
        let flags = reader.i32()?;
        let extended_flags = reader.i32()?;
        let package = reader.string8()?;
        let component = match reader.nullable_string()? {
            None => None,
            Some(package) => Some((package, reader.string()?)),
        };
        none(reader, 0)?; // sourceBounds
        let count = reader.i32()?;
        if !(0..=64).contains(&count) {
            return Err(ErrorKind::InvalidData.into());
        }
        let categories = (0..count)
            .map(|_| {
                reader
                    .string8()?
                    .ok_or_else(|| ErrorKind::InvalidData.into())
            })
            .collect::<io::Result<_>>()?;
        none(reader, 0)?; // selector
        none(reader, 0)?; // clipData
        let content_user_hint = reader.i32()?;
        Ok(Self {
            extras: None,
            action,
            mime_type,
            identifier,
            flags,
            extended_flags,
            package,
            component,
            categories,
            content_user_hint,
        })
    }

    pub(crate) fn write(&self, writer: &mut Writer) {
        writer.string8(self.action.as_deref());
        writer.i32(0);
        writer.string8(self.mime_type.as_deref());
        writer.string8(self.identifier.as_deref());
        writer.i32(self.flags).i32(self.extended_flags);
        writer.string8(self.package.as_deref());
        match &self.component {
            Some((package, class)) => {
                writer.string(package).string(class);
            }
            None => {
                writer.i32(-1);
            }
        }
        writer.i32(0);
        let mut categories: Vec<_> = self.categories.iter().collect();
        categories.sort_by_key(|category| bundle::java_hash(category));
        writer.i32(categories.len() as i32);
        for category in categories {
            writer.string8(Some(category));
        }
        writer.i32(0).i32(0).i32(self.content_user_hint);
        if let Some(extras) = &self.extras {
            extras.write(writer);
        } else {
            writer.i32(-1);
        }
        writer.i32(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_extras_preserve_the_bundle_only_on_the_relay_path() {
        let mut w = Writer::default();
        Intent::default().write(&mut w);
        w.bytes.truncate(w.bytes.len() - 8);
        let start = w.bytes.len();
        // One VAL_LIST containing an integer. Keep the parcelled form even
        // for types the settings provider does not decode.
        w.i32(32)
            .i32(0x4c444e42)
            .i32(1)
            .string("a")
            .i32(11)
            .i32(12)
            .i32(1)
            .i32(1)
            .i32(42)
            .i32(0);
        let intent = Intent::read_private(&mut Reader::new(&w.bytes)).unwrap();
        assert!(Intent::read(&mut Reader::new(&w.bytes)).is_err());
        let mut out = Writer::default();
        intent.write(&mut out);
        assert_eq!(out.bytes, w.bytes);
        for (at, value) in [(0, 31_i32), (0, 36), (4, 0), (8, 100), (40, 1)] {
            let mut bad = w.bytes.clone();
            bad[start + at..start + at + 4].copy_from_slice(&value.to_le_bytes());
            assert!(Intent::read_private(&mut Reader::new(&bad)).is_err());
        }
        w.bytes.truncate(start);
        w.i32(0).i32(0);
        let empty = Intent::read_private(&mut Reader::new(&w.bytes)).unwrap();
        assert!(empty.extras.is_some());
        assert!(Intent::read(&mut Reader::new(&w.bytes)).is_err());
    }

    #[test]
    fn view_data_never_reaches_private_delivery_or_query_as_an_empty_intent() {
        let mut writer = Writer::default();
        writer.string8(Some("android.intent.action.VIEW"));
        writer.i32(1);
        for read in [Intent::read, Intent::read_private] {
            let error = read(&mut Reader::new(&writer.bytes)).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Unsupported);
        }
    }

    #[test]
    fn the_launcher_profile_never_silently_discards_uri_grant_inputs() {
        // r1 Intent.writeToParcel with no variable-length fields. Even with
        // FLAG_GRANT_READ_URI_PERMISSION, an empty intent has nothing to grant.
        let intent = Intent {
            flags: 1,
            ..Default::default()
        };
        let mut writer = Writer::default();
        intent.write(&mut writer);
        assert_eq!(
            Intent::read(&mut Reader::new(&writer.bytes)).unwrap(),
            intent
        );
        // Data URI type, ClipData presence, extras length (including EXTRA_STREAM).
        for (word, value) in [(1, 1_i32), (11, 1), (13, 4)] {
            let mut bytes = writer.bytes.clone();
            bytes[word * 4..word * 4 + 4].copy_from_slice(&value.to_le_bytes());
            assert_eq!(
                Intent::read(&mut Reader::new(&bytes)).unwrap_err().kind(),
                ErrorKind::Unsupported
            );
        }
    }
}
