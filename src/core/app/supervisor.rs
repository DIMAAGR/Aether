//! Supervisão do runner em processo filho (ADR 003).
//!
//! O pai inicia o filho com ambiente vazio e sem stdin, limita a saída
//! capturada, encerra e recolhe o filho no timeout e relata como ele
//! terminou. Uma falha do código convidado encerra somente o filho.

use std::io::{self, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::core::constants::units::MIB;
use crate::platforms::process::{signal_exit, wait_for_exit};

pub use crate::core::contracts::supervision::{Outcome, Termination};
pub use crate::platforms::process::signal_name;

/// Limite de bytes capturados de cada fluxo do filho.
pub const OUTPUT_LIMIT: u64 = MIB;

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
    let status = match wait_for_exit(child, timeout) {
        Ok(Some(status)) => status,
        Ok(None) => {
            child.kill()?;
            child.wait()?;
            return Ok(Termination::TimedOut(timeout));
        }
        Err(error) => {
            // Failure to arm the observer must not orphan the runner.
            let _ = child.kill();
            child.wait()?;
            return Err(error);
        }
    };
    Ok(match (status.code(), signal_exit(&status)) {
        (Some(code), _) => Termination::Exited(code),
        (None, Some((signal, core_dumped))) => Termination::Signaled {
            signal,
            core_dumped,
        },
        (None, None) => unreachable!("status sem código nem sinal"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observes_short_lived_child_and_preserves_both_streams() {
        let result = run(
            Path::new("/bin/sh"),
            &["-c".into(), "printf out; printf err >&2; exit 23".into()],
            Duration::from_secs(2),
        )
        .unwrap();
        assert_eq!(result.termination, Termination::Exited(23));
        assert_eq!(
            (result.stdout.as_str(), result.stderr.as_str()),
            ("out", "err")
        );
    }

    #[test]
    fn timeout_kills_and_reaps_the_child() {
        // Filho finito: mesmo uma regressão no deadline termina sozinha.
        let limit = Duration::from_millis(50);
        let outcome = run(Path::new("/bin/sleep"), &["5".into()], limit).unwrap();
        assert_eq!(outcome.termination, Termination::TimedOut(limit));
        // SAFETY: waitpid consulta apenas o PID do filho criado pelo teste.
        // WNOHANG não bloqueia e o ponteiro nulo dispensa o status.
        let result = unsafe {
            libc::waitpid(
                outcome.pid as libc::pid_t,
                std::ptr::null_mut(),
                libc::WNOHANG,
            )
        };
        assert_eq!(result, -1);
        assert_eq!(
            io::Error::last_os_error().raw_os_error(),
            Some(libc::ECHILD)
        );
    }
}
