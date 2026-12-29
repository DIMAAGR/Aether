//! Distributions of the Google apps, read from the ZIP that the user brings
//! (AET-227, ADR 115). The ZIP is data: it is opened for reading only, nothing
//! of it runs, and nothing is written.
//!
//! What a package is comes from its content and never from its name. A layout
//! that no real package has proven is refused by name.

use crate::shared::algorithms::digest::digest_hex;
use crate::shared::codecs::lzip::{Limits, LzipReader};
use crate::shared::codecs::tar::TarReader;
use crate::shared::codecs::zip::ZipFile;
use sha2::{Digest, Sha256};
use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::os::unix::fs::{FileExt, MetadataExt};

mod inventory;
mod open_gapps;
mod render;

pub use inventory::{Group, Inventory, Item, Kind};
pub use open_gapps::Properties;

/// The build of Open GApps compresses with this dictionary.
const DICTIONARY: u32 = 128 << 20;
const MAX_COMPONENT: u64 = 2 << 30;
const MAX_FILE: u64 = 1 << 30;
const MAX_TOTAL: u64 = 16 << 30;
const MAX_RECORDS: usize = 4096;
const RATIO: u64 = 200;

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

impl Stamp {
    fn of(m: &std::fs::Metadata) -> Self {
        Self {
            size: m.len(),
            inode: m.ino(),
            modified: (m.mtime(), m.mtime_nsec()),
        }
    }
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

impl Distribution {
    /// Recognizes the package in `file` by its content.
    pub fn open(file: File) -> Result<Self, GappsError> {
        // Check type and capture the initial stamp from one observation.
        // unchanged() must sample again after consuming the archive.
        let meta = file.metadata()?;
        if !meta.is_file() {
            return Err(GappsError::new(ErrorKind::Unknown, "não é um arquivo"));
        }
        let stamp = Stamp::of(&meta);
        let zip = ZipFile::open(file.try_clone()?)?;
        if let Some(bad) = (zip.entries().iter()).find(|e| e.name.contains(char::is_control)) {
            return Err(GappsError::new(
                ErrorKind::Unsafe,
                format!(
                    "caminho `{}` com caractere de controle",
                    bad.name.escape_debug()
                ),
            ));
        }
        if zip.find("AndroidManifest.xml").is_some() {
            return Err(GappsError::new(
                ErrorKind::Apk,
                "é um APK, e não uma distribuição GApps",
            ));
        }
        let Some(properties) = open_gapps::recognize(&zip)? else {
            return Err(unproven(&zip)?);
        };
        let (components, outside) = open_gapps::components(&zip)?;
        Ok(Self {
            file,
            stamp,
            zip,
            properties,
            components,
            outside,
        })
    }

    pub fn properties(&self) -> &Properties {
        &self.properties
    }

    pub fn components(&self) -> &[Component] {
        &self.components
    }

    /// Files of the ZIP that belong to no component: the installer, its tools
    /// and the signature of the ZIP. Aether uses none of them.
    pub fn outside(&self) -> &[String] {
        &self.outside
    }

    /// Hands every file of `component` to `visit`, in order. Success means
    /// that the component was read to its end and that all its sums match;
    /// what `visit` saw before that is not to be trusted.
    fn walk(
        &self,
        component: &Component,
        mut visit: impl FnMut(&str, u64, &mut dyn Read) -> Result<(), GappsError>,
    ) -> Result<(), GappsError> {
        let mut run = || {
            let entry = self
                .zip
                .find(&component.entry)
                .ok_or_else(|| GappsError::new(ErrorKind::Unknown, "não pertence a este pacote"))?;
            let limits = Limits {
                dictionary: DICTIONARY,
                output: MAX_COMPONENT,
                ratio: RATIO,
            };
            let mut tar =
                TarReader::new(LzipReader::new(self.zip.reader(entry), limits), MAX_RECORDS);
            while let Some(entry) = tar.next_entry()? {
                if entry.path.contains(char::is_control) {
                    return Err(GappsError::new(
                        ErrorKind::Unsafe,
                        format!(
                            "caminho `{}` com caractere de controle",
                            entry.path.escape_debug()
                        ),
                    ));
                }
                let inside = match entry.path.strip_prefix(&component.name) {
                    Some("") if entry.directory => continue,
                    Some(rest) => rest.strip_prefix('/'),
                    None => None,
                };
                let inside = inside.ok_or_else(|| {
                    GappsError::new(
                        ErrorKind::Unsupported,
                        format!("`{}` está fora da pasta do componente", entry.path),
                    )
                })?;
                if entry.directory {
                    continue;
                }
                if entry.size > MAX_FILE {
                    return Err(GappsError::new(
                        ErrorKind::Limit,
                        format!(
                            "`{}` tem {} bytes; máximo {MAX_FILE}",
                            entry.path, entry.size
                        ),
                    ));
                }
                visit(inside, entry.size, &mut tar)?;
            }
            Ok(())
        };
        run().map_err(|e: GappsError| e.within(&component.name))?;
        self.unchanged()
    }

