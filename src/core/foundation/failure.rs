//! Classe de uma falha, independente de quem a detecta e de como ela é
//! apresentada. A CLI converte a classe em código de saída.

/// Etapa em que uma operação foi recusada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureClass {
    /// A entrada foi recusada antes de qualquer código convidado executar.
    Rejected,
    /// O host recusou ou não confirmou uma operação.
    Host,
}
