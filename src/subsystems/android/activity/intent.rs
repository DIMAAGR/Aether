//! r1 `Intent.writeToParcel` for the intents a launcher start carries:
//! action, type, identifier, flags, package, component and categories.
//! Data URIs, source bounds, selectors, clip data, extras and original
//! intents are refused as unsupported rather than skipped.
use super::configuration::put_string8;
#[cfg(test)]
use super::configuration::string8;
#[cfg(test)]
use crate::subsystems::android::binder::wire::Reader;
use crate::subsystems::android::binder::{bundle, wire::Writer};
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
}

fn unsupported() -> io::Error {
    ErrorKind::Unsupported.into()
}

#[cfg(test)]
fn none(reader: &mut Reader<'_>, absent: i32) -> io::Result<()> {
    if reader.i32()? != absent {
        return Err(unsupported());
    }
    Ok(())
}

impl Intent {
    /// Delivered intent for the visual shell's explicit NEW_TASK | NEW_DOCUMENT
    /// request. ActivityStarter applies document policy before scheduling.
    pub(crate) fn launcher(
        info: &crate::android::package::parcel_info::ActivityInfo,
    ) -> io::Result<Self> {
        use crate::android::package::{ACTION_MAIN, CATEGORY_LAUNCHER};
        const NEW_TASK: i32 = 0x1000_0000;
        const MULTIPLE_TASK: i32 = 0x0800_0000;
        const NEW_DOCUMENT: i32 = 0x0008_0000;
        let component = &info.component;
        if info.launch_mode != 0 || !component.enabled || !component.exported {
            return Err(unsupported());
        }
        let package = component
            .item
            .package_name
            .as_deref()
            .ok_or(ErrorKind::InvalidData)?;
        let class = component
            .item
            .name
            .as_deref()
            .ok_or(ErrorKind::InvalidData)?;
        if package.is_empty()
            || class.is_empty()
            // ActivityThread resolves the target class. The explicit
            // component delivered in the intent remains the exported alias.
            || info.target_activity.as_ref().is_some_and(|target| target.is_empty() || target == class)
            || component.application.item.package_name.as_deref() != Some(package)
        {
            return Err(ErrorKind::InvalidData.into());
        }
        let flags = match info.document_launch_mode {
            0 | 1 => NEW_TASK | NEW_DOCUMENT,
            2 => NEW_TASK | NEW_DOCUMENT | MULTIPLE_TASK,
            3 => NEW_TASK,
            _ => return Err(unsupported()),
        };
        Ok(Self {
            action: Some(ACTION_MAIN.into()),
            component: Some((package.into(), class.into())),
            categories: vec![CATEGORY_LAUNCHER.into()],
            flags,
            content_user_hint: -2, // UserHandle.USER_CURRENT
            ..Self::default()
        })
    }

    #[cfg(test)]
    pub(crate) fn read(reader: &mut Reader<'_>) -> io::Result<Self> {
        let action = string8(reader)?;
        none(reader, 0)?; // Uri.writeToParcel(null)
        let mime_type = string8(reader)?;
        let identifier = string8(reader)?;
        let flags = reader.i32()?;
        let extended_flags = reader.i32()?;
        let package = string8(reader)?;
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
            .map(|_| string8(reader)?.ok_or_else(|| ErrorKind::InvalidData.into()))
            .collect::<io::Result<_>>()?;
        none(reader, 0)?; // selector
        none(reader, 0)?; // clipData
        let content_user_hint = reader.i32()?;
        none(reader, -1)?; // extras
        none(reader, 0)?; // originalIntent
        Ok(Self {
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
        put_string8(writer, self.action.as_deref());
        writer.i32(0);
        put_string8(writer, self.mime_type.as_deref());
        put_string8(writer, self.identifier.as_deref());
        writer.i32(self.flags).i32(self.extended_flags);
        put_string8(writer, self.package.as_deref());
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
            put_string8(writer, Some(category));
        }
        writer
            .i32(0)
            .i32(0)
            .i32(self.content_user_hint)
            .i32(-1)
            .i32(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
