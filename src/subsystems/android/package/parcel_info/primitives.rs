//! Primitive encodings and the PackageItemInfo prefix shared by every reply.
//! Writers borrow the caller's Parcel, so alignment includes preceding fields.
#[cfg(test)]
use crate::subsystems::android::binder::wire::Reader;
use crate::subsystems::android::binder::{bundle, wire::Writer};
#[cfg(test)]
use std::io::{self, ErrorKind};

#[cfg(test)]
pub(super) fn bad() -> io::Error {
    ErrorKind::InvalidData.into()
}
#[cfg(test)]
pub(super) fn unsupported() -> io::Error {
    ErrorKind::Unsupported.into()
}

#[cfg(test)]
pub(super) struct In<'r, 'a>(pub(super) &'r mut Reader<'a>);

#[cfg(test)]
impl In<'_, '_> {
    pub(super) fn int(&mut self) -> io::Result<i32> {
        self.0.i32()
    }
    pub(super) fn long(&mut self) -> io::Result<i64> {
        self.0.i64()
    }
    pub(super) fn flag(&mut self) -> io::Result<bool> {
        match self.int()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(bad()),
        }
    }
    /// `Parcel.writeString8`: length, bytes, NUL, padded.
    pub(super) fn s8(&mut self) -> io::Result<Option<String>> {
        let n = self.int()?;
        if n == -1 {
            return Ok(None);
        }
        let n = usize::try_from(n).map_err(|_| bad())?;
        let bytes = self.0.take(n.checked_add(1).ok_or_else(bad)?)?;
        if bytes[n] != 0 || bytes[..n].contains(&0) {
            return Err(bad());
        }
        String::from_utf8(bytes[..n].to_vec())
            .map(Some)
            .map_err(|_| bad())
    }
    pub(super) fn count(&mut self) -> io::Result<Option<usize>> {
        match self.int()? {
            -1 => Ok(None),
            n @ 0..=1024 => Ok(Some(n as usize)),
            _ => Err(bad()),
        }
    }
    pub(super) fn s8_array(&mut self) -> io::Result<Option<Vec<String>>> {
        let Some(n) = self.count()? else {
            return Ok(None);
        };
        (0..n)
            .map(|_| self.s8()?.ok_or_else(bad))
            .collect::<io::Result<_>>()
            .map(Some)
    }
    pub(super) fn int_array(&mut self) -> io::Result<Option<Vec<i32>>> {
        let Some(n) = self.count()? else {
            return Ok(None);
        };
        (0..n)
            .map(|_| self.int())
            .collect::<io::Result<_>>()
            .map(Some)
    }
    #[cfg(test)]
    pub(super) fn typed_array<T>(
        &mut self,
        read: impl Fn(&mut Self) -> io::Result<T>,
    ) -> io::Result<Option<Vec<T>>> {
        let Some(n) = self.count()? else {
            return Ok(None);
        };
        (0..n)
            .map(|_| match self.int()? {
                1 => read(self),
                _ => Err(bad()),
            })
            .collect::<io::Result<_>>()
            .map(Some)
    }
    pub(super) fn s16(&mut self) -> io::Result<Option<String>> {
        self.0.nullable_string()
    }
    /// A null typed array, list, sparse array or bundle.
    pub(super) fn absent(&mut self) -> io::Result<()> {
        match self.int()? {
            -1 => Ok(()),
            _ => Err(unsupported()),
        }
    }
}

pub(super) struct Out<'a>(pub(super) &'a mut Writer);

impl Out<'_> {
    pub(super) fn int(&mut self, value: i32) {
        self.0.i32(value);
    }
    pub(super) fn long(&mut self, value: i64) {
        self.0.i64(value);
    }
    pub(super) fn flag(&mut self, value: bool) {
        self.int(i32::from(value));
    }
    pub(super) fn s8(&mut self, value: Option<&str>) {
        self.0.string8(value);
    }
    pub(super) fn s8_array(&mut self, value: Option<&[String]>) {
        let Some(items) = value else {
            self.int(-1);
            return;
        };
        self.int(items.len() as i32);
        for item in items {
            self.s8(Some(item));
        }
    }
    pub(super) fn int_array(&mut self, value: Option<&[i32]>) {
        let Some(items) = value else {
            self.int(-1);
            return;
        };
        self.int(items.len() as i32);
        for item in items {
            self.int(*item);
        }
    }
    pub(super) fn s16(&mut self, value: Option<&str>) {
        match value {
            Some(value) => {
                self.0.string(value);
            }
            None => self.int(-1),
        }
    }
    pub(super) fn absent(&mut self) {
        self.int(-1);
    }
    pub(super) fn byte_array(&mut self, value: &[u8]) {
        self.int(value.len() as i32);
        let bytes = &mut self.0.bytes;
        bytes.extend_from_slice(value);
        bytes.resize(bytes.len().next_multiple_of(4), 0);
    }
    /// `Parcel.writeTypedArray` without null entries.
    pub(super) fn typed<T>(&mut self, items: Option<&[T]>, mut write: impl FnMut(&mut Self, &T)) {
        let Some(items) = items else {
            return self.absent();
        };
        self.int(items.len() as i32);
        for item in items {
            self.int(1);
            write(self, item);
        }
    }
}

