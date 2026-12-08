//! Primitivas do hospedeiro por capacidade.

mod macos;

// A seleção do backend de cada capacidade fica nesta fronteira.
pub(crate) use macos::{
    fd_events, memory, private_files, process, signals, thread_pointer, thread_policy, unix_rights,
    unix_stream, wait_address,
};
