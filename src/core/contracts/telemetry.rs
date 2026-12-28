//! Identificadores opacos fornecidos pelo dono da sessão. Nunca autorizam
//! operações. Apenas metadados estáticos do produto entram no catálogo.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Context {
    pub session: u64,
    pub generation: u64,
    pub process: u64,
    pub pid: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Site {
    pub name: &'static str,
    pub module: &'static str,
    pub file: &'static str,
    pub line: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Outcome {
    Point,
    Returned,
    Ok,
    Error,
    Panicked,
}

/// Uma medição concluída. CPU, espera e alocação são opcionais e nunca
/// inferidas do tempo de parede. Os tempos usam a mesma base monotônica.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Metrics {
    pub bytes: u64,
    pub cpu_ns: Option<u64>,
    pub wait_ns: Option<u64>,
    pub allocations: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Event {
    pub site: Site,
    pub thread: u64,
    pub trace: u64,
    pub span: u64,
    pub parent: Option<u64>,
    pub start_ns: u64,
    pub end_ns: u64,
    pub metrics: Metrics,
    pub outcome: Outcome,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Loss {
    pub full: u64,
    pub disconnected: u64,
    pub invalid: u64,
    pub depth: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StartError {
    Disabled,
    Capacity,
}
