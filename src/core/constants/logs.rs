//! Nomes de arquivos compartilhados pela coleta e leitura de diagnósticos.

pub(crate) const ACTIVATION: &str = "activation.jsonl";
pub(crate) const ACTIVITY_STDERR: &str = "activity-probe.stderr";
pub(crate) const AUTHORITY_STDERR: &str = "authority.stderr";
pub(crate) const AUTHORITY_STDOUT: &str = "authority.stdout";
pub(crate) const MANAGED_STDERR: &str = "managed.stderr";
pub(crate) const PREVIEW_STDERR: &str = "preview.stderr";
pub(crate) const PREVIEW_STDOUT: &str = "preview.stdout";
pub(crate) const REGIME: &str = "regime.json";
pub(crate) const STARTUP: &str = "startup.txt";

/// A leitura termina quando uma linha atinge o limite, incluindo o delimitador.
pub(crate) const LINE_LIMIT: usize = super::units::MIB as usize;
pub(crate) const GUEST_READ_LIMIT: u64 = 32 * super::units::MIB;
