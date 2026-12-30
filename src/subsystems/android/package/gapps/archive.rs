//! Own archive recognition and bounded traversal. Readers share the open
//! descriptor and check its stamp after use, even when the path has changed.

use crate::core::constants::android::apk::MANIFEST_ENTRY;
use crate::core::constants::units::{GIB, KIB, MIB};

use super::{Component, Distribution, ErrorKind, GappsError, Properties, Stamp, open_gapps};
use crate::shared::codecs::{
    lzip::{Limits, LzipReader},
    tar::TarReader,
    zip::ZipFile,
};
use std::{
    fs::File,
    io::{self, Read},
    os::unix::fs::MetadataExt,
};

/// The build of Open GApps compresses with this dictionary.

const DICTIONARY: u32 = 128 * MIB as u32;
const MAX_COMPONENT: u64 = 2 * GIB;
const MAX_FILE: u64 = GIB;
const MAX_UPDATER: u64 = 64 * KIB;
const MAX_RECORDS: usize = 4096;
const RATIO: u64 = 200;

impl Stamp {
    fn of(m: &std::fs::Metadata) -> Self {
        Self {
            size: m.len(),
            inode: m.ino(),
            modified: (m.mtime(), m.mtime_nsec()),
        }
    }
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
        if zip.find(MANIFEST_ENTRY).is_some() {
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
    pub(super) fn walk(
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

    pub(super) fn unchanged(&self) -> Result<(), GappsError> {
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
        && let Some(updater) = zip.find(UPDATER).filter(|e| e.size <= MAX_UPDATER)
        && String::from_utf8_lossy(&zip.read(updater, MAX_UPDATER)?)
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
