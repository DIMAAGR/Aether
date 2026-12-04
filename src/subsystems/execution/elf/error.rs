//! Diagnósticos de admissão e resolução de símbolos ELF.

use std::fmt;

/// Categoria do diagnóstico, estável para a CLI e para os testes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// O arquivo não é ELF ou está truncado ou inconsistente.
    Format,
    /// ELF válido de outra arquitetura, classe ou tipo.
    Abi,
    /// Segmentos fora da granularidade de 16 KiB.
    Alignment,
    /// Recurso ELF válido que o recorte atual ainda não cobre.
    Unsupported,
    /// Símbolo ausente ou inadequado para chamada.
    Symbol,
}

impl ErrorKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Format => "formato",
            Self::Abi => "abi",
            Self::Alignment => "alinhamento",
            Self::Unsupported => "fora do recorte",
            Self::Symbol => "símbolo",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElfError {
    pub kind: ErrorKind,
    pub message: String,
}

impl ElfError {
    pub(super) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl fmt::Display for ElfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind.label(), self.message)
    }
}

impl std::error::Error for ElfError {}

pub(super) fn format_err(message: impl Into<String>) -> ElfError {
    ElfError::new(ErrorKind::Format, message)
}

pub(super) fn unsupported(message: impl Into<String>) -> ElfError {
    ElfError::new(ErrorKind::Unsupported, message)
}
