//! Suíte diferencial: as mesmas bibliotecas ELF no Aether e no Android de
//! referência (AET-005).
//!
//! Não faz parte de `cargo test`. Rode por `tests/differential/run.sh`, que
//! prepara as fixtures, o runner Android e o emulador de referência, e então
//! chama `cargo test --test differential`. Sem dispositivo conferido, todos os
//! casos ficam como não executados e a suíte falha.
//!
//! Cada caso roda `aether call|probe` no Mac e `aether-ref` no Android, com o
//! mesmo arquivo (SHA-256 conferido nos dois lados), e compara resultado,
//! regiões e proteções efetivas, liberação e encerramento. O resultado
//! estruturado fica em `target/differential/resultado.json`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};

use sha2::{Digest, Sha256};

mod abi_probe;
mod arm64_bench;
mod bionic_capture;
mod bionic_resources;
// Keep the complete reference snapshot for the differential control.
use bionic_resources::publish_snapshot_except as publish_native_snapshot;
use bionic_resources::publish_snapshot_except as publish_session_snapshot;
mod lifecycle;
mod linux_memory;
mod linux_threads;
mod m03;
mod process_entry;
mod signal_context;
mod tls_window;

const DEVICE_DIR: &str = "/data/local/tmp/aether-diff";

/// Raiz do repositório. Com `AETHER_DIFFERENTIAL_ROOT`, uma cópia dos
/// artefatos de mesma estrutura, como a de um bundle com App Sandbox, que só
/// lê os próprios recursos (AET-093).
fn root() -> &'static Path {
    static ROOT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        std::env::var_os("AETHER_DIFFERENTIAL_ROOT")
            .map_or_else(|| env!("CARGO_MANIFEST_DIR").into(), Into::into)
    })
}

/// Resultado normalizado de uma execução.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Outcome {
    Return(i64),
    Signal(String),
    Rejected,
    /// Saída inesperada: falha do host, uso incorreto ou formato desconhecido.
    Error(String),
}

impl Outcome {
    fn token(&self) -> String {
        match self {
            Self::Return(v) => format!("retorno:{v}"),
            Self::Signal(s) => format!("sinal:{s}"),
            Self::Rejected => "rejeitado".into(),
            Self::Error(e) => format!("erro:{e}"),
        }
    }
}

/// Observação de um lado da comparação.
#[derive(Debug)]
struct Observation {
    exit: Option<i32>,
    outcome: Outcome,
    mapping: Option<u64>,
    regions: Vec<String>,
    released: bool,
    release_state: &'static str,
    provider: Option<Box<Observation>>,
    complete_regions: bool,
    detail: Vec<String>,
}

impl Observation {
    fn parse(output: &Output) -> Self {
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let exit = output.status.code();
        let mut observation = Self::from_text(&text, exit);
        let provider: Vec<_> = text
            .lines()
            .filter_map(|line| line.strip_prefix("provedor | "))
            .collect();
        if !provider.is_empty() {
            observation.provider = Some(Box::new(Self::from_text(&provider.join("\n"), exit)));
        }
        observation
    }

    fn from_text(text: &str, exit: Option<i32>) -> Self {
        let mut ret = None;
        let mut signal = None;
        let mut mapping = None;
        let mut regions = Vec::new();
        let mut release_size = None;
        let mut malformed_region = false;
        let mut detail = Vec::new();
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("retorno: ") {
                ret = v.trim().parse::<i64>().ok();
            } else if let Some(rest) = line.split_once("encerrado por ").map(|(_, r)| r) {
                signal = rest.split_whitespace().next().map(str::to_owned);
            } else if let Some(rest) = line.strip_prefix("mapeamento: ") {
                mapping = rest.split_whitespace().next().and_then(|n| n.parse().ok());
            } else if is_region(line) {
                regions.push(line.trim().to_owned());
            } else if line.starts_with("  +0x") && line.contains("..") {
                malformed_region = true;
            } else if let Some(size) = line
                .strip_prefix("mapeamentos liberados: ")
                .and_then(|r| r.strip_suffix(" bytes, nenhuma região restante no intervalo"))
            {
                release_size = size.parse::<u64>().ok();
            }
            if line.starts_with("processo:")
                || line.starts_with("sha256:")
                || line.starts_with("sha256 do APK:")
                || line.starts_with("erro:")
                || line.starts_with("falta:")
                || line.starts_with("provedor:")
                || line.starts_with("abi: callback")
                || line.starts_with("ciclo:")
                || line.starts_with("inicializadores:")
                || line.starts_with("memoria:")
                || line.starts_with("pilha:")
            {
                detail.push(line.to_owned());
            }
        }
        let outcome = match (exit, ret, signal) {
            (Some(0), Some(v), None) => Outcome::Return(v),
            (Some(5), None, Some(s)) => Outcome::Signal(s),
            (Some(3), None, None) => Outcome::Rejected,
            (code, _, _) => Outcome::Error(format!(
                "saída {}",
                code.map_or("por sinal".into(), |c| c.to_string())
            )),
        };
        let mut cursor = 0;
        let complete_regions = !malformed_region
            && !regions.is_empty()
            && regions.iter().all(|line| {
                let Some((start, end)) = region_bounds(line) else {
                    return false;
                };
                let contiguous = start == cursor;
                cursor = end;
                contiguous
            })
            && Some(cursor) == mapping;
        let released = (release_size.is_some() && release_size == mapping)
            || detail
                .iter()
                .any(|l| l == "processo: três reservas liberadas e conferidas");
        let release_state = if text
            .lines()
            .any(|l| l.starts_with("liberação:") || l.starts_with("erro: host: liberação"))
        {
            "falha"
        } else if detail.iter().any(|l| {
            l.starts_with("erro: vinculação:") && l.contains("rollback confirmado pelo kernel")
        }) {
            "rollback-kernel"
        } else if detail
            .iter()
            .any(|l| l == "processo: término confirmado por waitpid")
        {
            "fim-do-processo"
        } else if released {
            "kernel"
        } else {
            match outcome {
                Outcome::Signal(_) => "fim-do-processo",
                Outcome::Rejected => "nao-aplicavel",
                _ => "evidencia-ausente",
            }
        };
        Self {
            release_state,
            provider: None,
            complete_regions,
            exit,
            outcome,
            mapping,
            regions,
            released,
            detail,
        }
    }
}

