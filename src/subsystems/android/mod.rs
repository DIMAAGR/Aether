//! Contratos e artefatos do Android: pacotes APK e seus componentes.

pub(crate) mod activity;
pub mod admission;
pub mod audio;
mod binary_xml;
pub(crate) mod binder;
#[cfg(test)]
mod capture;
pub mod display;
pub(crate) mod facades;
pub use facades::accounts;
pub mod gatekeeper;
pub mod graphics_allocator;
pub mod health;
pub(crate) mod inode;
pub mod installd;
pub(crate) mod intent;
#[cfg(feature = "keystore")]
pub mod keystore;
pub mod lmkd;
pub mod netd;
pub mod package;
pub(crate) mod permissions;
#[doc(hidden)]
pub mod properties;
pub mod runtime;
pub(crate) mod settings;
pub(crate) mod suspend_blocker;
#[cfg(feature = "keystore")]
pub(crate) mod user_settings;

#[doc(hidden)]
pub use binder::host_service::artd::observe_artd;

pub mod storaged;
mod uuid;
#[doc(hidden)]
pub mod visual_fixture;
pub mod vold;
pub(crate) mod web;
pub(crate) mod zygote;
