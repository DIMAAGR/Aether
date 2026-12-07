//! Resultado da supervisão de um processo filho.

use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Termination {
    Exited(i32),
    Signaled { signal: i32, core_dumped: bool },
    TimedOut(Duration),
}

#[derive(Debug)]
pub struct Outcome {
    pub pid: u32,
    pub termination: Termination,
    pub stdout: String,
    pub stderr: String,
}
