//! Administrative read model shared by the terminal dashboard and Studio.
//!
//! Everything here observes files the runtime and the test executor already
//! publish, or asks the `aether` command and the existing executor to act.
//! It never opens a volume, takes an environment lock or signals a process.
//!
//! Paths are relative to the workspace, which is the current directory of the
//! process. An interface selects it once with [`workspace::enter`].

pub mod actions;
pub mod board;
pub mod catalog;
pub mod format;
pub mod gates;
pub mod history;
pub mod host;
pub mod journal;
pub mod library;
pub mod meter;
pub mod records;
pub mod series;
pub mod sessions;
pub mod timeline;
pub mod watch;
pub mod workspace;

#[path = "../../../src/release.rs"]
mod release_label;

/// Release identity of the interfaces, kept equal to the root manifest.
pub mod release {
    pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
    pub fn valid(value: &str) -> bool {
        super::release_label::valid(value)
    }
    pub fn label(value: &str) -> String {
        super::release_label::label(value)
    }
}
