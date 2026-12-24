//! Lado Mac dos roteiros de memória Linux (AET-015): cada passo atravessa
//! `aether::linux::syscall`, a mesma fronteira que a ponte `svc` do bootstrap
//! usa. O formato está em tests/fixtures/linux-memory/README.md.
//!
//! Todos os passos executam antes da primeira linha impressa, como no runner
//! Android, para que a saída não aloque no meio do roteiro.
use aether::linux;
use std::{collections::HashMap, process::ExitCode};

const MMAP: u64 = 222;
const MPROTECT: u64 = 226;
const MUNMAP: u64 = 215;
const MREMAP: u64 = 216;
const PRCTL: u64 = 167;
const PR_SET_VMA: u64 = 0x5356_4d41;
const MAP_FIXED: u64 = 0x10;
const MREMAP_FIXED: u64 = 0x2;

fn value(token: &str, labels: &HashMap<String, u64>) -> Result<u64, String> {
    if let Some(reference) = token.strip_prefix('@') {
        let (label, offset) = reference.split_once('+').unwrap_or((reference, "0"));
        let base = labels
            .get(label)
            .ok_or_else(|| format!("rótulo desconhecido: {label}"))?;
        return Ok(base.wrapping_add(number(offset)?));
    }
    number(token)
}

fn number(token: &str) -> Result<u64, String> {
    let parsed = match token.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => token
            .parse::<u64>()
            .ok()
            .or_else(|| token.parse::<i64>().ok().map(|v| v as u64)),
    };
    parsed.ok_or_else(|| format!("valor inválido: {token}"))
}

fn outcome(result: i64) -> String {
    if result < 0 {
        format!("erro {}", -result)
    } else {
        result.to_string()
    }
}

