//! Session-private backing for init's persistent_properties.proto.

use crate::core::constants::android::properties as property_keys;
use crate::core::constants::units::MIB;

use crate::android::binder::refusal::note;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::fd::AsFd,
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
};

const FILE: &str = "persistent_properties";
const TEMP: &str = "persistent_properties.tmp";

const MAX_STORE: usize = 16 * MIB as usize;

pub(super) struct Persistent {
    root: PathBuf,
    records: Vec<(String, String)>,
    _lock: File,
}

impl Persistent {
    pub(super) fn open(root: PathBuf) -> io::Result<Self> {
        if !root.symlink_metadata()?.is_dir() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let lock = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(root.join("persistent_properties.lock"))?;
        if !lock.metadata()?.is_file() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        crate::platforms::memory::file::lock_exclusive(lock.as_fd())?;
        let temporary = root.join(TEMP);
        match fs::remove_file(&temporary) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(root.join(FILE));
        let mut bytes = Vec::new();
        match file {
            Ok(file) if file.metadata()?.is_file() => {
                file.take(MAX_STORE as u64 + 1).read_to_end(&mut bytes)?;
            }
            Ok(_) => return Err(io::ErrorKind::InvalidData.into()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        if bytes.len() > MAX_STORE {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self {
            root,
            records: decode(&bytes).ok_or(io::ErrorKind::InvalidData)?,
            _lock: lock,
        })
    }

    pub(super) fn boot_records(&self) -> impl Iterator<Item = (&str, &str)> {
        // A staged record overrides its persistent counterpart on the next boot.
        let staged: std::collections::BTreeMap<_, _> = self
            .records
            .iter()
            .filter_map(|(name, value)| {
                Some((
                    name.strip_prefix(property_keys::NEXT_BOOT_PREFIX)?,
                    value.as_str(),
                ))
            })
            .collect();
        self.records.iter().filter_map(move |(name, value)| {
            if let Some(target) = name.strip_prefix(property_keys::NEXT_BOOT_PREFIX) {
                return (!self.records.iter().any(|(name, _)| name == target))
                    .then_some((target, value.as_str()));
            }
            Some((
                name.as_str(),
                staged.get(name.as_str()).copied().unwrap_or(value),
            ))
        })
    }

    pub(super) fn complete_boot(&mut self) {
        if self
            .records
            .iter()
            .any(|(name, _)| name.starts_with(property_keys::NEXT_BOOT_PREFIX))
        {
            let records: Vec<_> = self
                .boot_records()
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect();
            if let Err(error) = self.save(&records) {
                note(format_args!(
                    "property service: could not clear staged properties: {error}"
                ));
            }
            self.records = records;
        }
    }

    pub(super) fn set(&mut self, name: &str, value: &str) -> io::Result<()> {
        if let Some((_, previous)) = self.records.iter_mut().find(|(key, _)| key == name) {
            value.clone_into(previous);
        } else {
            self.records.push((name.to_owned(), value.to_owned()));
        }
        self.save(&self.records)
    }

    fn save(&self, records: &[(String, String)]) -> io::Result<()> {
        let mut bytes = Vec::new();
        // write_field copies each length-delimited entry into bytes.
        // Only the largest entry needs temporary storage during this save.
        let mut entry = Vec::new();
        for (name, value) in records {
            entry.clear();
            write_field(&mut entry, 0x0a, name.as_bytes());
            write_field(&mut entry, 0x12, value.as_bytes());
            write_field(&mut bytes, 0x0a, &entry);
        }
        if bytes.len() > MAX_STORE {
            return Err(io::ErrorKind::StorageFull.into());
        }
        let temporary = self.root.join(TEMP);
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)?;
        let result = file
            .write_all(&bytes)
            .and_then(|()| file.sync_all())
            .and_then(|()| fs::rename(&temporary, self.root.join(FILE)));
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result?;
        File::open(&self.root)?.sync_all()
    }
}

fn read_varint(input: &mut &[u8]) -> Option<usize> {
    let mut result = 0;
    for shift in (0..usize::BITS).step_by(7) {
        let (&byte, rest) = input.split_first()?;
        *input = rest;
        let bits = usize::from(byte & 0x7f);
        if bits > usize::MAX >> shift {
            return None;
        }
        result |= bits << shift;
        if byte & 0x80 == 0 {
            return Some(result);
        }
    }
    None
}

fn read_field<'a>(input: &mut &'a [u8], key: u8) -> Option<&'a [u8]> {
    if input.split_first().map(|(tag, _)| *tag) != Some(key) {
        return None;
    }
    *input = &input[1..];
    let length = read_varint(input)?;
    let (field, tail) = input.split_at_checked(length)?;
    *input = tail;
    Some(field)
}

fn decode(mut input: &[u8]) -> Option<Vec<(String, String)>> {
    let mut records = Vec::new();
    while !input.is_empty() {
        let mut entry = read_field(&mut input, 0x0a)?;
        let name = std::str::from_utf8(read_field(&mut entry, 0x0a)?).ok()?;
        let value = std::str::from_utf8(read_field(&mut entry, 0x12)?).ok()?;
        if !entry.is_empty()
            || !(name.starts_with(property_keys::PERSIST_PREFIX)
                || name.starts_with("next_boot.persist."))
        {
            return None;
        }
        records.push((name.to_owned(), value.to_owned()));
    }
    Some(records)
}

fn write_field(output: &mut Vec<u8>, key: u8, field: &[u8]) {
    output.push(key);
    let mut remaining = field.len();
    while remaining > 127 {
        output.push(remaining as u8 | 0x80);
        remaining >>= 7;
    }
    output.push(remaining as u8);
    output.extend_from_slice(field);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persistence_replays_staged_values_and_keeps_independent_stores() {
        // Other libtest cases may fork while this test holds the flock. In a
        // dedicated process the final close has no unrelated inherited peers.
        crate::shared::testing::isolated(
            module_path!(),
            "persistence_replays_staged_values_and_keeps_independent_stores",
            check_restart,
        );
    }

    fn check_restart() {
        let root = std::env::temp_dir().join(format!(
            "aether-property-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
        ));
        let one = root.join("one");
        let two = root.join("two");
        fs::create_dir_all(&one).unwrap();
        fs::create_dir(&two).unwrap();
        let mut before = Persistent::open(one.clone()).unwrap();
        before.set("persist.test.value", "old").unwrap();
        before.set("next_boot.persist.test.value", "new").unwrap();
        assert!(Persistent::open(one.clone()).is_err());
        assert!(
            Persistent::open(two)
                .unwrap()
                .boot_records()
                .next()
                .is_none()
        );
        drop(before);
        let mut restart = Persistent::open(one.clone()).unwrap();
        assert_eq!(
            restart.boot_records().collect::<Vec<_>>(),
            [("persist.test.value", "new")]
        );
        restart.complete_boot();
        drop(restart);
        let archived = Persistent::open(one).unwrap();
        assert_eq!(
            archived.records,
            [("persist.test.value".to_owned(), "new".to_owned())]
        );
        drop(archived);
        fs::remove_dir_all(root).unwrap();
    }
}