/// Linha de região no formato comum aos dois lados:
/// `  +0x00000..+0x04000 r--`.
fn is_region(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("  +0x") else {
        return false;
    };
    let mut parts = rest.split(' ');
    let (Some(_), Some(protection), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    region_bounds(rest).is_some()
        && matches!(
            protection.as_bytes(),
            [b'r' | b'-', b'w' | b'-', b'x' | b'-']
        )
}

fn region_bounds(line: &str) -> Option<(u64, u64)> {
    let range = line.trim().split_once(' ')?.0.trim_start_matches("+0x");
    let (start, end) = range.split_once("..+0x")?;
    let start = u64::from_str_radix(start, 16).ok()?;
    let end = u64::from_str_radix(end, 16).ok()?;
    (start < end).then_some((start, end))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Equivalent,
    Divergent,
    Known,
    NotExecuted,
    Insufficient,
}

impl Class {
    fn parse(s: &str) -> Self {
        match s {
            "equivalente" => Self::Equivalent,
            "divergente" => Self::Divergent,
            "conhecida" => Self::Known,
            "nao-executado" => Self::NotExecuted,
            other => panic!("classificação desconhecida em cases.tsv: {other}"),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Equivalent => "equivalente",
            Self::Divergent => "divergente",
            Self::Known => "conhecida",
            Self::Insufficient => "evidencia-insuficiente",
            Self::NotExecuted => "nao-executado",
        }
    }
}

struct Case {
    id: String,
    origin: String,
    artifact: String,
    transform: Option<String>,
    mode: String,
    symbol: String,
    args: Vec<String>,
    oracle: String,
    provider: Option<String>,
    callback_input: Option<i64>,
    supported: bool,
    security: bool,
    expected: Class,
    known: Option<(String, String, String)>,
}

fn load_cases() -> Vec<Case> {
    let text =
        std::fs::read_to_string(root().join("tests/differential/cases.tsv")).expect("lê cases.tsv");
    let optional = |s: &str| (s != "-").then(|| s.to_owned());
    text.lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|line| {
            let c: Vec<&str> = line.split('\t').collect();
            assert!(
                (12..=14).contains(&c.len()),
                "linha malformada em cases.tsv: {line}"
            );
            let known = optional(c[8]).map(|k| {
                let (pair, reference) = k.split_once('@').expect("diferença sem referência");
                let (aether, android) = pair.split_once('~').expect("diferença sem par");
                (aether.into(), android.into(), reference.into())
            });
            Case {
                id: c[0].into(),
                origin: c[1].into(),
                artifact: c[2].into(),
                transform: optional(c[3]),
                mode: c[4].into(),
                symbol: c[5].into(),
                args: optional(c[6])
                    .map_or(Vec::new(), |a| a.split(' ').map(str::to_owned).collect()),
                oracle: c[9].into(),
                provider: c.get(12).and_then(|name| optional(name)),
                callback_input: c
                    .get(13)
                    .map(|value| value.parse().expect("argumento de callback inválido")),
                supported: c[10] == "sim",
                security: c[11] == "sim",
                expected: Class::parse(c[7]),
                known,
            }
        })
        .collect()
}

/// Aplica a transformação a uma cópia dos bytes. As mesmas cópias vão ao
/// Mac e ao Android.
fn transform(bytes: &[u8], kind: &str) -> Vec<u8> {
    let mut b = bytes.to_vec();
    if kind == "pagina-arquivo" {
        assert!(b.ends_with(b"\n") && b.len() < 16384);
        b.resize(16383, b'#');
        b.push(b'\n');
        b.extend_from_slice(b"#Z\n");
        return b;
    }
    let phoff = u64::from_le_bytes(b[32..40].try_into().unwrap()) as usize;
    let phnum = u16::from_le_bytes(b[56..58].try_into().unwrap()) as usize;
    let mut set_flags = |pick: &dyn Fn(u32, u32) -> bool, change: fn(u32) -> u32| {
        let at = (0..phnum)
            .map(|i| phoff + i * 56)
            .find(|&at| {
                let ty = u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
                let flags = u32::from_le_bytes(b[at + 4..at + 8].try_into().unwrap());
                pick(ty, flags)
            })
            .expect("program header para a transformação");
        let flags = u32::from_le_bytes(b[at + 4..at + 8].try_into().unwrap());
        b[at + 4..at + 8].copy_from_slice(&change(flags).to_le_bytes());
    };
    const PT_LOAD: u32 = 1;
    const PT_GNU_STACK: u32 = 0x6474_e551;
    match kind {
        "wx" => set_flags(&|t, f| t == PT_LOAD && f == 6, |f| f | 1),
        "sem-leitura" => set_flags(&|t, f| t == PT_LOAD && f == 5, |f| f & !4),
        "pilha-exec" => set_flags(&|t, _| t == PT_GNU_STACK, |f| f | 1),
        "truncar" => b.truncate(100),
        "abi-x86-64" => b[18..20].copy_from_slice(&62u16.to_le_bytes()),
        other => {
            // u64@<offset>=<valor>, com offset e valor em hexadecimal.
            let (at, value) = other
                .strip_prefix("u64@")
                .and_then(|spec| spec.split_once('='))
                .unwrap_or_else(|| panic!("transformação desconhecida: {other}"));
            let hex = |s: &str| u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap();
            let at = hex(at) as usize;
            b[at..at + 8].copy_from_slice(&hex(value).to_le_bytes());
        }
    }
    b
}

