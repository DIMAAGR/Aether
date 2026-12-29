//! Distributions of the Google apps, read from the ZIP that the user brings
//! (AET-227, ADR 115). The ZIP is data: it is opened for reading only, nothing
//! of it runs, and nothing is written.
//!
//! What a package is comes from its content and never from its name. A layout
//! that no real package has proven is refused by name.

use crate::shared::codecs::zip::ZipFile;
use std::{fmt, fs::File, io};

mod archive;
mod inventory;
mod open_gapps;
mod render;
mod snapshot;

pub use inventory::{Group, Inventory, Item, Kind};
pub use open_gapps::Properties;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// An app, which is a ZIP too. The installer takes it.
    Apk,
    /// Not a distribution that Aether knows.
    Unknown,
    /// In a layout that was not proven, or a part of a format not read here.
    Unsupported,
    /// Cut short, or a sum or a structure that does not match.
    Corrupt,
    /// A link, or a path that leaves its folder.
    Unsafe,
    /// Larger than any real package.
    Limit,
    /// The same file twice, with different content.
    Conflict,
    /// The ZIP changed while it was read.
    Changed,
    Io,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GappsError {
    pub kind: ErrorKind,
    pub message: String,
}

impl GappsError {
    fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    fn within(mut self, component: &str) -> Self {
        self.message = format!("componente `{component}`: {}", self.message);
        self
    }
}

impl fmt::Display for GappsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for GappsError {}

impl From<io::Error> for GappsError {
    fn from(error: io::Error) -> Self {
        let kind = match error.kind() {
            io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => ErrorKind::Corrupt,
            io::ErrorKind::InvalidInput => ErrorKind::Unsafe,
            io::ErrorKind::Unsupported => ErrorKind::Unsupported,
            io::ErrorKind::FileTooLarge => ErrorKind::Limit,
            _ => ErrorKind::Io,
        };
        Self::new(kind, error.to_string())
    }
}

/// One compressed piece of the package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Component {
    /// As the package names it, for example `gmscore-all`.
    pub name: String,
    /// The folder of the ZIP: `Core`, `GApps` or `Optional`.
    pub group: String,
    /// Bytes inside the ZIP.
    pub compressed: u64,
    entry: String,
}

/// What tells whether a file is still the one that was opened.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    size: u64,
    inode: u64,
    modified: (i64, i64),
}

/// A recognized package. Opening it reads the directory of the ZIP and two
/// small files. Each component is decompressed only when asked for.
pub struct Distribution {
    file: File,
    stamp: Stamp,
    zip: ZipFile,
    properties: Properties,
    components: Vec<Component>,
    outside: Vec<String>,
}

#[cfg(test)]
mod tests;
