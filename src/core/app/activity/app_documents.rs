//! The files that the user keeps open to one application. The record lives
//! outside Android's data tree and holds paths of the host, which the app
//! never sees.
use super::{AdmittedApp, private_files, verify_owner, volume};
use crate::android::activity::authority::Documents;
use std::{io, path::Path};

const RECORD: &[u8] = b"quickcore-documents";
const MAX_RECORD: usize = 256 * 1024;

pub(super) fn prepare(
    lease: &volume::Lease,
    store: &Path,
    owner: [u8; 16],
    app: AdmittedApp,
) -> io::Result<Documents> {
    // The package owns its grants, also after an update.
    let header = format!("{}\n", app.package()).into_bytes();
    let records = match private_files::read_object(&lease.root, RECORD, MAX_RECORD) {
        Ok((bytes, _)) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error),
    };
    let kept = records.strip_prefix(header.as_slice()).unwrap_or_default();
    let binding = lease.binding;
    let path = store.to_owned();
    Ok(Documents::new(
        kept,
        Box::new(move |records| {
            let root = binding.checked(&path)?;
            verify_owner(&path, &root, &owner)?;
            // The next read limits the entire record, including its owner.
            // Reject excess before copying the caller's serialized grants.
            if header.len().saturating_add(records.len()) > MAX_RECORD {
                return Err(io::ErrorKind::QuotaExceeded.into());
            }
            let bytes = [header.as_slice(), records].concat();
            private_files::publish(&root, RECORD, &bytes, true).map(drop)
        }),
    ))
}