fn run(script: &str) -> Result<(Vec<String>, i64), Box<dyn std::error::Error>> {
    let mut labels = HashMap::new();
    let mut lines = Vec::with_capacity(64);
    let mut last = 0;
    for line in script.lines() {
        let line = line.split('#').next().unwrap_or_default();
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let [label, op, args @ ..] = tokens.as_slice() else {
            continue;
        };
        let args = args
            .iter()
            .map(|t| value(t, &labels))
            .collect::<Result<Vec<_>, _>>()?;
        let mut regs = [0u64; 6];
        regs[..args.len().min(6)].copy_from_slice(&args[..args.len().min(6)]);
        let observed = match (*op, args.as_slice()) {
            ("sinal", []) => {
                super::signal_context::probe()?;
                last = 0;
                "sinal SIGSEGV pilha=alt mascara=ok contexto=ok retorno=42 sem_handler=SIGSEGV"
                    .into()
            }
            ("runtime", [at]) => {
                assert_eq!(linux::syscall(160, [*at, 0, 0, 0, 0, 0])?, 0);
                // SAFETY: ambas as strings terminam dentro da estrutura de saída.
                let fields = unsafe {
                    (
                        std::ffi::CStr::from_ptr(*at as *const _),
                        std::ffi::CStr::from_ptr((*at + 4 * 65) as *const _),
                    )
                };
                assert_eq!(fields, (c"Linux", c"aarch64"));
                assert_eq!(linux::syscall(113, [0, *at, 0, 0, 0, 0])?, 0);
                // SAFETY: timespec foi escrito na página RW da fixture.
                let (seconds, nanos) =
                    unsafe { ((*at as *const i64).read(), ((*at + 8) as *const i64).read()) };
                assert!(seconds >= 1_700_000_000 && (0..1_000_000_000).contains(&nanos));
                // SAFETY: buffer anônimo RW, exclusivo, com o tamanho da string.
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        c"m03-probe".to_bytes_with_nul().as_ptr(),
                        *at as *mut u8,
                        10,
                    )
                };
                assert_eq!(linux::syscall(167, [15, *at, 0, 0, 0, 0])?, 0);
                assert_eq!(linux::syscall(167, [16, *at + 16, 0, 0, 0, 0])?, 0);
                // SAFETY: PR_GET_NAME escreveu a string no buffer de 16 bytes.
                let name = unsafe { std::ffi::CStr::from_ptr((*at + 16) as *const _) };
                assert_eq!(name, c"m03-probe");
                last = 0;
                "runtime Linux aarch64 realtime nome=ok".into()
            }
            ("madvise" | "msync" | "seek", [_, _, _]) => {
                let nr = match *op {
                    "madvise" => 233,
                    "msync" => 227,
                    _ => 62,
                };
                let result = linux::syscall(nr, regs)?;
                last = result.min(0);
                format!("{op} {}", outcome(result))
            }
            ("chamada", [nr, rest @ ..]) if rest.len() <= 6 => {
                let mut regs = [0u64; 6];
                regs[..rest.len()].copy_from_slice(rest);
                let result = linux::syscall(*nr, regs)?;
                last = result.min(0);
                format!("chamada {}", outcome(result))
            }
            ("grava32" | "grava64", [addr, value]) => {
                // SAFETY: o roteiro só grava palavras alinhadas em páginas RW dele.
                unsafe {
                    if *op == "grava32" {
                        (*addr as *mut u32).write_volatile(*value as u32);
                    } else {
                        (*addr as *mut u64).write_volatile(*value);
                    }
                }
                format!("{op} ok")
            }
            ("tempo", [address]) => {
                let read = || -> Result<(i64, i64), Box<dyn std::error::Error>> {
                    if linux::syscall(113, [6, *address, 0, 0, 0, 0])? != 0 {
                        return Err("clock monotônico recusado".into());
                    }
                    let at = *address as *const i64;
                    // SAFETY: a estrutura de saída é de uma página RW própria.
                    Ok(unsafe { (at.read(), at.add(1).read()) })
                };
                let before = read()?;
                std::thread::sleep(std::time::Duration::from_millis(30));
                let after = read()?;
                let elapsed =
                    i128::from(after.0 - before.0) * 1_000_000_000 + i128::from(after.1 - before.1);
                if elapsed < 10_000_000 || !(0..1_000_000_000).contains(&after.1) {
                    return Err("relógio monotônico fora da ordem esperada".into());
                }
                last = 0;
                "tempo intervalo monotônico".into()
            }
            ("concorrencia", [first, second, address]) => {
                let start = std::sync::Barrier::new(2);
                std::thread::scope(|scope| {
                    let start = &start;
                    let threads = [*first, *second]
                        .into_iter()
                        .enumerate()
                        .map(|(i, fd)| {
                            scope.spawn(move || {
                                let at = *address + i as u64;
                                start.wait();
                                let step = |expected| {
                                    assert_eq!(
                                        linux::syscall(63, [fd, at, 1, 0, 0, 0]).unwrap(),
                                        1
                                    );
                                    // SAFETY: cada thread tem um byte RW diferente.
                                    assert_eq!(unsafe { (at as *const u8).read() }, expected);
                                };
                                step(b'#');
                                step(b' ');
                            })
                        })
                        .collect::<Vec<_>>();
                    for thread in threads {
                        thread.join().expect("descritor concorrente");
                    }
                });
                last = 0;
                "concorrencia cursores independentes".into()
            }
            ("threads", []) => {
                super::linux_threads::probe(&mut lines);
                last = 0;
                "threads ok".into()
            }
            ("pagina", []) => {
                // SAFETY: sysconf não acessa memória do chamador.
                let host = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as usize;
                if host != linux::PAGE_SIZE {
                    return Err(format!("página do host {host} diferente do convidado").into());
                }
                format!("pagina {}", linux::PAGE_SIZE)
            }
            ("mmap", [addr, _, _, flags, _, _]) => {
                let result = linux::syscall(MMAP, regs)?;
                last = result.min(0);
                if result < 0 {
                    format!("mmap {}", outcome(result))
                } else {
                    labels.insert(label.to_string(), result as u64);
                    let page = linux::PAGE_SIZE as u64;
                    match (result as u64 % page, flags & MAP_FIXED != 0) {
                        (0, true) if result as u64 == *addr => "mmap endereco fixo".into(),
                        (0, false) => "mmap endereco".into(),
                        _ => format!("mmap endereco inesperado {result:#x}"),
                    }
                }
            }
            (
                "abre" | "abre_path" | "abre_rx" | "fora" | "abre_urandom" | "abre_null",
                [buffer],
            ) => {
                let path: &[u8] = match *op {
                    "abre" => b"/fixture/roteiro\0",
                    "abre_path" => b"/proc/self/exe\0",
                    "abre_rx" => b"/fixture/native-probe.so\0",
                    "abre_urandom" => b"/dev/urandom\0",
                    "abre_null" => b"/dev/null\0",
                    _ => b"/fora-do-perfil\0",
                };
                // SAFETY: o roteiro fornece um buffer anônimo RW, exclusivo,
                // grande o suficiente para os caminhos constantes da fixture.
                unsafe {
                    std::ptr::copy_nonoverlapping(path.as_ptr(), *buffer as *mut u8, path.len());
                }
                let flags = 0o2000000 | if *op == "abre_path" { 0o10000000 } else { 0 };
                let result = linux::syscall(56, [(-100i64) as u64, *buffer, flags, 0, 0, 0])?;
                last = result.min(0);
                if result >= 0 {
                    labels.insert(label.to_string(), result as u64);
                    "abre descritor".into()
                } else {
                    format!("abre {}", outcome(result))
                }
            }
            ("acessa" | "acessa_fora", [buffer, mode]) => {
                let path: &[u8] = if *op == "acessa" {
                    b"/dev/urandom\0"
                } else {
                    b"/fora-do-perfil\0"
                };
                // SAFETY: o roteiro fornece um buffer anônimo RW, exclusivo.
                unsafe {
                    std::ptr::copy_nonoverlapping(path.as_ptr(), *buffer as *mut u8, path.len());
                }
                let result = linux::syscall(48, [(-100i64) as u64, *buffer, *mode, 0, 0, 0])?;
                last = result.min(0);
                format!("acesso {}", outcome(result))
            }
            ("rng", [_, _, _]) | ("scheduler", [_]) => {
                let result = linux::syscall(if *op == "rng" { 278 } else { 120 }, regs)?;
                last = result.min(0);
                format!("{op} {}", outcome(result))
            }
            ("entropia", [left, right]) => {
                // SAFETY: a fixture aloca e preenche ambas as faixas antes da leitura.
                let distinct = unsafe {
                    std::slice::from_raw_parts(*left as *const u8, 40)
                        != std::slice::from_raw_parts(*right as *const u8, 40)
                };
                format!("amostras distintas {distinct}")
            }
            ("flags", [_, _]) => {
                let result = linux::syscall(25, regs)?;
                last = result.min(0);
                format!("flags {}", outcome(result))
            }
            ("link", [fd, name, dst, limit]) => {
                let key = format!("/proc/self/fd/{fd}\0");
                // SAFETY: os dois buffers de dados da fixture não se sobrepõem.
                unsafe { std::ptr::copy_nonoverlapping(key.as_ptr(), *name as *mut u8, key.len()) };
                let result = linux::syscall(78, [(-100i64) as u64, *name, *dst, *limit, 0, 0])?;
                last = result.min(0);
                if result >= 0 {
                    let expected = b"/fixture/roteiro";
                    let n = expected.len().min(*limit as usize);
                    // SAFETY: o destino RW tem espaço para o resultado limitado.
                    let observed =
                        unsafe { std::slice::from_raw_parts(*dst as *const u8, result as usize) };
                    assert_eq!(observed, &expected[..n]);
                    "link alvo da fixture".into()
                } else {
                    format!("link {}", outcome(result))
                }
            }
            ("readlink_urandom" | "readlink_null", [name, dst, limit]) => {
                let path: &[u8] = if *op == "readlink_urandom" {
                    b"/dev/urandom\0"
                } else {
                    b"/dev/null\0"
                };
                // SAFETY: o roteiro dispõe de buffers RW distintos para caminho e destino.
                unsafe {
                    std::ptr::copy_nonoverlapping(path.as_ptr(), *name as *mut u8, path.len())
                };
                let result = linux::syscall(78, [(-100i64) as u64, *name, *dst, *limit, 0, 0])?;
                last = result.min(0);
                format!("{op} {}", outcome(result))
            }
            ("stat_path" | "stat_urandom" | "stat_null", [address, name]) => {
                let path: &[u8] = match *op {
                    "stat_urandom" => b"/dev/urandom\0",
                    "stat_null" => b"/dev/null\0",
                    _ => b"/proc/self/exe\0",
                };
                // SAFETY: o buffer da fixture aceita este caminho e seu NUL.
                unsafe {
                    std::ptr::copy_nonoverlapping(path.as_ptr(), *name as *mut u8, path.len())
                };
                let result = linux::syscall(79, [(-100i64) as u64, *name, *address, 0, 0, 0])?;
                last = result.min(0);
                format!("{op} {}", outcome(result))
            }
            ("stat", [_, address]) => {
                let result = linux::syscall(80, regs)?;
                last = result.min(0);
                if result == 0 {
                    // SAFETY: o roteiro fornece uma área RW exclusiva de 128 bytes.
                    let bytes = unsafe { std::slice::from_raw_parts(*address as *const u8, 128) };
                    let kind = u32::from_le_bytes(bytes[16..20].try_into().unwrap()) & 0o170000;
                    let len = u64::from_le_bytes(bytes[48..56].try_into().unwrap());
                    format!("stat tipo {kind:o} tamanho {len}")
                } else {
                    format!("stat {}", outcome(result))
                }
            }
            ("fecha", [_]) | ("read", [_, _, _]) | ("pread", [_, _, _, _]) => {
                let nr = match *op {
                    "fecha" => 57,
                    "read" => 63,
                    _ => 67,
                };
                let result = linux::syscall(nr, regs)?;
                last = result.min(0);
                format!("{op} {}", outcome(result))
            }
            ("chama", [address]) => {
                assert_eq!(
                    linux::effective_protection(*address as usize)?.as_deref(),
                    Some("r-x")
                );
                // SAFETY: o único roteiro que chama código aponta para o
                // Native Probe admitido por SHA-256 e para o símbolo conhecido.
                let probe: unsafe extern "C" fn() -> u32 =
                    unsafe { std::mem::transmute(*address as usize) };
                // SAFETY: ABI sem argumentos e retorno uint32 da fixture.
                format!("chama {}", unsafe { probe() })
            }
            ("set_tid_address", [_]) => {
                let result = linux::syscall(96, regs)?;
                let tid = linux::syscall(178, [0; 6])?;
                if result <= 0 || result != tid || tid != i64::from(std::process::id()) {
                    return Err("set_tid_address não devolveu o tid inicial".into());
                }
                last = 0;
                "set_tid_address tid inicial".into()
            }
            ("mremap", [_, _, _, flags, new]) => {
                let result = linux::syscall(MREMAP, regs)?;
                last = result.min(0);
                if result < 0 {
                    format!("mremap {}", outcome(result))
                } else {
                    labels.insert(label.to_string(), result as u64);
                    if flags & MREMAP_FIXED != 0 && result as u64 == *new {
                        "mremap endereco fixo".into()
                    } else {
                        "mremap endereco".into()
                    }
                }
            }
            ("mprotect", [_, _, _]) | ("munmap", [_, _]) => {
                let nr = if *op == "munmap" { MUNMAP } else { MPROTECT };
                let result = linux::syscall(nr, regs)?;
                last = result.min(0);
                format!("{op} {}", outcome(result))
            }
            ("nomeia", [addr, len]) => {
                let result = linux::syscall(PRCTL, [PR_SET_VMA, 0, *addr, *len, 0, 0])?;
                last = result.min(0);
                format!("nomeia {}", outcome(result))
            }
            ("protecao", [addr]) => match linux::effective_protection(*addr as usize)? {
                Some(p) => format!("protecao {p}"),
                None => "protecao ausente".into(),
            },
            ("escreve", [addr]) => {
                // SAFETY: o roteiro só grava em páginas RW criadas por ele.
                unsafe { (*addr as *mut u8).write_volatile(0x5a) };
                "escreve ok".into()
            }
            ("le", [addr]) => {
                // SAFETY: o roteiro só lê páginas legíveis criadas por ele.
                let byte = unsafe { (*addr as *const u8).read_volatile() };
                format!("le {byte}")
            }
            _ => return Err(format!("passo inválido: {line}").into()),
        };
        lines.push(format!("memoria: {label} {observed}"));
    }
    Ok((lines, last))
}

