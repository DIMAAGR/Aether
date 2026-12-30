//! Supervisão do runner em processo filho (ADR 003).
//!
//! O pai inicia o filho com ambiente vazio e sem stdin, limita a saída
//! capturada, encerra e recolhe o filho no timeout e relata como ele
//! terminou. Uma falha do código convidado encerra somente o filho.

use std::io::{self, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use crate::core::constants::units::MIB;
use crate::core::services::supervision::Running;
use crate::platforms::process::{signal_exit, wait_for_exit};

pub use crate::core::contracts::supervision::{Outcome, Termination};
pub use crate::platforms::process::signal_name;

#[cfg(feature = "keystore")]
impl Running {
    /// Sem captura. O chamador mantém a guarda do filho ao expirar o prazo.
    pub(super) fn wait_exit(&mut self, timeout: Duration) -> io::Result<std::process::ExitStatus> {
        wait_for_exit(&mut self.0, timeout, [], |_, _| {})?
            .ok_or_else(|| io::ErrorKind::TimedOut.into())
    }

    pub(super) fn wait_success(mut self, name: &str, timeout: Duration) -> io::Result<()> {
        let status = self.wait_exit(timeout)?;
        if !status.success() {
            return Err(io::Error::other(format!("{name}: {status}")));
        }
        Ok(())
    }
}

/// Limite de bytes capturados de cada fluxo do filho.
pub const OUTPUT_LIMIT: u64 = MIB;

/// Executa `program args` como filho e espera até `timeout`.
pub fn run(program: &Path, args: &[String], timeout: Duration) -> io::Result<Outcome> {
    let mut child = Running(
        crate::platforms::process::sealed(program)
            .args(args)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?,
    );
    let pid = child.0.id();

    let stdout = child.0.stdout.take().expect("stdout configurado como pipe");
    let stderr = child.0.stderr.take().expect("stderr configurado como pipe");
    let mut output = [Vec::new(), Vec::new()];
    let termination = wait(
        &mut child,
        timeout,
        [stdout.as_fd(), stderr.as_fd()],
        &mut output,
    )?;
    let [out, err] = output;
    Ok(Outcome {
        pid,
        termination,
        stdout: finish(stdout, out)?,
        stderr: finish(stderr, err)?,
    })
}

// NOTE_EXIT pode chegar antes do último evento de leitura. Após recolher
// o filho só interessa o que já está no pipe, mesmo se outro escritor existir.
fn finish(stream: impl Read, mut bytes: Vec<u8>) -> io::Result<String> {
    let remaining = OUTPUT_LIMIT - bytes.len() as u64;
    if remaining != 0 {
        match stream.take(remaining).read_to_end(&mut bytes) {
            Err(error) if error.kind() != io::ErrorKind::WouldBlock => return Err(error),
            _ => {}
        }
    }
    Ok(crate::shared::codecs::utf8::decode_lossy(bytes))
}

fn wait(
    child: &mut Running,
    timeout: Duration,
    pipes: [BorrowedFd<'_>; 2],
    output: &mut [Vec<u8>; 2],
) -> io::Result<Termination> {
    let status = match wait_for_exit(&mut child.0, timeout, pipes, |index, chunk| {
        // Continuar drenando depois do limite evita bloquear o escritor.
        let bytes = &mut output[index];
        let keep = chunk.len().min(OUTPUT_LIMIT as usize - bytes.len());
        bytes.extend_from_slice(&chunk[..keep]);
    }) {
        Ok(Some(status)) => status,
        Ok(None) => {
            child.cancel_and_wait()?;
            return Ok(Termination::TimedOut(timeout));
        }
        Err(error) => {
            // The observer failure remains primary even if cleanup fails.
            if let Err(cleanup) = child.cancel_and_wait() {
                let _ = writeln!(io::stderr(), "runner cleanup failed: {:?}", cleanup.kind());
            }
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

    #[cfg(feature = "keystore")]
    #[test]
    fn deadline_leaves_the_live_child_owned() -> io::Result<()> {
        let mut child = Running(
            crate::platforms::process::sealed("/bin/sleep")
                .arg("30")
                .spawn()?,
        );
        assert_eq!(
            child.wait_exit(Duration::ZERO).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        assert!(child.try_wait()?.is_none());
        child.cancel_and_wait()?;
        Ok(())
    }

    #[cfg(feature = "keystore")]
    #[test]
    fn caller_selects_status_or_named_failure() -> io::Result<()> {
        let spawn = || {
            crate::platforms::process::sealed("/bin/sh")
                .args(["-c", "exit 23"])
                .spawn()
                .map(Running)
        };
        let timeout = Duration::from_secs(3);
        assert_eq!(spawn()?.wait_exit(timeout)?.code(), Some(23));
        let error = spawn()?.wait_success("fixture", timeout).unwrap_err();
        assert!(error.to_string().starts_with("fixture: "));
        assert!(error.to_string().contains("23"));
        Ok(())
    }

    #[test]
    fn full_capture_reuses_its_buffer() {
        let bytes = vec![b'x'; OUTPUT_LIMIT as usize];
        let original = bytes.as_ptr();
        let text = finish(io::empty(), bytes).unwrap();
        assert_eq!(text.len(), OUTPUT_LIMIT as usize);
        assert_eq!(text.as_ptr(), original);
    }

    #[test]
    fn capture_replaces_a_codepoint_split_by_the_limit() {
        let bytes = vec![b'x'; OUTPUT_LIMIT as usize - 1];
        let text = finish("é".as_bytes(), bytes).unwrap();
        assert_eq!(&text[OUTPUT_LIMIT as usize - 1..], "�");
    }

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
    fn drains_both_streams_past_the_capture_limit() {
        let count = OUTPUT_LIMIT * 2;
        let script = format!(
            "/usr/bin/head -c {count} /dev/zero >&2 & /usr/bin/head -c {count} /dev/zero && wait"
        );
        let outcome = run(
            Path::new("/bin/sh"),
            &["-c".into(), script],
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(outcome.termination, Termination::Exited(0));
        for stream in [outcome.stdout, outcome.stderr] {
            assert_eq!(stream.len() as u64, OUTPUT_LIMIT);
            assert!(stream.bytes().all(|b| b == 0));
        }
    }

    #[test]
    fn pipe_eof_does_not_complete_the_child() {
        let outcome = run(
            Path::new("/bin/sh"),
            &[
                "-c".into(),
                "printf done; exec 1>&- 2>&-; exec /bin/sleep 5".into(),
            ],
            Duration::from_millis(250),
        )
        .unwrap();
        assert_eq!(
            outcome.termination,
            Termination::TimedOut(Duration::from_millis(250))
        );
        assert_eq!(outcome.stdout, "done");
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