/// A value `ParsingPackageUtils.parseMetaData` puts in the metadata Bundle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MetaValue {
    String(String),
    Integer(i32),
    Boolean(bool),
    /// The bits of a float.
    Float(u32),
}

#[cfg(test)]
impl From<&str> for MetaValue {
    fn from(text: &str) -> Self {
        Self::String(text.into())
    }
}

/// The metadata Bundle, `None` when the parcel carries a null one.
pub(crate) type MetaData = Option<Box<[(String, MetaValue)]>>;

/// `PackageItemInfo` fields carried by every package item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ItemInfo {
    pub(crate) name: Option<String>,
    pub(crate) package_name: Option<String>,
    pub(crate) label_res: i32,
    /// `TextUtils.writeToParcel` of a plain (unstyled) CharSequence.
    pub(crate) non_localized_label: Option<String>,
    pub(crate) icon: i32,
    pub(crate) logo: i32,
    pub(crate) banner: i32,
    pub(crate) show_user_icon: i32,
    pub(crate) archived: bool,
    pub(crate) metadata: MetaData,
}

impl ItemInfo {
    #[cfg(test)]
    pub(super) fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        let name = r.s8()?;
        let package_name = r.s8()?;
        let label_res = r.int()?;
        // Kind 1 is a plain string; styled text carries spans.
        if r.int()? != 1 {
            return Err(unsupported());
        }
        let non_localized_label = r.s8()?;
        let (icon, logo) = (r.int()?, r.int()?);
        let metadata = bundle::read(r.0)?
            .map(|items| {
                items
                    .into_iter()
                    .map(|(key, value)| match value {
                        bundle::Value::String(s) => Ok((key, MetaValue::String(s))),
                        bundle::Value::Integer(n) => Ok((key, MetaValue::Integer(n))),
                        bundle::Value::Boolean(b) => Ok((key, MetaValue::Boolean(b))),
                        bundle::Value::Float(f) => Ok((key, MetaValue::Float(f.to_bits()))),
                        _ => Err(unsupported()),
                    })
                    .collect::<io::Result<Box<[_]>>>()
            })
            .transpose()?;
        Ok(Self {
            name,
            package_name,
            label_res,
            non_localized_label,
            icon,
            logo,
            banner: r.int()?,
            show_user_icon: r.int()?,
            archived: r.flag()?,
            metadata,
        })
    }

    pub(super) fn write(&self, w: &mut Out<'_>) {
        w.s8(self.name.as_deref());
        w.s8(self.package_name.as_deref());
        w.int(self.label_res);
        w.int(1);
        w.s8(self.non_localized_label.as_deref());
        w.int(self.icon);
        w.int(self.logo);
        if let Some(items) = &self.metadata {
            write_metadata(w.0, items);
        } else {
            w.absent();
        }
        w.int(self.banner);
        w.int(self.show_user_icon);
        w.flag(self.archived);
    }
}

/// Bundle sorts the entries while borrowing the UTF-16 strings. Keep one
/// backing buffer alive for that call. UTF-8 bytes bound the number of units
/// from above, and only actual strings need ranges (including empty ones).
fn write_metadata(writer: &mut Writer, items: &[(String, MetaValue)]) {
    let strings = items.iter().filter_map(|(_, value)| match value {
        MetaValue::String(s) => Some(s),
        _ => None,
    });
    let (count, bytes) = strings
        .clone()
        .fold((0, 0), |(n, bytes), s| (n + 1, bytes + s.len()));
    let mut units = Vec::with_capacity(bytes);
    let mut ranges = Vec::with_capacity(count);
    for text in strings {
        let start = units.len();
        units.extend(text.encode_utf16());
        ranges.push(start..units.len());
    }
    let mut ranges = ranges.into_iter();
    let entries = items
        .iter()
        .map(|(key, value)| {
            let reply = match value {
                MetaValue::String(_) => {
                    let range = ranges.next().expect("one range per string");
                    bundle::Reply::String(Some(&units[range]))
                }
                MetaValue::Integer(n) => bundle::Reply::Integer(*n),
                MetaValue::Boolean(b) => bundle::Reply::Boolean(*b),
                MetaValue::Float(bits) => bundle::Reply::Float(f32::from_bits(*bits)),
            };
            (key.as_str(), reply)
        })
        .collect();
    bundle::write(writer, entries);
}
