//! Public APK diagnostics keep the inspection stage and ZIP cause distinct.
//! Preview, native-code admission and complete inspection use this mapping.
use crate::shared::codecs::zip::{ZipError, ZipErrorKind};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    Read,
    Archive,
    Manifest,
    Dex,
    Library,
}

impl ErrorKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Read => "leitura",
            Self::Archive => "zip",
            Self::Manifest => "manifesto",
            Self::Dex => "dex",
            Self::Library => "biblioteca",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApkError {
    pub kind: ErrorKind,
    pub message: String,
}

impl ApkError {
    pub(crate) fn read(error: std::io::Error) -> Self {
        Self::new(ErrorKind::Read, error.to_string())
    }

    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl fmt::Display for ApkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind.label(), self.message)
    }
}

impl std::error::Error for ApkError {}

impl From<ZipError> for ApkError {
    fn from(error: ZipError) -> Self {
        let detail = match error.kind {
            ZipErrorKind::Truncated => "truncado",
            ZipErrorKind::Malformed => "estrutura inválida",
            ZipErrorKind::Unsupported => "fora do recorte",
            ZipErrorKind::Duplicate => "entrada duplicada",
            ZipErrorKind::Path => "caminho inválido",
            ZipErrorKind::Limit => "limite",
            ZipErrorKind::Checksum => "integridade",
        };
        Self::new(ErrorKind::Archive, format!("{detail}: {}", error.message))
    }
}