pub(super) fn child(args: &[String]) -> ExitCode {
    let [path] = args else {
        return ExitCode::from(2);
    };
    let script = match std::fs::read(path) {
        Ok(bytes) => {
            println!("sha256: {}", super::sha256(&bytes));
            String::from_utf8_lossy(&bytes).into_owned()
        }
        Err(e) => {
            println!("erro: roteiro: {e}");
            return ExitCode::from(4);
        }
    };
    if script
        .lines()
        .any(|line| matches!(line.split_whitespace().nth(1), Some("abre" | "abre_path")))
    {
        match std::fs::File::open(path)
            .and_then(|f| linux::publish_readonly_file(b"/fixture/roteiro", f))
            .and_then(|()| linux::publish_file_alias(b"/proc/self/exe", b"/fixture/roteiro"))
        {
            Ok(()) => {}
            Err(e) => {
                println!("erro: publica roteiro: {e}");
                return ExitCode::from(4);
            }
        }
    }
    if script
        .lines()
        .any(|line| line.split_whitespace().nth(1) == Some("abre_rx"))
    {
        let artifact = super::root().join("tests/fixtures/native-probe/build/libprobe.so");
        if let Err(e) = std::fs::File::open(artifact)
            .and_then(|f| linux::publish_readonly_file(b"/fixture/native-probe.so", f))
        {
            println!("erro: publica Native Probe: {e}");
            return ExitCode::from(4);
        }
    }
    match linux::run_thread(|| run(&script)).expect("thread inicial da fixture") {
        Ok((lines, last)) => {
            for line in lines {
                println!("{line}");
            }
            println!("retorno: {last}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("erro: {e}");
            ExitCode::from(4)
        }
    }
}
