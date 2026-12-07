//! Primitivas do hospedeiro por capacidade.

mod macos;

// A seleção do backend de cada capacidade fica nesta fronteira.
pub(crate) use macos::{memory, process, signals, thread_pointer, unix_stream, wait_address};
