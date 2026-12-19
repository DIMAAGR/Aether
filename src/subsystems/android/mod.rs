//! Contratos e artefatos do Android: pacotes APK e seus componentes.

pub mod admission;
pub(crate) mod activity;
pub mod audio;
#[cfg(feature = "keystore")]
mod binary_xml;
pub(crate) mod binder;
pub mod display;
pub(crate) mod facades;
pub mod gatekeeper;
pub mod graphics_allocator;
pub mod health;
pub(crate) mod inode;
pub mod installd;
#[cfg(feature = "keystore")]
pub mod keystore;
pub mod lmkd;
pub mod netd;
pub mod package;
pub(crate) mod permissions;
#[doc(hidden)]
pub mod properties;
pub mod runtime;
#[cfg(feature = "keystore")]
pub(crate) mod settings;
pub(crate) mod suspend_blocker;
#[cfg(feature = "keystore")]
pub(crate) mod user_settings;

#[doc(hidden)]
pub use binder::host_service::artd::observe_artd;

pub mod storaged;
#[doc(hidden)]
pub mod visual_fixture;
pub mod vold;
pub(crate) mod zygote;
