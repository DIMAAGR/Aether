//! Validation of an AET container as a plain directory.
//!
//! The rules run in order and the first broken one ends the validation: the
//! manifest and the paths are settled before any byte of the APK is read.
//! This is a report for people and tools. A session does not trust it: it
//! reads the same manifest again through descriptors it keeps open.
use super::manifest::{MANIFEST_LIMIT, MANIFEST_NAME, Manifest};
use crate::shared::algorithms::digest::sha256_hex;
use crate::subsystems::android::package::{self, Inventory, MAX_APK_SIZE};
use std::fmt;
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    Directory,
    ManifestMissing,
    ManifestSize,
    ManifestSyntax,
    Schema,
    Field,
    Path,
    Link,
    ApkMissing,
    ApkSize,
    Hash,
    ApkInvalid,
    Identity,
    /// The host refused to read. Nothing was proved about the container.
    Unreadable,
}

impl Rule {
    pub fn label(self) -> &'static str {
        match self {
            Self::Directory => "diretório",
            Self::ManifestMissing => "manifest ausente",
            Self::ManifestSize => "limite do manifest",
            Self::ManifestSyntax => "sintaxe do manifest",
            Self::Schema => "schema",
            Self::Field => "campo do manifest",
            Self::Path => "caminho",
            Self::Link => "link simbólico",
            Self::ApkMissing => "APK ausente",
            Self::ApkSize => "limite do APK",
            Self::Hash => "hash do APK",
            Self::ApkInvalid => "APK inválido",
            Self::Identity => "identidade do APK",
            Self::Unreadable => "leitura",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub rule: Rule,
    pub detail: String,
}

impl Failure {
    pub(super) fn new(rule: Rule, detail: impl Into<String>) -> Self {
        Self {
            rule,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.rule.label(), self.detail)
    }
}

impl std::error::Error for Failure {}

#[derive(Debug)]
pub struct Report {
    pub manifest: Manifest,
    pub inventory: Inventory,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Directory,
    File,
}

/// Never follows a link, not even one that points inside the container.
fn entry(root: &Path, name: &str, kind: Kind, missing: Rule) -> Result<u64, Failure> {
    let metadata = match root.join(name).symlink_metadata() {
        Ok(metadata) => metadata,
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            return Err(Failure::new(missing, name));
        }
        Err(e) => return Err(Failure::new(Rule::Unreadable, format!("{name}: {e}"))),
    };
    if metadata.is_symlink() {
        return Err(Failure::new(Rule::Link, name));
    }
    let (found, expected) = match kind {
        Kind::Directory => (metadata.is_dir(), "diretório"),
        Kind::File => (metadata.is_file(), "arquivo regular"),
    };
    if !found {
        return Err(Failure::new(
            Rule::Path,
            format!("{name}: esperado {expected}"),
        ));
    }
    Ok(metadata.len())
}

fn read(root: &Path, name: &str, limit: u64, oversize: Rule) -> Result<Vec<u8>, Failure> {
    let failed = |e: std::io::Error| Failure::new(Rule::Unreadable, format!("{name}: {e}"));
    let mut bytes = Vec::new();
    File::open(root.join(name))
        .map_err(failed)?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if bytes.len() as u64 > limit {
        return Err(Failure::new(
            oversize,
            format!("{name}: mais de {limit} bytes"),
        ));
    }
    Ok(bytes)
}

/// The digest was just taken from these same bytes to prove the manifest.
fn inspect(bytes: &[u8], digest: &str) -> Result<Inventory, package::ApkError> {
    package::inspect_with_arm64_native_compat_and_digest(bytes, Some(digest), |_, _| {})
}

