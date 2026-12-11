//! Session properties as a service of the host reads them.
use super::{AREA_SIZE, VALUE_CAPACITY, find_property, info::PropertyInfo, word};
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
            .take(4 * 1024 * 1024)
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

    /// None if the session does not have the property.
    pub(crate) fn get(&self, name: &str) -> Option<String> {
        let area = super::service::open(&self.root, self.context(name)?, false).ok()?;
        // The authority may be writing it at this moment.
        (0..ATTEMPTS).find_map(|_| value(&area, name)).flatten()
    }
}

/// None if the property changed while it was read.
fn value(area: &File, name: &str) -> Option<Option<String>> {
    let mut bytes = vec![0; AREA_SIZE];
    area.read_exact_at(&mut bytes, 0).ok()?;
    let Some(record) = find_property(&bytes, name) else {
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
