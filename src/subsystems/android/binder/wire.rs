//! Values inside an Android Parcel, as the native and Java AIDL stubs write
//! them. Every value starts at a four-byte boundary.
use std::io::{self, ErrorKind};

const INTERFACE_HEADER: u32 = 0x5359_5354; // "SYST"
pub(super) use crate::core::constants::android::binder::TYPE_HANDLE;

fn invalid() -> io::Error {
    ErrorKind::InvalidData.into()
}

/// A strong binder as the receiver sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Binder {
    Null,
    /// A handle to another process's node.
    Handle(u32),
    /// One of the receiver's own nodes.
    Local(u64),
}

/// Reads the bytes a caller sent. Nothing here trusts a length or a count.
#[derive(Clone)]
pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    // Where the broker translated objects, and how far this has read.
    objects: &'a [u64],
    read: u64,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self::with_objects(bytes, &[])
    }

    pub(crate) fn with_objects(bytes: &'a [u8], objects: &'a [u64]) -> Self {
        Self {
            bytes,
            objects,
            read: 0,
        }
    }

    pub(crate) fn take(&mut self, length: usize) -> io::Result<&'a [u8]> {
        let padded = length.checked_next_multiple_of(4).ok_or_else(invalid)?;
        let (value, rest) = self.bytes.split_at_checked(padded).ok_or_else(invalid)?;
        self.bytes = rest;
        self.read += padded as u64;
        Ok(&value[..length])
    }

    /// `Parcel.writeString8`.
    pub(crate) fn string8(&mut self) -> io::Result<Option<String>> {
        let n = self.i32()?;
        if n == -1 {
            return Ok(None);
        }
        let n = usize::try_from(n).map_err(|_| invalid())?;
        let bytes = self.take(n.checked_add(1).ok_or_else(invalid)?)?;
        if bytes[n] != 0 || bytes[..n].contains(&0) {
            return Err(invalid());
        }
        String::from_utf8(bytes[..n].to_vec())
            .map(Some)
            .map_err(|_| invalid())
    }

    pub(crate) fn i32(&mut self) -> io::Result<i32> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().expect("word")))
    }

    pub(crate) fn i64(&mut self) -> io::Result<i64> {
        Ok(i64::from_le_bytes(self.take(8)?.try_into().expect("long")))
    }

    pub(crate) fn position(&self) -> u64 {
        self.read
    }

    /// Listed references inside the field just consumed, relative to its start.
    /// A local node still needs the owner's approval before it can be sent on.
    pub(super) fn objects_in<'b>(
        &'b self,
        data: &'b [u8],
    ) -> impl Iterator<Item = (u64, Binder)> + 'b {
        use crate::core::constants::android::binder::OBJECT_SIZE;
        use crate::core::constants::android::binder::TYPE_BINDER;
        let start = self.read.checked_sub(data.len().next_multiple_of(4) as u64);
        self.objects.iter().filter_map(move |offset| {
            let rel = offset.checked_sub(start?)?;
            let idx = usize::try_from(rel).ok()?;
            let obj = data.get(idx..idx.checked_add(OBJECT_SIZE)?)?;
            let kind = u32::from_le_bytes(obj[0..4].try_into().ok()?);
            let binder = u64::from_le_bytes(obj[8..16].try_into().ok()?);
            let object = match kind {
                TYPE_BINDER => {
                    let cookie = u64::from_le_bytes(obj[16..24].try_into().ok()?);
                    match binder {
                        0 if cookie == 0 => Binder::Null,
                        node if node == cookie => Binder::Local(node),
                        _ => return None,
                    }
                }
                TYPE_HANDLE => Binder::Handle(u32::try_from(binder).ok()?),
                _ => return None,
            };
            Some((rel, object))
        })
    }

    /// Consume only the broker-listed FD object. No guest fd number is
    /// ever interpreted as a host descriptor.
    pub(crate) fn file_object(&mut self) -> io::Result<()> {
        if !self.objects.contains(&self.read) || self.i32()? as u32 != super::TYPE_FD {
            return Err(invalid());
        }
        self.take(20)?;
        Ok(())
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Borrow the whole field before decoding so a bad surrogate leaves the
    /// cursor after the padding, just like a malformed terminator.
    fn nullable_utf16(&mut self) -> io::Result<Option<&'a [u8]>> {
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
        Ok(Some(text))
    }

    // The slice from nullable_utf16 contains whole LE units but need not be
    // aligned for u16. Both owned text and interface tokens reject lone surrogates.
    fn scalars(text: &[u8]) -> impl Iterator<Item = io::Result<char>> + '_ {
        let units = text
            .chunks_exact(2)
            .map(|u| u16::from_le_bytes([u[0], u[1]]));
        char::decode_utf16(units).map(|scalar| scalar.map_err(|_| invalid()))
    }

    pub(crate) fn nullable_string(&mut self) -> io::Result<Option<String>> {
        let Some(text) = self.nullable_utf16()? else {
            return Ok(None);
        };
        let mut value = String::with_capacity(text.len() / 2);
        for scalar in Self::scalars(text) {
            value.push(scalar?);
        }
        Ok(Some(value))
    }

    pub(crate) fn string(&mut self) -> io::Result<String> {
        self.nullable_string()?.ok_or_else(invalid)
    }

    pub(crate) fn list<T>(
        &mut self,
        item: impl FnMut(&mut Self) -> io::Result<T>,
    ) -> io::Result<Vec<T>> {
        self.nullable_list(None, item)?.ok_or_else(invalid)
    }

    /// A count of -1 denotes absence. By default each element needs at least
    /// one remaining word. A protocol with its own small fixed bound instead
    /// checks that bound and lets the item reader report truncation in order.
    pub(crate) fn nullable_list<T>(
        &mut self,
        protocol_limit: Option<usize>,
        mut item: impl FnMut(&mut Self) -> io::Result<T>,
    ) -> io::Result<Option<Vec<T>>> {
        let count = self.i32()?;
        if count == -1 {
            return Ok(None);
        }
        let count = usize::try_from(count).map_err(|_| invalid())?;
        if count > protocol_limit.unwrap_or(self.bytes.len() / 4) {
            return Err(invalid());
        }
        (0..count)
            .map(|_| item(self))
            .collect::<io::Result<_>>()
            .map(Some)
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

    /// A binder of another process. Only the broker writes its handle: bytes
    /// that merely look like an object are not one.
    pub(crate) fn handle(&mut self) -> io::Result<u32> {
        if !self.objects.contains(&self.read) || self.i32()? as u32 != TYPE_HANDLE {
            return Err(invalid());
        }
        let _flags = self.i32()?;
        let handle = self.i32()?;
        let [_unused, _cookie, _cookie_high, _stability] =
            [self.i32()?, self.i32()?, self.i32()?, self.i32()?];
        u32::try_from(handle).map_err(|_| invalid())
    }

    pub(crate) fn nullable_handle(&mut self) -> io::Result<Option<u32>> {
        match self.binder()? {
            Binder::Handle(handle) => Ok(Some(handle)),
            Binder::Null => Ok(None),
            Binder::Local(_) => Err(invalid()),
        }
    }

    /// A reference to a node exported by the receiving endpoint. The broker
    /// translates returned handles back to the original binder and cookie.
    pub(crate) fn nullable_local_binder(&mut self) -> io::Result<Option<u64>> {
        let listed = self.objects.contains(&self.read);
        let kind = self.i32()? as u32;
        let _flags = self.i32()?;
        let node = self.i64()? as u64;
        let cookie = self.i64()? as u64;
        let _stability = self.i32()?;
        match (kind, node, cookie, listed) {
            (crate::core::constants::android::binder::TYPE_BINDER, 0, 0, _) => Ok(None),
            (crate::core::constants::android::binder::TYPE_BINDER, _, _, true)
                if node != 0 && node == cookie =>
            {
                Ok(Some(node))
            }
            _ => Err(invalid()),
        }
    }

    /// Consume an authenticated Binder queue token without taking a reference
    /// beyond this transaction.
    pub(crate) fn binder_token(&mut self) -> io::Result<()> {
        self.nullable_binder_token().map(drop)
    }

    /// Like [`Self::binder_token`], telling whether there was one.
    pub(crate) fn nullable_binder_token(&mut self) -> io::Result<bool> {
        self.binder().map(|binder| binder != Binder::Null)
    }

    /// A strong binder: null, another process's or one of the receiver's.
    pub(crate) fn binder(&mut self) -> io::Result<Binder> {
        if self.bytes.starts_with(&TYPE_HANDLE.to_le_bytes()) {
            self.handle().map(Binder::Handle)
        } else {
            Ok(self
                .nullable_local_binder()?
                .map_or(Binder::Null, Binder::Local))
        }
    }

    /// What is left, without reading it.
    pub(crate) fn rest(&self) -> &'a [u8] {
        self.bytes
    }

    /// How many bytes are left to read.
    pub(crate) fn remaining(&self) -> usize {
        self.bytes.len()
    }

    /// The interface token without checking it: strict mode, work source,
    /// header and descriptor. For observation only, never for authorization.
    pub(crate) fn descriptor(&mut self) -> io::Result<String> {
        if !self.interface_header()? {
            return Err(invalid());
        }
        self.string()
    }

    pub(crate) fn interface(&mut self, descriptor: &str) -> io::Result<()> {
        if !self.interface_header()? {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let text = self.nullable_utf16()?.ok_or_else(invalid)?;
        let mut expected = descriptor.chars();
        let mut matches = true;
        // A mismatch must not hide InvalidData later in the token.
        for scalar in Self::scalars(text) {
            matches &= Some(scalar?) == expected.next();
        }
        if !matches || expected.next().is_some() {
            return Err(ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }

    /// Use only for fields whose protocol rejects values other than 0 and 1.
    pub(crate) fn strict_bool(&mut self) -> io::Result<bool> {
        match self.i32()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(invalid()),
        }
    }

    /// Skip the caller's strict mode and work source. A complete but different
    /// header has distinct meanings for observation and authorization.
    fn interface_header(&mut self) -> io::Result<bool> {
        self.take(8)?;
        Ok(self.i32()? as u32 == INTERFACE_HEADER)
    }

    /// Skip a nullable array of fixed-width words. Consume the payload as
    /// one block so a truncated array leaves the cursor just after the count.
    pub(crate) fn skip_nullable_words(&mut self, width: usize) -> io::Result<()> {
        let count = self.i32()?;
        if count == -1 {
            return Ok(());
        }
        let bytes = usize::try_from(count)
            .ok()
            .and_then(|count| count.checked_mul(width))
            .ok_or_else(invalid)?;
        self.take(bytes).map(drop)
    }
}

#[derive(Default)]
pub(crate) struct Writer {
    pub(crate) bytes: Vec<u8>,
}

impl Writer {
    /// writeStrongBinder(null) has no object offset and undeclared stability.
    pub(crate) fn null_binder(&mut self) {
        self.i32(crate::core::constants::android::binder::TYPE_BINDER as i32)
            .i32(0)
            .i64(0)
            .i64(0)
            .i32(0);
    }

    pub(crate) fn handle(&mut self, offsets: &mut Vec<u64>, handle: u32) {
        offsets.push(self.bytes.len() as u64);
        self.i32(TYPE_HANDLE as i32)
            .i32(0)
            .i64(handle.into())
            .i64(0)
            .i32(12);
    }

    pub(crate) fn i32(&mut self, value: i32) -> &mut Self {
        self.bytes.extend_from_slice(&value.to_le_bytes());
        self
    }

    pub(crate) fn i64(&mut self, value: i64) -> &mut Self {
        self.bytes.extend_from_slice(&value.to_le_bytes());
        self
    }

    pub(crate) fn string(&mut self, value: &str) -> &mut Self {
        // Backfill the UTF-16 unit count before writing the terminator.
        // Keep an index across potential reallocations of the Parcel.
        let start = self.bytes.len();
        self.i32(0);
        for unit in value.encode_utf16() {
            self.bytes.extend_from_slice(&unit.to_le_bytes());
        }
        let count = ((self.bytes.len() - start - 4) / 2) as i32;
        self.bytes[start..start + 4].copy_from_slice(&count.to_le_bytes());
        self.bytes.extend_from_slice(&[0, 0]);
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

    /// The bytes that `fields` take, then the fields, as `Parcel.writeValue`
    /// prefixes what a reader may skip. Unlike a stable parcelable, the word
    /// does not count itself.
    pub(crate) fn sized(&mut self, fields: impl FnOnce(&mut Self)) -> &mut Self {
        let start = self.bytes.len();
        self.i32(0);
        fields(self);
        let size = (self.bytes.len() - start - 4) as i32;
        self.bytes[start..start + 4].copy_from_slice(&size.to_le_bytes());
        self
    }

    /// Write a bounded Parcel sequence whose element count is known only
    /// after filtering. Append each item exactly once, including duplicates.
    /// An index stays valid even when an item grows the buffer.
    pub(crate) fn counted<T>(
        &mut self,
        items: impl IntoIterator<Item = T>,
        mut write: impl FnMut(&mut Self, T),
    ) {
        let at = self.bytes.len();
        self.i32(0);
        let mut count = 0i32;
        for item in items {
            write(self, item);
            count += 1;
        }
        self.bytes[at..at + 4].copy_from_slice(&count.to_le_bytes());
    }

    /// Present ParceledListSlice with every element inline. Package and
    /// installer replies use the same framing. Empty lists omit the class.
    pub(crate) fn inline_list<T>(
        &mut self,
        class: &str,
        items: impl IntoIterator<Item = T>,
        write: impl FnMut(&mut Self, T),
    ) {
        self.i32(1).slice(class, items, write);
    }

    /// `BaseParceledListSlice`: the count, the class and each present element.
    pub(crate) fn slice<T>(
        &mut self,
        class: &str,
        items: impl IntoIterator<Item = T>,
        mut write: impl FnMut(&mut Self, T),
    ) {
        self.counted(items.into_iter().enumerate(), |w, (index, item)| {
            if index == 0 {
                w.string(class);
            }
            w.i32(1);
            write(w, item);
        });
    }

    pub(crate) fn f32(&mut self, value: f32) -> &mut Self {
        self.i32(value.to_bits() as i32)
    }

    /// `Parcel.writeString8`: UTF-8 ending in NUL, or -1 for null.
    pub(crate) fn string8(&mut self, value: Option<&str>) -> &mut Self {
        let Some(value) = value else {
            return self.i32(-1);
        };
        self.i32(value.len() as i32);
        self.bytes.extend_from_slice(value.as_bytes());
        self.bytes.push(0);
        self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
        self
    }

    pub(crate) fn interface(&mut self, descriptor: &str) -> &mut Self {
        const STRICT_MODE_HEADER: u32 = 0x8000_0000;
        self.i32(STRICT_MODE_HEADER as i32)
            .i32(-1)
            .i32(INTERFACE_HEADER as i32)
            .string(descriptor)
    }

    pub(crate) fn nullable_string(&mut self, value: Option<&str>) -> &mut Self {
        match value {
            Some(text) => self.string(text),
            None => self.i32(-1),
        }
    }

    /// Append the exception code, message and empty remote stack trace.
    /// The service owns any following error code or parcelable payload.
    pub(crate) fn exception_header(&mut self, exception: i32, reason: &str) -> &mut Self {
        self.i32(exception).string(reason).i32(0)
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
    fn only_objects_of_the_broker_are_binders() {
        let mut out = Writer::default();
        out.i32(7);
        for word in [TYPE_HANDLE as i32, 0, 41, 0, 0, 0, 12] {
            out.i32(word);
        }
        out.i32(9);
        let read = |objects: &[u64]| {
            let mut input = Reader::with_objects(&out.bytes, objects);
            input.i32()?;
            Ok::<_, io::Error>((input.handle()?, input.i32()?))
        };
        assert_eq!(read(&[4]).unwrap(), (41, 9));
        assert!(read(&[]).is_err());
        assert!(read(&[0]).is_err());
        assert!(read(&[8]).is_err());
        // An object of another type.
        assert!(Reader::with_objects(&out.bytes, &[0]).handle().is_err());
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
