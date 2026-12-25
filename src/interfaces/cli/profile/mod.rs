//! Aether Profiler CLI integration (`--profile` and `aether profile ...`).

pub(crate) mod options;
pub(crate) mod report;

pub(crate) use options::ProfileOptions;
pub(crate) use report::run_profile;
