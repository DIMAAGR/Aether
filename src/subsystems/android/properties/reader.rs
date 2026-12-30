//! Session properties as a service of the host reads them.
use super::{AREA_SIZE, VALUE_CAPACITY, info::PropertyInfo, word};
use std::{
    fs::File,
    io::{self, Read},
    os::unix::fs::FileExt,
    path::PathBuf,
};

const ATTEMPTS: usize = 8;

pub(crate) struct PropertyReader {
    root: PathBuf,
    info: PropertyInfo,
}

impl PropertyReader {
    pub(crate) fn open(root: PathBuf) -> io::Result<Self> {
        let mut bytes = Vec::new();
        super::service::open(&root, "property_info", false)?
            .take(super::PROPERTY_INFO_LIMIT)
            .read_to_end(&mut bytes)?;
        Ok(Self {
            root,
            info: PropertyInfo::new(bytes)?,
        })
    }

    /// The SELinux context of a property.
    pub(crate) fn context(&self, name: &str) -> Option<&str> {
        self.info.resolve(name).map(|(context, _)| context)
    }

    /// SystemProperties.getInt uses its default for absent keys and
    /// malformed integers. Preserve I/O errors for the session owner.
    #[cfg(feature = "keystore")]
    pub(crate) fn get_int(&self, name: &str) -> io::Result<Option<i32>> {
        Ok(self.checked_value(name)?.as_deref().and_then(parse_int))
    }

    #[cfg(feature = "keystore")]
    pub(crate) fn checked_value(&self, name: &str) -> io::Result<Option<String>> {
        let context = self.context(name).ok_or_else(super::invalid)?;
        let area = match super::service::open(&self.root, context, false) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            result => result?,
        };
        if area.metadata()?.len() != AREA_SIZE as u64 {
            return Err(super::invalid());
        }
        read_value(&area, name, ATTEMPTS).ok_or_else(super::invalid)
    }

    /// None if the session does not have the property.
    pub(crate) fn get(&self, name: &str) -> Option<String> {
        self.get_if(name, |_| true)
    }

    /// Resolve the property once and open only the area authorized for it.
    /// The check runs before any area I/O, even when several keys happen
    /// to use the same SELinux context. Never retain its result across calls.
    pub(crate) fn get_if(&self, name: &str, permit: impl FnOnce(&str) -> bool) -> Option<String> {
        let context = self.context(name)?;
        if !permit(context) {
            return None;
        }
        let area = super::service::open(&self.root, context, false).ok()?;
        // The authority may be writing it at this moment.
        read_value(&area, name, ATTEMPTS).flatten()
    }
}

// libbase ParseBool, shared by system properties and lmkd.
pub(crate) fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "1" | "y" | "yes" | "on" | "true" => Some(true),
        "0" | "n" | "no" | "off" | "false" => Some(false),
        _ => None,
    }
}

// libbase ParseInt uses decimal even with a leading zero. A leading
// 0x selects hexadecimal only before any sign. C isspace includes VT.
#[cfg(any(test, feature = "keystore"))]
fn parse_int(value: &str) -> Option<i32> {
    let value = value.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '\x0b');
    let (negative, magnitude) = super::service::integer_parts(value)?;
    let n = i128::from(magnitude);
    i32::try_from(if negative { -n } else { n }).ok()
}

/// A single attempt exposes an unstable serial to the reader tests.
#[cfg(test)]
fn value(area: &File, name: &str) -> Option<Option<String>> {
    read_value(area, name, 1)
}

/// Retry an unstable snapshot, but stop immediately on a stable absence.
/// Every attempt must replace the entire buffer before parsing anything.
/// A short or interrupted read can never expose bytes from the last attempt.
fn read_value(area: &File, name: &str, attempts: usize) -> Option<Option<String>> {
    let mut bytes = vec![0; AREA_SIZE];
    (0..attempts).find_map(|_| snapshot_value(area, name, &mut bytes))
}

fn snapshot_value(area: &File, name: &str, bytes: &mut [u8]) -> Option<Option<String>> {
    area.read_exact_at(bytes, 0).ok()?;
    let Some(record) = super::find_record(super::data(bytes)?, name) else {
        return Some(None);
    };
    let before = bytes.get(record..record + 4 + VALUE_CAPACITY)?;
    let mut after = [0; 4 + VALUE_CAPACITY];
    area.read_exact_at(&mut after, record as u64).ok()?;
    let serial = word(before, 0)?;
    if serial & 1 != 0 || before != after {
        return None;
    }
    let len = (serial >> 24) as usize;
    let value = before.get(4..)?.get(..len)?;
    Some(String::from_utf8(value.to_vec()).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_integer_properties_use_signed_32_bit_libbase_rules() {
        for (text, n) in [
            ("0420", 420),
            (" \t+320", 320),
            ("\x0b0X1a4", 420),
            ("-2147483648", i32::MIN),
            ("0x7fffffff", i32::MAX),
        ] {
            assert_eq!(parse_int(text), Some(n));
        }
        for invalid in [
            "",
            "1 ",
            "0x+10",
            "-0x10",
            "0x80000000",
            "2147483648",
            "-2147483649",
            "1.0",
        ] {
            assert_eq!(parse_int(invalid), None);
        }
    }

    #[test]
    fn values_are_read_whole_or_again() {
        let path = std::env::temp_dir().join(format!("aether-property-{}", std::process::id()));
        let mut bytes = vec![0; AREA_SIZE];
        let mut put = |offset: usize, value: u32| {
            bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes())
        };
        // Header, then a root whose only child is the property "a".
        put(0, 20 + 92 + 24 + 100);
        put(8, 0x504f_5250);
        put(12, 0xfc6e_d0ab);
        let data = 128;
        let (node, record) = (112, 136);
        put(data + 16, node);
        put(data + node as usize, 1);
        put(data + node as usize + 4, record);
        let serial = data + record as usize;
        put(serial, 3 << 24);
        bytes[data + node as usize + 20] = b'a';
        bytes[serial + 4..serial + 7].copy_from_slice(b"900");
        bytes[serial + 96] = b'a';
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(
            value(&File::open(&path).unwrap(), "a"),
            Some(Some("900".into()))
        );
        assert_eq!(value(&File::open(&path).unwrap(), "b"), Some(None));
        bytes[serial] |= 1;
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(value(&File::open(&path).unwrap(), "a"), None);
        std::fs::remove_file(&path).unwrap();
    }
}
