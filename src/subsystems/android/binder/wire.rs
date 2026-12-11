//! Values inside an Android Parcel, as the native and Java AIDL stubs write
//! them. Every value starts at a four-byte boundary.
use std::io::{self, ErrorKind};

const INTERFACE_HEADER: u32 = 0x5359_5354; // "SYST"

fn invalid() -> io::Error {
    ErrorKind::InvalidData.into()
}

/// Reads the bytes a caller sent. Nothing here trusts a length or a count.
pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    fn take(&mut self, length: usize) -> io::Result<&'a [u8]> {
        let padded = length.checked_next_multiple_of(4).ok_or_else(invalid)?;
        let (value, rest) = self.bytes.split_at_checked(padded).ok_or_else(invalid)?;
        self.bytes = rest;
        Ok(&value[..length])
    }

    pub(crate) fn i32(&mut self) -> io::Result<i32> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().expect("word")))
    }

    #[cfg(test)]
    pub(crate) fn i64(&mut self) -> io::Result<i64> {
        Ok(i64::from_le_bytes(self.take(8)?.try_into().expect("long")))
    }

    /// `null` is the length -1.
    pub(crate) fn nullable_string(&mut self) -> io::Result<Option<String>> {
        let units = self.i32()?;
        if units == -1 {
            return Ok(None);
        }
        let units = usize::try_from(units).map_err(|_| invalid())?;
        let bytes = units
            .checked_add(1)
            .and_then(|n| n.checked_mul(2))
            .ok_or_else(invalid)?;
        let (text, terminator) = self.take(bytes)?.split_at(units * 2);
        if terminator != [0, 0] {
            return Err(invalid());
        }
        let text: Vec<u16> = text
            .chunks_exact(2)
            .map(|unit| u16::from_le_bytes([unit[0], unit[1]]))
            .collect();
        String::from_utf16(&text).map(Some).map_err(|_| invalid())
    }

    pub(crate) fn string(&mut self) -> io::Result<String> {
        self.nullable_string()?.ok_or_else(invalid)
    }

    pub(crate) fn list<T>(
        &mut self,
        mut item: impl FnMut(&mut Self) -> io::Result<T>,
    ) -> io::Result<Vec<T>> {
        let count = usize::try_from(self.i32()?).map_err(|_| invalid())?;
        // Each element takes at least one word.
        if count > self.bytes.len() / 4 {
            return Err(invalid());
        }
        (0..count).map(|_| item(self)).collect()
    }

    /// A non-null AIDL parcelable: a presence word, then its size and fields.
    /// Fields a newer caller appended are skipped.
    pub(crate) fn parcelable<T>(
        &mut self,
        fields: impl FnOnce(&mut Reader<'a>) -> io::Result<T>,
    ) -> io::Result<T> {
        if self.i32()? == 0 {
            return Err(invalid());
        }
        let size = usize::try_from(self.i32()?).map_err(|_| invalid())?;
        let body = size.checked_sub(4).ok_or_else(invalid)?;
        fields(&mut Reader::new(self.take(body)?))
    }

    /// The strict mode policy and work source belong to the caller's runtime.
    pub(crate) fn interface(&mut self, descriptor: &str) -> io::Result<()> {
        self.take(8)?;
        if self.i32()? as u32 != INTERFACE_HEADER || self.string()? != descriptor {
            return Err(ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct Writer {
    pub(crate) bytes: Vec<u8>,
}

impl Writer {
    pub(crate) fn i32(&mut self, value: i32) -> &mut Self {
        self.bytes.extend_from_slice(&value.to_le_bytes());
        self
    }

    pub(crate) fn i64(&mut self, value: i64) -> &mut Self {
        self.bytes.extend_from_slice(&value.to_le_bytes());
        self
    }

    pub(crate) fn string(&mut self, value: &str) -> &mut Self {
        let units: Vec<u16> = value.encode_utf16().collect();
        self.i32(units.len() as i32);
        for unit in units.into_iter().chain([0]) {
            self.bytes.extend_from_slice(&unit.to_le_bytes());
        }
        self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
        self
    }

    pub(crate) fn parcelable(&mut self, fields: impl FnOnce(&mut Self)) -> &mut Self {
        self.i32(1);
        let start = self.bytes.len();
        self.i32(0);
        fields(self);
        let size = (self.bytes.len() - start) as i32;
        self.bytes[start..start + 4].copy_from_slice(&size.to_le_bytes());
        self
    }

    pub(crate) fn interface(&mut self, descriptor: &str) -> &mut Self {
        const STRICT_MODE_HEADER: u32 = 0x8000_0000;
        self.i32(STRICT_MODE_HEADER as i32)
            .i32(-1)
            .i32(INTERFACE_HEADER as i32)
            .string(descriptor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_survive_a_round_trip_at_word_boundaries() {
        let mut out = Writer::default();
        out.interface("android.os.IInstalld")
            .string("odd")
            .i64(-7)
            .i32(2)
            .string("a")
            .string("é🙂")
            .parcelable(|p| {
                p.i32(41).string("field");
            })
            .i32(9);
        assert_eq!(out.bytes.len() % 4, 0);
        let mut input = Reader::new(&out.bytes);
        input.interface("android.os.IInstalld").unwrap();
        assert_eq!(input.string().unwrap(), "odd");
        assert_eq!(input.i64().unwrap(), -7);
        assert_eq!(input.list(|r| r.string()).unwrap(), ["a", "é🙂"]);
        // Only the first field is read; the reader still lands after the parcelable.
        assert_eq!(input.parcelable(|p| p.i32()).unwrap(), 41);
        assert_eq!(input.i32().unwrap(), 9);
        assert!(input.i32().is_err());
    }

    #[test]
    fn malformed_lengths_are_refused_without_allocation() {
        for length in [i32::MAX, 4, -2] {
            let mut out = Writer::default();
            out.i32(length).i32(0x41);
            assert!(
                Reader::new(&out.bytes).nullable_string().is_err(),
                "{length}"
            );
        }
        let mut out = Writer::default();
        out.i32(1).i32(0x0042_0041); // the terminator is not zero
        assert!(Reader::new(&out.bytes).nullable_string().is_err());
        let mut out = Writer::default();
        out.i32(i32::MAX);
        assert!(Reader::new(&out.bytes).list(|r| r.i32()).is_err());
        for size in [0, 3, 400] {
            let mut out = Writer::default();
            out.i32(1).i32(size).i32(5);
            assert!(Reader::new(&out.bytes).parcelable(|p| p.i32()).is_err());
        }
        let mut out = Writer::default();
        out.interface("android.os.IServiceManager");
        assert_eq!(
            Reader::new(&out.bytes)
                .interface("android.os.IInstalld")
                .unwrap_err()
                .kind(),
            ErrorKind::PermissionDenied
        );
    }
}
