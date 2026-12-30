//! Administrative read model shared by the terminal dashboard and Studio.
//!
//! Everything here observes files the runtime and the test executor already
//! publish, or asks the `aether` command and the existing executor to act.
//! It never opens a volume, takes an environment lock or signals a process.
//!
//! Paths are relative to the workspace, which is the current directory of the
//! process. An interface selects it once with [`workspace::enter`].

#[path = "../../../src/core/constants/telemetry/wire.rs"]
mod trace_wire;
#[path = "../../../src/core/constants/units/bytes.rs"]
mod units;

pub mod actions;
pub mod art;
pub mod bench;
pub mod board;
pub mod builds;
pub mod catalog;
pub mod faults;
pub mod format;
#[path = "../../../src/core/constants/gates.rs"]
mod gate_keys;
#[path = "../../../src/core/contracts/gate_snapshot.rs"]
mod gate_snapshot;
pub mod gates;
pub mod history;
pub mod host;
pub mod journal;
pub mod library;
mod limited_file;
pub mod meter;
pub mod records;
pub mod runs;
pub mod series;
pub mod services;
pub mod sessions;
pub mod timeline;
pub mod traces;
pub mod watch;
pub mod windows;
pub mod workspace;

#[path = "../../../src/release.rs"]
mod release_label;

/// Release identifiers, in the format of the root manifest.
pub mod release {
    pub fn valid(value: &str) -> bool {
        super::release_label::valid(value)
    }
    pub fn label(value: &str) -> String {
        super::release_label::label(value)
    }
}
