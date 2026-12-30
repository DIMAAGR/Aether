//! Preserve the distinct Parcel profiles for queries, private relay and activity delivery.
use super::{ErrorKind, Intent, Reader, Writer, bundle, io};
use crate::android::binder::refusal::note;

fn unsupported() -> io::Error {
    ErrorKind::Unsupported.into()
}

pub(super) fn none(reader: &mut Reader<'_>, absent: i32) -> io::Result<()> {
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

    /// Only the Activity authority may distinguish external VIEW requests
    /// from same-process delivery. The data URI never leaves the intent.
    pub(crate) fn read_activity(reader: &mut Reader<'_>) -> io::Result<Self> {
        let action = reader.string8()?;
        let tag = reader.i32()?;
        // The action names an operation, never its data.
        #[cfg(feature = "counter-audit")]
        note(format_args!("intent: action={action:?} URI tag={tag}"));
        let uri = match tag {
            0 => None,
            1..=3 => {
                let value = reader.string8()?.ok_or_else(unsupported)?;
                if value.len() > 4095 {
                    return Err(unsupported());
                }
                Some((tag, value))
            }
            _ => return Err(ErrorKind::InvalidData.into()),
        };
        let mut intent = Self::read_parts(reader, action, true)?;
        intent.uri = uri;
        intent.extras = bundle::PrivateExtras::read(reader)?;
        none(reader, 0)?;
        Ok(intent)
    }

    /// The Intent of a `PendingIntent`. Only a component of the app that
    /// created it receives it, with its data URI.
    pub(crate) fn read_pending(reader: &mut Reader<'_>) -> io::Result<Self> {
        let action = reader.string8()?;
        let data = match reader.i32()? {
            0 => None,
            tag @ 1..=3 => Some((tag, reader.string8()?.ok_or_else(unsupported)?)),
            _ => return Err(ErrorKind::InvalidData.into()),
        };
        let mut intent = Self::read_tail(reader, action)?;
        intent.uri = data;
        intent.extras = bundle::PrivateExtras::read(reader)?;
        none(reader, 0)?;
        Ok(intent)
    }

    /// `Intent.fillIn` without override flags. `None` when the extras of
    /// both do not go together.
    pub(crate) fn filled(mut self, other: Self) -> Option<Self> {
        self.action = self.action.or(other.action);
        if self.uri.is_none() && self.mime_type.is_none() {
            (self.uri, self.mime_type) = (other.uri, other.mime_type);
        }
        self.identifier = self.identifier.or(other.identifier);
        if self.categories.is_empty() {
            self.categories = other.categories;
        }
        self.package = self.package.or(other.package);
        self.flags |= other.flags;
        self.extended_flags |= other.extended_flags;
        self.extras = match (self.extras, other.extras) {
            (Some(own), Some(filled)) => Some(own.filled(filled)?),
            (own, filled) => own.or(filled),
        };
        Some(self)
    }

    pub(super) fn read_fields(reader: &mut Reader<'_>) -> io::Result<Self> {
        let action = reader.string8()?;
        none(reader, 0)?;
        Self::read_tail(reader, action)
    }

    fn read_tail(reader: &mut Reader<'_>, action: Option<String>) -> io::Result<Self> {
        Self::read_parts(reader, action, false)
    }

    /// `ClipData.writeToParcel`. True when no item carries anything but text.
    fn read_clip(reader: &mut Reader<'_>) -> io::Result<bool> {
        bundle::text(reader)?; // label
        for _ in 0..reader.i32()? {
            reader.nullable_string()?;
        }
        bundle::envelope(reader)?;
        reader.i64()?; // timestamp
        reader.i32()?; // styled
        reader.i32()?; // classification status
        bundle::envelope(reader)?; // confidences
        none(reader, 0)?; // icon
        let count = reader.i32()?;
        if !(0..=64).contains(&count) {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut plain = true;
        for _ in 0..count {
            bundle::text(reader)?;
            reader.string8()?; // HTML
            none(reader, 0)?; // intent
            none(reader, 0)?; // intent sender
            if reader.i32()? != 0 {
                if !(1..=3).contains(&reader.i32()?) {
                    return Err(ErrorKind::InvalidData.into());
                }
                reader.string8()?;
                plain = false;
            }
            none(reader, 0)?; // activity info
            none(reader, 0)?; // text links
        }
        Ok(plain)
    }

    fn read_parts(
        reader: &mut Reader<'_>,
        action: Option<String>,
        clips: bool,
    ) -> io::Result<Self> {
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
        let clip = match reader.i32()? {
            0 => None,
            1 if clips => Some(Self::read_clip(reader)?),
            _ => return Err(unsupported()),
        };
        let content_user_hint = reader.i32()?;
        Ok(Self {
            extras: None,
            uri: None,
            clip,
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
        let component = self.named_component();
        self.write_inner(writer, component, None, |_| false);
    }

    /// `write` for one receiver, whose component takes the place of its own.
    pub(crate) fn write_to(&self, writer: &mut Writer, package: &str, class: &str) {
        self.write_inner(writer, Some((package, class)), None, |_| false);
    }

    fn named_component(&self) -> Option<(&str, &str)> {
        (self.component.as_ref()).map(|(package, class)| (package.as_str(), class.as_str()))
    }

    pub(crate) fn write_with_objects(
        &self,
        writer: &mut Writer,
        objects: &mut Vec<u64>,
        allow_node: impl Fn(u64) -> bool,
    ) {
        let component = self.named_component();
        self.write_inner(writer, component, Some(objects), allow_node);
    }

    fn write_inner(
        &self,
        writer: &mut Writer,
        component: Option<(&str, &str)>,
        objects: Option<&mut Vec<u64>>,
        allow_node: impl Fn(u64) -> bool,
    ) {
        writer.string8(self.action.as_deref());
        match &self.uri {
            Some((kind, uri)) => {
                writer.i32(*kind).string8(Some(uri));
            }
            None => {
                writer.i32(0);
            }
        }
        writer.string8(self.mime_type.as_deref());
        writer.string8(self.identifier.as_deref());
        writer.i32(self.flags).i32(self.extended_flags);
        writer.string8(self.package.as_deref());
        match component {
            Some((package, class)) => {
                writer.string(package).string(class);
            }
            None => {
                writer.i32(-1);
            }
        }
        writer.i32(0);
        writer.i32(self.categories.len() as i32);
        match self.categories.as_slice() {
            [] => {}
            [category] => {
                writer.string8(Some(category));
            }
            many => {
                let mut categories: Vec<_> = many.iter().collect();
                categories.sort_by_key(|category| bundle::java_hash(category));
                for category in categories {
                    writer.string8(Some(category));
                }
            }
        }
        writer.i32(0).i32(0).i32(self.content_user_hint);
        if let Some(extras) = &self.extras {
            match objects {
                Some(objects) => extras.write_with_objects(writer, objects, allow_node),
                None => extras.write(writer),
            }
        } else {
            writer.i32(-1);
        }
        writer.i32(0);
    }
}
