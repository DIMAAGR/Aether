//! The components that an application turned on or off for itself. The record
//! lives outside Android's data tree and belongs to the package, also after
//! an update.

use crate::core::constants::units::KIB;

use super::{AdmittedApp, private_files, volume};
use crate::android::package::authority::SaveComponents;
use std::{io, path::Path};

const RECORD: &[u8] = b"quickcore-components";

const MAX_RECORD: usize = 80 * KIB as usize;

/// What was kept, and how to keep a new record.
pub(super) fn prepare(
    lease: &volume::Lease,
    store: &Path,
    owner: [u8; 16],
    app: AdmittedApp,
) -> io::Result<(String, SaveComponents)> {
    let header = format!("{}\n", app.package());
    let bytes = match private_files::read_object(&lease.root, RECORD, MAX_RECORD) {
        Ok((bytes, _)) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error),
    };
    // Validate the whole record even on a package mismatch. Restore can
    // consume the matching record's buffer without copying it to a new one.
    let mut kept = String::from_utf8(bytes).map_err(|_| io::ErrorKind::InvalidData)?;
    if kept.starts_with(&header) {
        kept.drain(..header.len());
    } else {
        kept = String::new();
    }
    let enter = lease.revisit(store, owner);
    let save = move |states: &str| {
        let root = enter()?;
        let record = format!("{header}{states}");
        private_files::publish(&root, RECORD, record.as_bytes(), true).map(drop)
    };
    Ok((kept, Box::new(save)))
}
