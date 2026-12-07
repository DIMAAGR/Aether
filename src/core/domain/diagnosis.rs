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
