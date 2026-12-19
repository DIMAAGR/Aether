//! Android runtime integration of a hosted ART process (ADR 080, AET-156).
//!
//! The pinned `libandroid_runtime.so` owns every framework JNI binding and its
//! state. Each role receives a fixed set of small integration libraries,
//! built from `native/` by `native/build.sh`, that bind the process VM and
//! call the original registrations. The role is resolved once per process;
//! JNI calls never pass through this module.
mod profile;
mod specialization;

pub use profile::{ASSETS, CLASS_LOADER, HOST_DIRECTORY, Integration, QUEUE, Role};
pub use specialization::{USER_APP_HIDDEN_API_POLICY, art_disabled_changes};
