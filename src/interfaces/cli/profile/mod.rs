//! Aether Profiler CLI integration (`--profile` and `aether profile ...`).

#[cfg(feature = "telemetry")]
mod next;
#[cfg(feature = "telemetry")]
mod opening;
pub(crate) mod options;
pub(crate) mod report;
mod request;

#[cfg(feature = "telemetry")]
pub(super) use next::{USAGE as NEXT_USAGE, run as run_next};
pub(crate) use options::ProfileOptions;
#[cfg(any(test, not(feature = "telemetry")))]
pub(crate) use report::run_profile;
#[cfg(any(test, feature = "telemetry"))]
use report::run_profile_with;
pub(crate) use request::*;

#[cfg(feature = "telemetry")]
pub(super) fn launch(request: &ProfileRequest, default: aether::activity::Regime) -> i32 {
    run_profile_with(request, |intent| opening::run(intent, default))
}

#[cfg(test)]
mod reconstrucao_profile_cli;