/// Checks the container without executing or changing anything.
pub fn validate(path: &Path) -> Result<Report, Failure> {
    // Rebuilding the path drops a trailing slash, which would follow a link.
    let root: std::path::PathBuf = path.components().collect();
    match root.symlink_metadata() {
        Ok(m) if m.is_symlink() => {
            return Err(Failure::new(Rule::Link, "a própria pasta do container"));
        }
        Ok(m) if m.is_dir() => (),
        Ok(_) => {
            return Err(Failure::new(
                Rule::Directory,
                "o container precisa ser uma pasta",
            ));
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Err(Failure::new(Rule::Directory, "pasta inexistente"));
        }
        Err(e) => return Err(Failure::new(Rule::Unreadable, e.to_string())),
    }
    let size = entry(&root, MANIFEST_NAME, Kind::File, Rule::ManifestMissing)?;
    if size > MANIFEST_LIMIT as u64 {
        return Err(Failure::new(
            Rule::ManifestSize,
            format!("{size} bytes, limite de {MANIFEST_LIMIT}"),
        ));
    }
    let manifest = Manifest::parse(&read(
        &root,
        MANIFEST_NAME,
        MANIFEST_LIMIT as u64,
        Rule::ManifestSize,
    )?)?;
    // A link in any optional area would let an operation write elsewhere.
    for area in ["native", "data", "metadata", "resources", "runtime"] {
        match entry(&root, area, Kind::Directory, Rule::Directory) {
            Err(e) if e.rule != Rule::Directory => return Err(e),
            _ => (),
        }
    }
    for (at, _) in manifest.base.match_indices('/') {
        entry(
            &root,
            &manifest.base[..at],
            Kind::Directory,
            Rule::ApkMissing,
        )?;
    }
    let size = entry(&root, &manifest.base, Kind::File, Rule::ApkMissing)?;
    if size > MAX_APK_SIZE {
        return Err(Failure::new(Rule::ApkSize, format!("{size} bytes")));
    }
    let bytes = read(&root, &manifest.base, MAX_APK_SIZE, Rule::ApkSize)?;
    let digest = sha256_hex(&bytes);
    if digest != manifest.sha256 {
        return Err(Failure::new(
            Rule::Hash,
            format!("manifest {}, arquivo {digest}", manifest.sha256),
        ));
    }
    let inventory =
        inspect(&bytes, &digest).map_err(|e| Failure::new(Rule::ApkInvalid, e.to_string()))?;
    let differs = |name: &str, declared: &str, found: &str| {
        Err(Failure::new(
            Rule::Identity,
            format!("{name}: manifest {declared:?}, APK {found:?}"),
        ))
    };
    let apk = &inventory.manifest;
    if manifest.package != apk.package {
        return differs("pacote", &manifest.package, &apk.package);
    }
    if let Some(details) = &manifest.details {
        let code = apk.version_code.unwrap_or_default();
        if details.version_code != code {
            return differs(
                "versão",
                &details.version_code.to_string(),
                &code.to_string(),
            );
        }
        if details.version_name != apk.version_name {
            return differs(
                "nome da versão",
                details.version_name.as_deref().unwrap_or_default(),
                apk.version_name.as_deref().unwrap_or_default(),
            );
        }
        let mut abis: Vec<_> = inventory.abis().into_iter().map(str::to_owned).collect();
        for (name, sha256) in &details.splits {
            let path = manifest.split_path(name);
            entry(&root, &path, Kind::File, Rule::ApkMissing)?;
            let bytes = read(&root, &path, MAX_APK_SIZE, Rule::ApkSize)?;
            let digest = sha256_hex(&bytes);
            if digest != *sha256 {
                let detail = format!("{path}: manifest {sha256}, arquivo {digest}");
                return Err(Failure::new(Rule::Hash, detail));
            }
            let split = inspect(&bytes, &digest)
                .map_err(|e| Failure::new(Rule::ApkInvalid, format!("{path}: {e}")))?;
            let found = &split.manifest;
            if (&found.package, found.version_code, found.split.as_ref())
                != (&apk.package, apk.version_code, Some(name))
            {
                return differs("split", name, found.split.as_deref().unwrap_or_default());
            }
            abis.extend(split.abis().into_iter().map(str::to_owned));
        }
        abis.sort_unstable();
        abis.dedup();
        if details.abis != abis {
            return differs("ABIs", &details.abis.join(", "), &abis.join(", "));
        }
    }
    Ok(Report {
        manifest,
        inventory,
    })
}