fn sha256(bytes: &[u8]) -> String {
    digest_hex(&Sha256::digest(bytes))
}

fn digest_hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

// O timeout local também cobre transporte ADB desconectado ou bloqueado.
fn bounded(program: &Path) -> Command {
    let mut command = Command::new("python3");
    command
        .args([
            "-c",
            "import subprocess,sys; sys.exit(subprocess.run(sys.argv[1:],timeout=30).returncode)",
        ])
        .arg(program);
    command
}

struct Device {
    adb: PathBuf,
    serial: String,
}

impl Device {
    fn find() -> Result<Self, String> {
        let serial = std::env::var("ANDROID_SERIAL")
            .ok()
            .filter(|s| !s.is_empty())
            .ok_or("ANDROID_SERIAL não definido: rode tests/differential/run.sh")?;
        let sdk = std::env::var_os("ANDROID_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("HOME").unwrap()).join("Library/Android/sdk")
            });
        let device = Self {
            adb: sdk.join("platform-tools/adb"),
            serial,
        };
        let state = device
            .adb(&["get-state"])
            .map_err(|e| format!("adb: {e}"))?;
        if String::from_utf8_lossy(&state.stdout).trim() != "device" {
            return Err(format!("{} indisponível", device.serial));
        }
        Ok(device)
    }

    fn adb(&self, args: &[&str]) -> std::io::Result<Output> {
        bounded(&self.adb)
            .arg("-s")
            .arg(&self.serial)
            .args(args)
            .output()
    }

    fn shell(&self, command: &str) -> Result<Output, String> {
        let output = self.adb(&["shell", command]).map_err(|e| e.to_string())?;
        if output.status.success() {
            Ok(output)
        } else {
            Err(format!(
                "adb shell {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    }

    fn push(&self, local: &Path, name: &str) -> Result<(), String> {
        let output = self
            .adb(&[
                "push",
                local.to_str().unwrap(),
                &format!("{DEVICE_DIR}/{name}"),
            ])
            .map_err(|e| e.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).into_owned())
        }
    }

    fn sha256(&self, name: &str) -> Option<String> {
        let output = self.shell(&format!("sha256sum {DEVICE_DIR}/{name}")).ok()?;
        String::from_utf8_lossy(&output.stdout)
            .split_whitespace()
            .next()
            .map(str::to_owned)
    }

    /// Executa o runner e separa a linha de status que o `adb shell` não
    /// propaga de forma uniforme entre versões.
    fn run(&self, args: &str) -> Result<Output, String> {
        let mut output = self.shell(&format!(
            "timeout -k 2 15 {DEVICE_DIR}/aether-ref {args}; echo \"#saida=$?\""
        ))?;
        let stdout = String::from_utf8_lossy(&output.stdout).replace('\r', "");
        let (body, code) = stdout
            .rsplit_once("#saida=")
            .ok_or("runner sem status de saída")?;
        let code: i32 = code.trim().parse().map_err(|_| "status inválido")?;
        if !matches!(code, 0 | 3 | 5) {
            return Err(format!(
                "runner interrompido ou falha de infraestrutura: {code}"
            ));
        }
        output.stdout = body.as_bytes().to_vec();
        output.status = exit_status(code);
        Ok(output)
    }
}

fn exit_status(code: i32) -> std::process::ExitStatus {
    use std::os::unix::process::ExitStatusExt;
    std::process::ExitStatus::from_raw(code << 8)
}

struct Result_ {
    case: Case,
    sha256: Option<String>,
    elf_hash: Option<String>,
    provider_hash: Option<String>,
    aether: Option<Observation>,
    android: Option<Observation>,
    class: Class,
    reason: String,
}

/// A baseline do ELF de 4 KiB registra as duas causas observadas.
fn observed_4k_rejections(aether: &Observation, android: &Observation) -> bool {
    aether.outcome == Outcome::Rejected
        && android.outcome == Outcome::Rejected
        && aether.mapping.is_none()
        && aether.detail.iter().any(|line| {
            line.starts_with("erro: alinhamento:")
                && line.contains("p_align 0x1000 menor que 16 KiB")
        })
        && android.detail.iter().any(|line| {
            line.starts_with("erro: dlopen:") && line.contains("empty/missing DT_HASH/DT_GNU_HASH")
        })
}

impl Result_ {
    fn matches_baseline(&self) -> bool {
        self.class == self.case.expected
            && (self.case.id != "elf_4k"
                || self
                    .aether
                    .as_ref()
                    .zip(self.android.as_ref())
                    .is_some_and(|(a, b)| observed_4k_rejections(a, b)))
    }
}

fn classify(case: &Case, aether: &Observation, android: &Observation) -> (Class, String) {
    if case.mode == "process" {
        return process_entry::classify(case, aether, android);
    }
    if case.mode == "linux-memory" {
        return memory_verdict(case, aether, android);
    }
    let memory_differs = aether.mapping.is_some()
        && android.mapping.is_some()
        && (aether.regions != android.regions || aether.mapping != android.mapping);
    for (o, is_android) in [(aether, false), (android, true)] {
        let mapped = matches!(o.outcome, Outcome::Return(_) | Outcome::Signal(_))
            && !(case.id == "reloc_target_text" && is_android);
        if mapped && (!o.complete_regions || o.regions.iter().any(|r| r.ends_with("wx"))) {
            return (
                Class::Insufficient,
                "evidência de mapeamento incompleta ou insegura".into(),
            );
        }
        if matches!(o.outcome, Outcome::Return(_)) && o.release_state != "kernel" {
            return (
                Class::Insufficient,
                "liberação sem confirmação positiva".into(),
            );
        }
        if matches!(case.id.as_str(), "stack_exec" | "stack_nx_fault")
            && !o.detail.iter().any(|d| d == "pilha: rw-")
        {
            return (Class::Divergent, "sem evidência de pilha NX".into());
        }
    }
    if case.provider.is_some() && matches!(android.outcome, Outcome::Return(_)) {
        let Some((left, right)) = aether.provider.as_deref().zip(android.provider.as_deref())
        else {
            return (Class::Insufficient, "sem evidência do provedor".into());
        };
        for side in [left, right] {
            if !side.complete_regions
                || !side.released
                || side.regions.iter().any(|r| r.ends_with("wx"))
            {
                return (
                    Class::Insufficient,
                    "proteções ou liberação do provedor sem confirmação".into(),
                );
            }
        }
        if left.mapping != right.mapping || left.regions != right.regions {
            return (Class::Divergent, "proteções diferentes no provedor".into());
        }
    }
    if let Some(verdict) = lifecycle_verdict(case, aether, android) {
        return verdict;
    }
    if case.mode == "abi-probe" {
        let expected = case
            .callback_input
            .map(|v| format!("abi: callback({v}) = {}", v.wrapping_mul(2).wrapping_add(3)));
        for side in [aether, android] {
            let mut callbacks = side
                .detail
                .iter()
                .filter(|line| line.starts_with("abi: callback"))
                .peekable();
            if expected.is_some() && callbacks.peek().is_none() {
                return (
                    Class::Insufficient,
                    "sem observação do callback da prova de ABI".into(),
                );
            }
            if !callbacks.eq(expected.iter()) {
                return (
                    Class::Divergent,
                    "chamadas ou valores do callback diferentes do oráculo".into(),
                );
            }
        }
    }
    if android.outcome.token() != case.oracle {
        return (
            Class::Divergent,
            "resultado fora do oráculo funcional".into(),
        );
    }
    if memory_differs {
        return (
            Class::Divergent,
            "regiões ou proteções efetivas diferentes".into(),
        );
    }
    if matches!(aether.outcome, Outcome::Error(_)) || matches!(android.outcome, Outcome::Error(_)) {
        return (
            Class::Divergent,
            "execução sem resultado reconhecido".into(),
        );
    }
    if aether.outcome == android.outcome {
        if aether.outcome == Outcome::Rejected {
            if case.id == "elf_4k" && observed_4k_rejections(aether, android) {
                return (Class::Divergent,"Aether rejeitou p_align de 4 KiB antes da carga; dlopen no Android reportou DT_HASH/DT_GNU_HASH ausente".into());
            }
            if case.id == "import_missing_symbol" && aether.release_state != "rollback-kernel" {
                return (
                    Class::Insufficient,
                    "rollback do provedor e do consumidor sem confirmação".into(),
                );
            }
            let (a, b) = match case.id.as_str() {
                "missing_symbol" => ("erro: símbolo:", "erro: símbolo:"),
                "import_missing_symbol" => (
                    "símbolo: `xether_scale` não é exportado",
                    "cannot locate symbol \"xether_scale\"",
                ),
                "import_missing_library" | "lifecycle_missing_library" => (
                    "dependência: DT_NEEDED libaether_provider.so: No such file",
                    "library \"libaether_provider.so\" not found",
                ),
                "wrong_abi" => ("e_machine 62", "instead of EM_AARCH64"),
                "truncated" => ("arquivo truncado", "invalid phdr offset/size"),
                "segment_wx" => ("viola W^X", "W+E load segments"),
                "reloc_type_unknown" => ("tipo 32767", "unknown reloc type 32767"),
                "reloc_relaent" => ("DT_RELAENT diferente", "invalid DT_RELAENT"),
                _ => {
                    return (
                        Class::Divergent,
                        "rejeições sem causa comum demonstrada".into(),
                    );
                }
            };
            if !aether.detail.iter().any(|s| s.contains(a))
                || !android.detail.iter().any(|s| s.contains(b))
                || aether.mapping.is_some()
                || android.mapping.is_some()
            {
                return (
                    Class::Divergent,
                    "etapa ou causa de rejeição diferente".into(),
                );
            }
        }
        return (Class::Equivalent, String::new());
    }
    if let Some((a, b, reference)) = &case.known {
        if aether.outcome == Outcome::Rejected {
            let reason = match case.id.as_str() {
                "segment_no_read" => "segmento sem leitura",
                "scs_requires_x18" => "requer gate x18",
                "relro_in_text" => "fora de um PT_LOAD gravável",
                "reloc_target_text" => "sem escrita",
                _ => {
                    return (
                        Class::Divergent,
                        "rejeição sem diagnóstico especificado".into(),
                    );
                }
            };
            if aether.mapping.is_some() || !aether.detail.iter().any(|d| d.contains(reason)) {
                return (
                    Class::Divergent,
                    "rejeição fora da etapa ou causa registrada".into(),
                );
            }
        }
        if *a == aether.outcome.token() && *b == android.outcome.token() {
            return (Class::Known, format!("diferença registrada em {reference}"));
        }
    }
    (
        Class::Divergent,
        format!(
            "{} no Aether, {} no Android",
            aether.outcome.token(),
            android.outcome.token()
        ),
    )
}

fn run_case(case: Case, device: &Result<Device, String>, scratch: &Path) -> Result_ {
    let not_executed = |case, sha256, reason: String| Result_ {
        case,
        sha256,
        elf_hash: None,
        provider_hash: None,
        aether: None,
        android: None,
        class: Class::NotExecuted,
        reason,
    };
    let apk = case.artifact.ends_with(".apk");
    let source = root().join("tests/fixtures").join(&case.artifact);
    let Ok(original) = std::fs::read(&source) else {
        return not_executed(
            case,
            None,
            format!("artefato ausente: {}", source.display()),
        );
    };
    let bytes = match &case.transform {
        Some(kind) => transform(&original, kind),
        None => original,
    };
    let hash = sha256(&bytes);
    let name = if case.provider.is_some() {
        format!("{}/consumer.so", case.id)
    } else {
        let extension = match () {
            _ if apk => "apk",
            _ if case.mode == "linux-memory" => "txt",
            _ => "so",
        };
        format!("{}.{extension}", case.id)
    };
    let local = scratch.join(&name);
    std::fs::create_dir_all(local.parent().unwrap()).expect("cria diretório do caso");
    std::fs::write(&local, &bytes).expect("grava a cópia do caso");

    let device = match device {
        Ok(device) => device,
        Err(reason) => return not_executed(case, Some(hash), reason.clone()),
    };
    let prepare_provider = || -> Result<Option<String>, String> {
        let Some(provider) = &case.provider else {
            return Ok(None);
        };
        let dir = &case.id;
        device.shell(&format!("mkdir -p {DEVICE_DIR}/{dir}"))?;
        let name = "libaether_provider.so";
        let local_dep = local.with_file_name(name);
        let remote_dep = format!("{dir}/{name}");
        if provider == "ausente" {
            match std::fs::remove_file(local_dep) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
                _ => {}
            }
            device.shell(&format!("rm -f {DEVICE_DIR}/{remote_dep}"))?;
            return Ok(None);
        }
        assert_eq!(provider, name);
        let bytes = std::fs::read(source.with_file_name(provider)).map_err(|e| e.to_string())?;
        let hash = sha256(&bytes);
        std::fs::write(&local_dep, bytes).map_err(|e| e.to_string())?;
        device.push(&local_dep, &remote_dep)?;
        if device.sha256(&remote_dep).as_ref() != Some(&hash) {
            return Err("SHA-256 diferente no provedor Android".into());
        }
        Ok(Some(hash))
    };
    let provider_hash = match prepare_provider() {
        Ok(hash) => hash,
        Err(e) => return not_executed(case, Some(hash), e),
    };
    if let Err(e) = device.push(&local, &name) {
        return not_executed(case, Some(hash), format!("adb push: {e}"));
    }
    match device.sha256(&name) {
        Some(remote) if remote == hash => {}
        other => {
            return not_executed(
                case,
                Some(hash),
                format!("SHA-256 diferente no dispositivo: {other:?}"),
            );
        }
    }

    let local_path = local.to_str().unwrap();
    let mut remote_path = format!("{DEVICE_DIR}/{name}");
    let elf_hash = if apk {
        let elf_name = "probe_apk-inner.so";
        if let Err(e) = device.shell(&format!(
            "unzip -p {remote_path} lib/arm64-v8a/libprobe.so > {DEVICE_DIR}/{elf_name}"
        )) {
            return not_executed(case, Some(hash), e);
        }
        remote_path = format!("{DEVICE_DIR}/{elf_name}");
        device.sha256(elf_name)
    } else {
        Some(hash.clone())
    };
    if case.id == "memory_file_rx" {
        let artifact = root().join("tests/fixtures/native-probe/build/libprobe.so");
        let expected = "b3e0f52e6e0280b689c4ce37b5dbe2afbbc3012306e943ccfe3e45e8e278df20";
        let staged = device
            .push(&artifact, "m02-native-probe.so")
            .and_then(|()| {
                if device.sha256("m02-native-probe.so").as_deref() == Some(expected) {
                    Ok(())
                } else {
                    Err("hash do Native Probe RX divergente".into())
                }
            });
        if let Err(error) = staged {
            return not_executed(case, Some(hash), error);
        }
    }
    if case.mode == "process" {
        if let Err(e) = process_entry::prepare(device, &case, &remote_path) {
            return not_executed(case, Some(hash), e);
        }
    }
    let (mut aether_args, mut android_args) = (
        vec![case.mode.clone(), local_path.to_owned()],
        vec![case.mode.clone(), remote_path],
    );
    if matches!(case.mode.as_str(), "call" | "abi-probe" | "lifecycle") {
        aether_args.push(case.symbol.clone());
        android_args.push(case.symbol.clone());
    }
    if matches!(case.mode.as_str(), "call" | "abi-probe" | "process") {
        aether_args.extend(case.args.iter().cloned());
        android_args.extend(case.args.iter().cloned());
    }
    let host = if matches!(
        case.mode.as_str(),
        "abi-probe" | "lifecycle" | "process" | "linux-memory"
    ) {
        std::env::current_exe().expect("localiza o driver da prova de ABI")
    } else {
        PathBuf::from(env!("CARGO_BIN_EXE_aether"))
    };
    let aether_output = bounded(&host)
        .args(&aether_args)
        .output()
        .expect("executa a CLI do Aether");
    let mut aether = Observation::parse(&aether_output);
    let report = String::from_utf8_lossy(&aether_output.stdout);
    let provider_matches = provider_hash.as_ref().is_none_or(|hash| {
        report
            .lines()
            .any(|l| l == format!("provedor: libaether_provider.so sha256 {hash}"))
    });
    let hash_matches =
        provider_matches && report_hash_matches(&report, elf_hash.as_deref(), apk.then_some(&hash));
    let android = match device.run(&android_args.join(" ")) {
        Ok(output) => Observation::parse(&output),
        Err(e) => return not_executed(case, Some(hash), format!("runner Android: {e}")),
    };
    if hash_matches && case.id == "entry_bionic" {
        process_entry::observe_bootstrap(&local, &mut aether);
        process_entry::observe_linux_worker(&local, &mut aether);
    }
    let (class, reason) = if hash_matches {
        classify(&case, &aether, &android)
    } else {
        (Class::Insufficient, "hash ausente ou diferente".into())
    };
    Result_ {
        case,
        sha256: Some(hash),
        elf_hash,
        provider_hash,
        aether: Some(aether),
        android: Some(android),
        class,
        reason,
    }
}

