//! Resultado de uma fase do diagnóstico e sua evidência.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Verified,
    Incompatible,
    Indeterminate,
}

#[derive(Debug)]
pub struct Check {
    pub state: State,
    pub phase: &'static str,
    pub evidence: String,
}

/// Admission uses the producer's classification, never the rendered evidence.
/// Doctor still reports the strict ELF verdict for deferred native checks.
pub(in crate::core) enum Finding {
    Verified(Check),
    Blocking(Check),
    NativeWarning(Check),
}

impl Finding {
    pub(in crate::core) fn new(
        state: State,
        phase: &'static str,
        evidence: impl Into<String>,
    ) -> Self {
        let check = Check::new(state, phase, evidence);
        match state {
            State::Verified => Self::Verified(check),
            State::Incompatible | State::Indeterminate => Self::Blocking(check),
        }
    }

    /// ADR 109 defers the per-library decision until the actual load.
    pub(in crate::core) fn native_warning(evidence: String) -> Self {
        Self::NativeWarning(Check::new(State::Incompatible, "elf", evidence))
    }

    pub(in crate::core) fn into_check(self) -> Check {
        match self {
            Self::Verified(check) | Self::Blocking(check) | Self::NativeWarning(check) => check,
        }
    }
}

impl Check {
    pub(in crate::core) fn new(
        state: State,
        phase: &'static str,
        evidence: impl Into<String>,
    ) -> Self {
        Self {
            state,
            phase,
            evidence: evidence.into(),
        }
    }
}
