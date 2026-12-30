//! What each file of a package is, and what Aether can do with it.

use crate::core::constants::units::KIB;

use super::{Component, ErrorKind, GappsError, Properties};
use crate::shared::algorithms::digest::digest_hex;
use crate::shared::codecs::zip::directory_offset;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::io::{self, Read};

const MAGIC: &[u8; 16] = b"APK Sig Block 42";
/// The end record of a ZIP with the longest comment.
const TAIL: usize = 22 + 0xffff;

const CHUNK: usize = 64 * KIB as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `signed` says that the block of a v2 or later signature is in place.
    /// Whether the signature is valid takes the verifier.
    App {
        signed: bool,
    },
    Overlay,
    JavaLibrary,
    NativeLibrary,
    Configuration,
    Speech,
    Other,
}

/// What can be done with a file, from its place and structure alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// May be installed if its signature proves valid.
    Candidate,
    /// Rebuilt by the distribution: only the original can be installed.
    NeedsOriginal,
    SystemConfiguration,
    Unsupported,
}

impl Kind {
    fn of(path: &str) -> Self {
        let folder = |name: &str| path.split('/').rev().skip(1).any(|part| part == name);
        let extension = path.rsplit_once('.').map_or("", |(_, extension)| extension);
        match extension {
            "apk" if folder("overlay") => Self::Overlay,
            "apk" => Self::App { signed: false },
            "jar" if folder("framework") => Self::JavaLibrary,
            "so" if folder("lib") || folder("lib64") => Self::NativeLibrary,
            "xml" if folder("etc") => Self::Configuration,
            _ if folder("srec") => Self::Speech,
            _ => Self::Other,
        }
    }

    pub fn group(self) -> Group {
        match self {
            Self::App { signed: true } => Group::Candidate,
            Self::App { signed: false } => Group::NeedsOriginal,
            Self::Overlay | Self::Configuration => Group::SystemConfiguration,
            Self::JavaLibrary | Self::NativeLibrary | Self::Speech | Self::Other => {
                Group::Unsupported
            }
        }
    }

    /// The reason for [`Kind::group`], to show to the user.
    pub fn reason(self) -> &'static str {
        match self {
            Self::App { signed: true } => {
                "tem o bloco de assinatura v2/v3, que ainda precisa ser verificado"
            }
            Self::App { signed: false } => {
                "não tem assinatura v2/v3; só o APK original pode ser instalado"
            }
            Self::Overlay => "troca recursos do sistema Android; não é usado",
            Self::Configuration => "configura o sistema Android; não concede nada no Aether",
            Self::JavaLibrary => "biblioteca de sistema, sem contrato no Aether",
            Self::NativeLibrary => "biblioteca nativa de sistema, sem app que a contenha",
            Self::Speech => "dados de voz da partição de sistema",
            Self::Other => "tipo de arquivo não reconhecido",
        }
    }
}

/// One file of a component.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub component: String,
    /// Below the folder of the component: `<variant>/<place in the system>`.
    pub path: String,
    pub size: u64,
    pub sha256: String,
    pub kind: Kind,
}

impl Item {
    pub(super) fn read(
        component: &str,
        path: &str,
        size: u64,
        content: &mut dyn Read,
        buffer: &mut Vec<u8>,
    ) -> io::Result<Self> {
        // Overlays are hashed like all other files but never become candidates.
        let kind = Kind::of(path);
        let mut scan = matches!(kind, Kind::App { .. }).then(SignatureScan::default);
        let mut hash = Sha256::new();
        buffer.resize(CHUNK, 0);
        loop {
            match content.read(buffer) {
                Ok(0) => break,
                Ok(n) => {
                    hash.update(&buffer[..n]);
                    if let Some(scan) = &mut scan {
                        scan.push(&buffer[..n]);
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(Self {
            component: component.to_owned(),
            path: path.to_owned(),
            size,
            sha256: digest_hex(&hash.finalize()),
            kind: scan.map_or(kind, |scan| Kind::App {
                signed: scan.finish(),
            }),
        })
    }

    /// Where the file would go on a phone, without the folder that tells the
    /// variants by screen density apart.
    pub fn place(&self) -> &str {
        self.path
            .split_once('/')
            .map_or(&*self.path, |(_, place)| place)
    }
}

/// Finds the signing block of an APK that passes by once: its magic ends
/// exactly where the central directory begins, which only the last bytes say.
#[derive(Default)]
struct SignatureScan {
    seen: u64,
    /// The last bytes seen, at least [`TAIL`] of them once there are as many.
    recent: Vec<u8>,
    /// Where each magic ended. More than a few is no real APK.
    ends: Vec<u64>,
}

impl SignatureScan {
    fn push(&mut self, bytes: &[u8]) {
        if self.recent.len() > 4 * TAIL {
            self.recent.drain(..self.recent.len() - TAIL);
        }
        let from = self.recent.len().saturating_sub(MAGIC.len() - 1);
        self.recent.extend_from_slice(bytes);
        self.seen += bytes.len() as u64;
        let first = self.seen - (self.recent.len() - from) as u64;
        for (at, window) in self.recent[from..].windows(MAGIC.len()).enumerate() {
            if window[0] == MAGIC[0] && window == MAGIC && self.ends.len() < 64 {
                self.ends.push(first + (at + MAGIC.len()) as u64);
            }
        }
    }

    fn finish(self) -> bool {
        let tail = &self.recent[self.recent.len().saturating_sub(TAIL)..];
        directory_offset(tail).is_some_and(|offset| self.ends.contains(&offset))
    }
}

/// Everything in a package, and what the package says of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inventory {
    /// Of the whole ZIP.
    pub sha256: String,
    pub size: u64,
    pub properties: Properties,
    pub components: Vec<Component>,
    pub outside: Vec<String>,
    pub items: Vec<Item>,
}

impl Inventory {
    pub fn opened(&self) -> u64 {
        self.items.iter().map(|item| item.size).sum()
    }

    pub fn count(&self, group: Group) -> usize {
        self.items
            .iter()
            .filter(|item| item.kind.group() == group)
            .count()
    }

    /// The places that several different files claim, such as the variants of
    /// an app by screen density. At most one of each can be used.
    pub fn alternatives(&self) -> BTreeMap<&str, Vec<&Item>> {
        let mut places: BTreeMap<&str, Vec<&Item>> = BTreeMap::new();
        for item in &self.items {
            places.entry(item.place()).or_default().push(item);
        }
        places.retain(|_, items| items.iter().any(|item| item.sha256 != items[0].sha256));
        places
    }
}

/// Keeps one of each file. The same path with other content is refused: no
/// reader could tell which of them the package means.
pub(super) fn merge(mut items: Vec<Item>) -> Result<Vec<Item>, GappsError> {
    // Borrow the keys only during validation. Retain in source order once
    // the map has gone away so no reference survives a move within items.
    let mut known = HashMap::with_capacity(items.len());
    let mut keep = Vec::with_capacity(items.len());
    for item in &items {
        let key = (item.component.as_str(), item.path.as_str());
        match known.insert(key, item.sha256.as_str()) {
            None => keep.push(true),
            Some(sha256) if sha256 == item.sha256 => keep.push(false),
            Some(_) => {
                return Err(GappsError::new(
                    ErrorKind::Conflict,
                    format!(
                        "`{}/{}` aparece duas vezes, com conteúdos diferentes",
                        item.component, item.path
                    ),
                ));
            }
        }
    }
    drop(known);
    let mut keep = keep.into_iter();
    items.retain(|_| keep.next().expect("one decision per item"));
    Ok(items)
}