fn report_hash_matches(report: &str, elf: Option<&str>, apk: Option<&str>) -> bool {
    let matches = |prefix: &str, expected: &str| {
        expected.len() == 64
            && expected.bytes().all(|b| b.is_ascii_hexdigit())
            && report
                .lines()
                .filter_map(|l| l.strip_prefix(prefix))
                .eq([expected])
    };
    elf.is_some_and(|s| matches("sha256: ", s)) && apk.is_none_or(|s| matches("sha256 do APK: ", s))
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_list(items: &[String]) -> String {
    format!(
        "[{}]",
        items
            .iter()
            .map(|s| json_str(s))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn json_observation(o: &Option<Observation>) -> String {
    let Some(o) = o else {
        return "null".into();
    };
    format!(
        "{{\"saida\": {}, \"resultado\": {}, \"mapeamento\": {}, \"regioes\": {}, \"liberado\": {}, \"liberacao\": {}, \"detalhes\": {}, \"provedor\": {}}}",
        o.exit.map_or("null".into(), |c| c.to_string()),
        json_str(&o.outcome.token()),
        o.mapping.map_or("null".into(), |m| m.to_string()),
        json_list(&o.regions),
        o.released,
        json_str(o.release_state),
        json_list(&o.detail),
        o.provider.as_ref().map_or_else(
            || "null".to_string(),
            |p| format!(
                "{{\"mapeamento\": {}, \"regioes\": {}, \"liberado\": {}}}",
                p.mapping.map_or("null".into(), |m| m.to_string()),
                json_list(&p.regions),
                p.released
            )
        ),
    )
}

fn metadata(device: &Result<Device, String>) -> BTreeMap<&'static str, String> {
    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(root())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .unwrap_or_default()
    };
    let mut meta = BTreeMap::new();
    let dirty = !git(&[
        "status",
        "--porcelain",
        "--",
        "src",
        "tests",
        ":(exclude)tests/differential/resultados",
    ])
    .is_empty();
    meta.insert(
        "revisao_aether",
        format!(
            "{}{}",
            git(&["rev-parse", "--short", "HEAD"]),
            if dirty { "+alterado" } else { "" }
        ),
    );
    let runner = root().join("tests/differential/runner/build/aether-ref");
    meta.insert(
        "sha256_runner",
        std::fs::read(&runner)
            .map(|b| sha256(&b))
            .unwrap_or_default(),
    );
    if let Ok(device) = device {
        meta.insert("serial", device.serial.clone());
        for (key, prop) in [
            ("fingerprint", "ro.build.fingerprint"),
            ("api", "ro.build.version.sdk"),
            ("abi", "ro.product.cpu.abi"),
        ] {
            let value = device
                .shell(&format!("getprop {prop}"))
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
                .unwrap_or_default();
            meta.insert(key, value);
        }
        let page = device
            .shell("getconf PAGE_SIZE")
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .unwrap_or_default();
        meta.insert("pagina_android", page);
    }
    meta
}

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("arm64-bench") {
        return arm64_bench::run();
    }
    if std::env::args().nth(1).as_deref() == Some("abi-probe") {
        return abi_probe::child(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("lifecycle") {
        return lifecycle::child(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("linux-memory") {
        return linux_memory::child(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("tls-window") {
        return tls_window::run();
    }
    if matches!(
        std::env::args().nth(1).as_deref(),
        Some("process" | "original-prefix" | "linux-worker")
    ) {
        return process_entry::child(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("binder-domain") {
        return m03::broker(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    #[cfg(feature = "keystore")]
    if std::env::args().nth(1).as_deref() == Some("keystore") {
        return m03::keystore(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("gatekeeperd") {
        return m03::gatekeeper(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("audioserver") {
        return m03::audioserver(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("netd") {
        return m03::netd(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("storaged") {
        return m03::storaged(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("vold") {
        return m03::vold(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("installd") {
        return m03::installd(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("lmkd") {
        return m03::lmkd(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("artd-observer") {
        return m03::artd_observer(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("installd-observer") {
        return m03::installd_observer(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("graphics-allocator") {
        return m03::graphics_allocator(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("health") {
        return m03::health(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("health-observer") {
        return m03::health_observer(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("linux-launch") {
        return m03::child(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if std::env::args().nth(1).as_deref() == Some("publish-property") {
        return m03::publish_property(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    let strict = std::env::args().any(|a| a == "--strict");
    let filter: Vec<String> = std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .collect();
    let device = Device::find();
    let scratch = root().join("target/differential/casos");
    std::fs::create_dir_all(&scratch).expect("cria target/differential/casos");

    let device = device.and_then(|device| {
        let runner = root().join("tests/differential/runner/build/aether-ref");
        let ready = device.shell(&format!("mkdir -p {DEVICE_DIR}")).is_ok()
            && device.push(&runner, "aether-ref").is_ok()
            && device
                .shell(&format!("chmod 755 {DEVICE_DIR}/aether-ref"))
                .is_ok();
        if !ready
            || device.sha256("aether-ref")
                != Some(sha256(&std::fs::read(runner).map_err(|e| e.to_string())?))
        {
            return Err("preparação ou identidade do runner inválida".into());
        }
        Ok(device)
    });

    let results: Vec<Result_> = load_cases()
        .into_iter()
        .filter(|c| filter.is_empty() || filter.iter().any(|f| c.id.contains(f.as_str())))
        .map(|case| run_case(case, &device, &scratch))
        .collect();

    let mut json = String::from("{\n  \"versao\": 3,\n  \"metadados\": {");
    let meta = metadata(&device);
    json.push_str(
        &meta
            .iter()
            .map(|(k, v)| format!("{}: {}", json_str(k), json_str(v)))
            .collect::<Vec<_>>()
            .join(", "),
    );
    json.push_str("},\n  \"casos\": [\n");
    let mut table = String::from(
        "| Caso | Origem | Aether | Android | Classificação | Esperado |\n| --- | --- | --- | --- | --- | --- |\n",
    );
    let mut mismatches = 0;
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, r) in results.iter().enumerate() {
        *counts.entry(r.class.name()).or_default() += 1;
        let matches = r.matches_baseline();
        if !matches {
            mismatches += 1;
        }
        let _ = writeln!(
            json,
            "    {{\"id\": {}, \"origem\": {}, \"artefato\": {}, \"transformacao\": {}, \"sha256\": {}, \"sha256_elf_android\": {}, \"sha256_provedor\": {}, \"aether\": {}, \"android\": {}, \"classificacao\": {}, \"esperado\": {}, \"motivo\": {}}}{}",
            json_str(&r.case.id),
            json_str(&r.case.origin),
            json_str(&r.case.artifact),
            r.case.transform.as_deref().map_or("null".into(), json_str),
            r.sha256.as_deref().map_or("null".into(), json_str),
            r.elf_hash.as_deref().map_or("null".into(), json_str),
            r.provider_hash.as_deref().map_or("null".into(), json_str),
            json_observation(&r.aether),
            json_observation(&r.android),
            json_str(r.class.name()),
            json_str(r.case.expected.name()),
            json_str(&r.reason),
            if i + 1 < results.len() { "," } else { "" },
        );
        let side = |o: &Option<Observation>| o.as_ref().map_or("—".into(), |o| o.outcome.token());
        let _ = writeln!(
            table,
            "| `{}` | {} | {} | {} | {}{} | {}{} |",
            r.case.id,
            r.case.origin,
            side(&r.aether),
            side(&r.android),
            r.class.name(),
            if r.reason.is_empty() {
                String::new()
            } else {
                format!(": {}", r.reason)
            },
            r.case.expected.name(),
            if matches { "" } else { " ✗" },
        );
    }
    let ratio = |predicate: &dyn Fn(&Result_) -> bool, pass: &dyn Fn(&Result_) -> bool| {
        let total = results.iter().filter(|r| predicate(r)).count();
        let passed = results.iter().filter(|r| predicate(r) && pass(r)).count();
        format!("{{\"passaram\":{passed},\"planejados\":{total}}}")
    };
    let equivalent = |r: &Result_| r.class == Class::Equivalent;
    let security_ok = |r: &Result_| {
        let Some(a) = &r.aether else { return false };
        if r.case.mode == "linux-memory" {
            // A última syscall pede execução e o Aether a nega com EACCES.
            return a.outcome.token() == "retorno:-13"
                && a.detail
                    .last()
                    .is_some_and(|l| l.starts_with("memoria:") && l.ends_with(" erro 13"));
        }
        let expected = match r.case.id.as_str() {
            "segment_wx" | "reloc_target_text" | "relro_in_text" => "rejeitado",
            "stack_exec" => "retorno:50",
            "stack_nx_fault" => "sinal:SIGSEGV",
            _ => "sinal:SIGBUS",
        };
        a.outcome.token() == expected
            && match a.outcome {
                Outcome::Rejected => {
                    a.mapping.is_none()
                        && a.detail.iter().any(|s| {
                            s.contains(match r.case.id.as_str() {
                                "segment_wx" => "viola W^X",
                                "reloc_target_text" => "sem escrita",
                                _ => "fora de um PT_LOAD gravável",
                            })
                        })
                }
                _ => {
                    a.complete_regions
                        && !a.regions.iter().any(|r| r.ends_with("wx"))
                        && (!matches!(r.case.id.as_str(), "stack_exec" | "stack_nx_fault")
                            || a.detail.iter().any(|d| d == "pilha: rw-"))
                }
            }
    };
    let _ = writeln!(
        json,
        "  ], \"indicadores\":{{\"supported_compatibility\":{},\"overall_differential_compatibility\":{},\"execution_coverage\":{},\"security_conformance\":{},\"baseline_conformance\":{}}}}}",
        ratio(&|r| r.case.supported, &equivalent),
        ratio(&|_| true, &equivalent),
        ratio(&|_| true, &|r| r.aether.is_some() && r.android.is_some()),
        ratio(&|r| r.case.security, &security_ok),
        ratio(&|_| true, &Result_::matches_baseline)
    );
    let out = root().join("target/differential/resultado.json");
    std::fs::write(&out, json).expect("grava resultado.json");

    print!("{table}");
    println!(
        "\n{}",
        counts
            .iter()
            .map(|(k, v)| format!("{v} {k}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!("resultado estruturado: {}", out.display());
    if let Err(reason) = &device {
        println!("dispositivo indisponível: {reason}");
    }
    if results.iter().any(|r| r.case.security && !security_ok(r))
        || (strict && results.iter().any(|r| r.class != Class::Equivalent))
        || device.is_err()
        || mismatches > 0
        || results.is_empty()
        || results
            .iter()
            .any(|r| r.class == Class::NotExecuted && r.case.expected != Class::NotExecuted)
    {
        println!("{mismatches} caso(s) diferem da classificação esperada");
        ExitCode::FAILURE
    } else {
        println!("todos os casos coincidem com a classificação esperada");
        ExitCode::SUCCESS
    }
}

/// Ordem dos finalizadores e ausência de inicialização na rejeição (AET-068).
fn lifecycle_verdict(
    case: &Case,
    aether: &Observation,
    android: &Observation,
) -> Option<(Class, String)> {
    if case.mode != "lifecycle" {
        return None;
    }
    let lines = |side: &Observation, prefix: &str| -> Vec<String> {
        side.detail
            .iter()
            .chain(side.provider.iter().flat_map(|p| p.detail.iter()))
            .filter(|l| l.starts_with(prefix))
            .cloned()
            .collect()
    };
    if matches!(aether.outcome, Outcome::Rejected) && !lines(aether, "inicializadores:").is_empty()
    {
        return Some((
            Class::Divergent,
            "inicialização relatada numa carga rejeitada".into(),
        ));
    }
    if !matches!(android.outcome, Outcome::Return(_)) {
        return None;
    }
    let (left, right) = (lines(aether, "ciclo:"), lines(android, "ciclo:"));
    if right.is_empty() {
        return Some((
            Class::Insufficient,
            "sem observação dos finalizadores no Android".into(),
        ));
    }
    (left != right).then(|| {
        (
            Class::Divergent,
            "ordem dos finalizadores diferente do oráculo".into(),
        )
    })
}

/// Roteiros de memória Linux (AET-015): todas as linhas `memoria:` coincidem.
/// Numa diferença registrada, só a última syscall do roteiro pode divergir.
fn memory_verdict(case: &Case, aether: &Observation, android: &Observation) -> (Class, String) {
    if android.outcome.token() != case.oracle {
        return (
            Class::Divergent,
            "resultado fora do oráculo funcional".into(),
        );
    }
    if matches!(aether.outcome, Outcome::Error(_)) {
        return (
            Class::Divergent,
            "execução sem resultado reconhecido".into(),
        );
    }
    let lines = |side: &Observation| -> Vec<String> {
        side.detail
            .iter()
            .filter(|l| l.starts_with("memoria:"))
            .cloned()
            .collect()
    };
    let (left, right) = (lines(aether), lines(android));
    if right.is_empty() || left.len() != right.len() {
        return (
            Class::Insufficient,
            "roteiro de memória incompleto em um dos lados".into(),
        );
    }
    if left == right && aether.outcome == android.outcome {
        return (Class::Equivalent, String::new());
    }
    if let Some((a, b, reference)) = &case.known {
        let n = left.len() - 1;
        if left[..n] == right[..n] && *a == aether.outcome.token() && *b == android.outcome.token()
        {
            return (Class::Known, format!("diferença registrada em {reference}"));
        }
    }
    let first = left
        .iter()
        .zip(&right)
        .find(|(l, r)| l != r)
        .map_or_else(String::new, |(l, r)| {
            format!(": {l} no Aether, {r} no Android")
        });
    (
        Class::Divergent,
        format!("operações de memória diferentes do oráculo{first}"),
    )
}

#[cfg(test)]
#[path = "checks.rs"]
mod checks;
