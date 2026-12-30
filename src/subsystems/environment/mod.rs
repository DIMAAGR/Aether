//! Where an app lives on the host: the `.aet` container format.
//! No host API beyond the file system, and nothing here executes an app.

mod container;
mod manifest;

pub use container::{Failure, Report, Rule, validate};
#[cfg(feature = "keystore")]
pub(crate) use manifest::{FIRST_BASE, MAX_SPLITS};
pub use manifest::{
    Details, MANIFEST_LIMIT, MANIFEST_NAME, Manifest, ManifestInstallSource, PACKAGE_LIMIT,
    container_package,
};
