//! The components that an application turned on or off for itself. The record
//! lives outside Android's data tree and belongs to the package, also after
//! an update.
use super::{AdmittedApp, private_files, verify_owner, volume};
use crate::android::package::authority::SaveComponents;
use std::{io, path::Path};

const RECORD: &[u8] = b"quickcore-components";
const MAX_RECORD: usize = 80 * 1024;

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
    let kept = String::from_utf8(bytes).map_err(|_| io::ErrorKind::InvalidData)?;
    let kept = kept.strip_prefix(&header).unwrap_or_default().to_owned();
    let binding = lease.binding;
    let path = store.to_owned();
    let save = move |states: &str| {
        let root = binding.checked(&path)?;
        verify_owner(&path, &root, &owner)?;
        let record = format!("{header}{states}");
        private_files::publish(&root, RECORD, record.as_bytes(), true).map(drop)
    };
    Ok((kept, Box::new(save)))
}
