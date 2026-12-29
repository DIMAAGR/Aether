//! Composição e política de término do processo convidado descartável.
mod admission;
mod entry;
use admission::{Profile, probe_impl};
mod artifact;
pub use artifact::Artifact;

use crate::platforms::thread_pointer::{ARTD, SERVICE_MANAGER, Strategy};
use crate::subsystems::{
    execution::{
        elf::{PAGE_SIZE, ProcessImage},
        process::{
            self, BIONIC_BOOTSTRAP_INTERP, BIONIC_INTERP, InterpreterLoad, Invocation, MainLoad,
            PROBE_INTERP, PreparedProcess,
        },
    },
    linux,
};
use std::{io, io::Write};

/// # Safety
/// The caller must uphold the selected profile's image and process requirements.
unsafe fn probe_entry(
    bytes: &[u8],
    profile: Profile,
    resolve: impl FnOnce(&str) -> io::Result<Option<Vec<u8>>>,
    arg: &str,
    env: &str,
    out: &mut impl Write,
) -> Result<i64, Box<dyn std::error::Error>> {
    // SAFETY: admission gets the original profile and images. Both arrays
    // remain in scope for the synchronous call.
    unsafe {
        probe_impl(
            bytes,
            profile,
            resolve,
            Invocation {
                argv: &["aether-entry", arg],
                env: &[env],
                stack_pages: 4,
                cwd: "/",
            },
            out,
        )
    }
}

/// Mede apenas as imagens próprias da prova e o bootstrap upstream identificado.
/// O resolvedor recebe o caminho PT_INTERP no ambiente Android.
///
/// # Safety
/// O executável e o intérprete cooperativo devem ser as fixtures verificadas:
/// usam apenas o bloco de entrada fornecido, conservam x29 e devolvem o
/// controle sincronicamente. O linker Bionic segue pelo diagnóstico separado.
pub unsafe fn probe(
    bytes: &[u8],
    resolve: impl FnOnce(&str) -> io::Result<Option<Vec<u8>>>,
    arg: &str,
    env: &str,
    out: &mut impl Write,
) -> Result<i64, Box<dyn std::error::Error>> {
    // SAFETY: encaminha as mesmas imagens e o contrato da função pública.
    unsafe { probe_entry(bytes, Profile::Tls, resolve, arg, env, out) }
}

/// Controle sem adaptação da AET-012. Serve para comparar a mesma carga.
///
/// # Safety
/// Os artefatos e o callback seguem as mesmas invariantes de [`probe`].
pub unsafe fn measure_original_prefix(
    bytes: &[u8],
    resolve: impl FnOnce(&str) -> io::Result<Option<Vec<u8>>>,
    arg: &str,
    env: &str,
    out: &mut impl Write,
) -> Result<i64, Box<dyn std::error::Error>> {
    // SAFETY: o driver valida os mesmos bytes e a ABI cooperativa.
    unsafe { probe_entry(bytes, Profile::Original, resolve, arg, env, out) }
}

/// Executa o bootstrap no filho dedicado. Uma syscall desconhecida encerra o filho.
///
/// # Safety
/// Exige um processo descartável com uma única thread, o PIE e o linker de
/// referência verificados pelo driver. A função pode encerrar o processo.
pub unsafe fn bootstrap_worker(
    bytes: &[u8],
    resolve: impl FnOnce(&str) -> io::Result<Option<Vec<u8>>>,
    arg: &str,
    env: &str,
    out: &mut impl Write,
    tls: Strategy,
    trace: bool,
) -> Result<i64, Box<dyn std::error::Error>> {
    // SAFETY: a entrada está limitada à fixture de bootstrap identificada por hash.
    unsafe {
        probe_entry(
            bytes,
            Profile::LinuxWorker { tls, trace },
            resolve,
            arg,
            env,
            out,
        )
    }
}

/// Executa um dos pontos de entrada M03 identificados por SHA-256.
///
/// # Safety
/// O chamador fornece o linker original, um namespace de recursos verificado
/// e um filho descartável e sem código de terceiros. A função pode encerrar o
/// processo.
pub unsafe fn launch_worker(
    bytes: &[u8],
    resolve: impl FnOnce(&str) -> io::Result<Option<Vec<u8>>>,
    argv: &[&str],
    env: &[&str],
    cwd: &str,
    out: &mut impl Write,
) -> Result<i64, Box<dyn std::error::Error>> {
    // SAFETY: este ponto de entrada preserva o perfil M03 com trace ativo.
    unsafe { launch_worker_with_trace(bytes, resolve, argv, env, cwd, true, out) }
}

/// Executa um ponto de entrada M03 com seleção explícita do trace de syscalls.
///
/// # Safety
/// O chamador fornece o linker original, um namespace de recursos verificado
/// e um filho descartável e sem código de terceiros. A função pode encerrar o
/// processo.
pub unsafe fn launch_worker_with_trace(
    bytes: &[u8],
    resolve: impl FnOnce(&str) -> io::Result<Option<Vec<u8>>>,
    argv: &[&str],
    env: &[&str],
    cwd: &str,
    trace: bool,
    out: &mut impl Write,
) -> Result<i64, Box<dyn std::error::Error>> {
    if argv.is_empty() {
        return Err("argv do processo convidado está vazio".into());
    }
    // SAFETY: o perfil valida a identidade do PIE e aplica os gates do M02.
    unsafe {
        probe_impl(
            bytes,
            Profile::LinuxWorker {
                tls: Strategy::PRODUCTION,
                trace,
            },
            resolve,
            Invocation {
                argv,
                env,
                stack_pages: 64,
                cwd,
            },
            out,
        )
    }
}

#[inline(never)]
extern "C" fn bionic_worker_boundary(entry: usize) {
    std::hint::black_box(entry);
}

// Ponto de observação para a prova em depurador, antes da transferência.
// O caminho normal mantém o TLS da thread Darwin sob controle do host.
#[inline(never)]
fn bionic_boundary(entry: usize, sp: usize, cell: usize, adapted: bool) -> String {
    std::hint::black_box(cell);
    if adapted {
        return "bootstrap Bionic pendente: entrada preparada para observação".into();
    }
    format!("bootstrap Bionic pendente: TLS inicial (TPIDR_EL0), entrada {entry:#x}, SP {sp:#x}")
}