    /// The files of one component. Decompresses it, and it alone.
    pub fn inspect(&self, component: &Component) -> Result<Vec<Item>, GappsError> {
        let mut items = Vec::new();
        self.walk(component, |path, size, content| {
            items.push(Item::read(&component.name, path, size, content)?);
            Ok(())
        })?;
        if items.is_empty() {
            return Err(GappsError::new(ErrorKind::Corrupt, "vazio").within(&component.name));
        }
        inventory::merge(items)
    }

    /// Copies one file, named as [`Item::path`], into `sink`. Discard what the
    /// sink received if this fails.
    pub fn copy(
        &self,
        component: &Component,
        path: &str,
        sink: &mut dyn io::Write,
    ) -> Result<u64, GappsError> {
        let mut copied = None;
        self.walk(component, |found, _, content| {
            if found != path {
                return Ok(());
            }
            // The second name already proves a conflict. Writing its body
            // could mask that error with an unrelated sink failure.
            if copied.is_some() {
                return Err(GappsError::new(
                    ErrorKind::Conflict,
                    format!("`{path}` aparece mais de uma vez"),
                ));
            }
            copied = Some(io::copy(content, sink)?);
            Ok(())
        })?;
        copied.ok_or_else(|| {
            GappsError::new(ErrorKind::Unknown, format!("`{path}` não existe"))
                .within(&component.name)
        })
    }

    /// Everything in the package. Decompresses the components one by one, and
    /// calls `progress` before each with how many are done.
    pub fn inventory(
        &self,
        mut progress: impl FnMut(usize, &Component),
    ) -> Result<Inventory, GappsError> {
        let sha256 = self.sha256()?;
        let (mut items, mut total) = (Vec::new(), 0u64);
        for (done, component) in self.components.iter().enumerate() {
            progress(done, component);
            let found = self.inspect(component)?;
            total = found
                .iter()
                .fold(total, |sum, item| sum.saturating_add(item.size));
            if total > MAX_TOTAL {
                return Err(GappsError::new(
                    ErrorKind::Limit,
                    format!("o pacote aberto passa de {MAX_TOTAL} bytes"),
                ));
            }
            items.extend(found);
        }
        Ok(Inventory {
            sha256,
            size: self.stamp.size,
            properties: self.properties.clone(),
            components: self.components.clone(),
            outside: self.outside.clone(),
            items: inventory::merge(items)?,
        })
    }

    fn sha256(&self) -> Result<String, GappsError> {
        let (mut hash, mut at) = (Sha256::new(), 0);
        let mut buffer = vec![0; 1 << 20];
        while at < self.stamp.size {
            match self.file.read_at(&mut buffer, at)? {
                0 => break,
                n => {
                    hash.update(&buffer[..n]);
                    at += n as u64;
                }
            }
        }
        self.unchanged()?;
        Ok(digest_hex(&hash.finalize()))
    }

    fn unchanged(&self) -> Result<(), GappsError> {
        if Stamp::of(&self.file.metadata()?) != self.stamp {
            return Err(GappsError::new(
                ErrorKind::Changed,
                "o arquivo mudou durante a leitura",
            ));
        }
        Ok(())
    }
}

/// Why a ZIP that is not Open GApps is refused.
fn unproven(zip: &ZipFile) -> io::Result<GappsError> {
    const UPDATER: &str = "META-INF/com/google/android/update-binary";
    let has = |prefix: &str| zip.entries().iter().any(|e| e.name.starts_with(prefix));
    let known = |name: &str| {
        GappsError::new(
            ErrorKind::Unsupported,
            format!("é {name}, um formato que o Aether ainda não lê"),
        )
    };
    if zip.find("build.prop").is_some()
        && has("system/")
        && let Some(updater) = zip.find(UPDATER).filter(|e| e.size <= 64 * 1024)
        && String::from_utf8_lossy(&zip.read(updater, 64 * 1024)?)
            .contains("MindTheGapps installer")
    {
        return Ok(known("MindTheGapps"));
    }
    if zip.find(UPDATER).is_some() && has("AppSet/") {
        return Ok(known("NikGapps"));
    }
    Ok(GappsError::new(
        ErrorKind::Unknown,
        "não é uma distribuição GApps conhecida",
    ))
}

#[cfg(test)]
mod tests;
