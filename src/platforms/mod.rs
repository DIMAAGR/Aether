//! Primitivas do hospedeiro por capacidade.

mod macos;
#[cfg(feature = "alloc-profile")]
pub use macos::alloc_profile;
#[cfg(feature = "keystore")]
pub(crate) use macos::key_wrapping;
#[cfg(feature = "zephyr-core")]
pub(crate) use macos::metal;
#[cfg(feature = "rust-window")]
pub(crate) use macos::run_window;

#[doc(hidden)]
pub use macos::stages;

// A seleção do backend de cada capacidade fica nesta fronteira.
#[cfg(feature = "keystore")]
pub(crate) use macos::{
    app_launcher, iosurface_hub, legacy_digest, runtime, session_control, session_meeting, trace,
    trust_store, user_display,
};
pub(crate) use macos::{
    confinement, directory_changes, fd_events, idle_sleep, inet, locale, memory, memory_pressure,
    packet_stream, power_source, private_files, process, process_identity, signals, table_query,
    thread_pointer, thread_policy, tree_changes, unix_rights, unix_stream, wait_address,
    window_actions,
};
