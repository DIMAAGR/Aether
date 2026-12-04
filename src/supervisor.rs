//! Supervisão do runner em processo filho (ADR 003).
//!
//! O pai inicia o filho com ambiente vazio e sem stdin, limita a saída
//! capturada, encerra e recolhe o filho no timeout e relata como ele
//! terminou. Uma falha do código convidado encerra somente o filho.

use std::io::{self, Read};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// Limite de bytes capturados de cada fluxo do filho.
pub const OUTPUT_LIMIT: u64 = 1024 * 1024;

const POLL_INTERVAL: Duration = Duration::from_millis(5);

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

/// Executa `program args` como filho e espera até `timeout`.
pub fn run(program: &Path, args: &[String], timeout: Duration) -> io::Result<Outcome> {
    let mut child = Command::new(program)
        .args(args)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let pid = child.id();

    let stdout = capture(child.stdout.take().expect("stdout configurado como pipe"));
    let stderr = capture(child.stderr.take().expect("stderr configurado como pipe"));
    let termination = wait(&mut child, timeout)?;

    Ok(Outcome {
        pid,
        termination,
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

fn capture(stream: impl Read + Send + 'static) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut limited = stream.take(OUTPUT_LIMIT);
        let _ = limited.read_to_end(&mut bytes);
        // Esvazia o restante para o filho não bloquear em um pipe cheio.
        let _ = io::copy(&mut limited.into_inner(), &mut io::sink());
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

fn wait(child: &mut Child, timeout: Duration) -> io::Result<Termination> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(match (status.code(), status.signal()) {
                (Some(code), _) => Termination::Exited(code),
                (None, Some(signal)) => Termination::Signaled {
                    signal,
                    core_dumped: status.core_dumped(),
                },
                (None, None) => unreachable!("status sem código nem sinal"),
            });
        }
        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            return Ok(Termination::TimedOut(timeout));
        }
        thread::sleep(POLL_INTERVAL);
    }
}

/// Nome do sinal para o diagnóstico.
pub fn signal_name(signal: i32) -> &'static str {
    match signal {
        libc::SIGILL => "SIGILL",
        libc::SIGTRAP => "SIGTRAP",
        libc::SIGABRT => "SIGABRT",
        libc::SIGBUS => "SIGBUS",
        libc::SIGFPE => "SIGFPE",
        libc::SIGKILL => "SIGKILL",
        libc::SIGSEGV => "SIGSEGV",
        libc::SIGSYS => "SIGSYS",
        libc::SIGTERM => "SIGTERM",
        _ => "sinal",
    }
}
