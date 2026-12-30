//! The Android identity of an inode of the session's `/data`.
//!
//! macOS does not let an ordinary process give a file to another user. On the
//! host every inode stays private to the person running Aether, and what
//! Android sees is recorded with it.
use crate::platforms::private_files::{self, Entry};
use std::{fs::File, io};

use crate::core::constants::android::storage::INODE_ATTRIBUTE as ATTRIBUTE;

/// Even malformed guest metadata disqualifies a host-only file.
pub(crate) fn has_guest_metadata(file: &File) -> io::Result<bool> {
    Ok(private_files::attribute(file, ATTRIBUTE)?.is_some())
}

const DELETED: &str = "==deleted==";
/// The names deleted_name makes, as a regex of one component. The sandbox
/// matcher has no interval operator, so the 32 digits are spelled out.
#[cfg(feature = "keystore")]
pub(crate) fn deleted_pattern() -> String {
    format!("{}{DELETED}", "[0-9a-f]".repeat(32))
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Identity {
    pub(crate) uid: u32,
    pub(crate) gid: u32,
    /// Permission bits, with set-group-ID and sticky.
    pub(crate) mode: u32,
    pub(crate) label: String,
}

impl Identity {
    fn encode(&self) -> Vec<u8> {
        let Self {
            uid,
            gid,
            mode,
            label,
        } = self;
        use std::fmt::Write;
        // Two decimal u32s, one octal u32 and three separators.
        const HEADER_MAX: usize = 10 + 10 + 11 + 3;
        let mut record = String::with_capacity(HEADER_MAX + label.len());
        write!(&mut record, "{uid} {gid} {mode:o} {label}").expect("writing to String");
        record.into_bytes()
    }

    pub(crate) fn decode(bytes: &[u8]) -> Option<Self> {
        let (uid, gid, mode, label) = Self::fields(bytes)?;
        Some(Self {
            uid,
            gid,
            mode,
            label: label.to_owned(),
        })
    }

    fn fields(bytes: &[u8]) -> Option<(u32, u32, u32, &str)> {
        let mut words = std::str::from_utf8(bytes).ok()?.split(' ');
        let uid = words.next()?.parse().ok()?;
        let gid = words.next()?.parse().ok()?;
        let mode = u32::from_str_radix(words.next()?, 8).ok()?;
        let label = words.next()?;
        words.next().is_none().then_some((uid, gid, mode, label))
    }

    fn recorded(value: Option<Vec<u8>>) -> io::Result<Self> {
        value
            .and_then(|bytes| Self::decode(&bytes))
            .ok_or_else(|| io::ErrorKind::InvalidData.into())
    }

    pub(crate) fn of(file: &File) -> io::Result<Self> {
        Self::recorded(private_files::attribute(file, ATTRIBUTE)?)
    }

    /// Recheck the pinned object without retaining a second copy of its label.
    pub(crate) fn verify(&self, file: &File) -> io::Result<()> {
        let bytes = private_files::attribute(file, ATTRIBUTE)?;
        let current = bytes
            .as_deref()
            .and_then(Self::fields)
            .ok_or(io::ErrorKind::InvalidData)?;
        if current != (self.uid, self.gid, self.mode, self.label.as_str()) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }

    pub(crate) fn of_entry(entry: &Entry) -> io::Result<Self> {
        Self::recorded(entry.attribute(ATTRIBUTE)?)
    }

    pub(crate) fn record(&self, file: &File) -> io::Result<()> {
        private_files::set_attribute(file, ATTRIBUTE, &self.encode())
    }

    pub(crate) fn record_entry(&self, entry: &Entry) -> io::Result<()> {
        entry.set_attribute(ATTRIBUTE, &self.encode())
    }
}

/// A name upstream gives to a directory on its way out. The session also gives
/// it to an inode that does not have an identity yet.
pub(crate) fn is_deleted_name(name: &[u8]) -> bool {
    name.ends_with(DELETED.as_bytes())
}

pub(crate) fn deleted_name() -> io::Result<String> {
    let mut nonce = [0; 16];
    crate::platforms::process::entropy(&mut nonce)?;
    Ok(format!("{:032x}{DELETED}", u128::from_ne_bytes(nonce)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_record_is_not_an_identity() {
        for bad in ["", "1 2 3", "1 2 8 x", "1 2 3 x y", "-1 2 3 x"] {
            assert_eq!(Identity::decode(bad.as_bytes()), None, "{bad}");
        }
    }
}
