//! Grafia comum aos diagnósticos do ELF e das regiões do host.
//! O chamador escolhe os bits declarados, observados ou efetivos. Somente
//! o texto é compartilhado, sem converter tipos nem conceder permissões.

/// A ordem dos argumentos é a ordem de leitura, independente da ABI.
/// A tabela permite uma única entrega ao formatador, inclusive para `---`.
pub(crate) const fn text(read: bool, write: bool, execute: bool) -> &'static str {
    const LABELS: [&str; 8] = ["---", "--x", "-w-", "-wx", "r--", "r-x", "rw-", "rwx"];
    LABELS[((read as usize) << 2) | ((write as usize) << 1) | execute as usize]
}
