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

const DEVICE_DIR: &str = "/data/local/tmp/aether-diff";

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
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
        let mut ret = None;
        let mut signal = None;
        let mut mapping = None;
        let mut regions = Vec::new();
        let mut released = false;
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
            } else if line.starts_with("mapeamentos liberados:") {
                released = true;
            }
            if line.starts_with("erro:") || line.starts_with("falta:") || line.starts_with("pilha:")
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
        Self {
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
    let (Some(range), Some(protection), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let hex = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_hexdigit());
    range
        .split_once("..+0x")
        .is_some_and(|(start, end)| hex(start) && hex(end))
        && protection.len() == 3
        && protection
            .chars()
            .all(|c| matches!(c, 'r' | 'w' | 'x' | '-'))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Equivalent,
    Divergent,
    Known,
    NotExecuted,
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
            assert_eq!(c.len(), 9, "linha malformada em cases.tsv: {line}");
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
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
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
        Command::new(&self.adb)
            .arg("-s")
            .arg(&self.serial)
            .args(args)
            .output()
    }

    fn shell(&self, command: &str) -> Result<Output, String> {
        self.adb(&["shell", command]).map_err(|e| e.to_string())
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
            "{DEVICE_DIR}/aether-ref {args}; echo \"#saida=$?\""
        ))?;
        let stdout = String::from_utf8_lossy(&output.stdout).replace('\r', "");
        let (body, code) = stdout
            .rsplit_once("#saida=")
            .ok_or("runner sem status de saída")?;
        let code: i32 = code.trim().parse().map_err(|_| "status inválido")?;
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
    aether: Option<Observation>,
    android: Option<Observation>,
    class: Class,
    reason: String,
}

fn classify(case: &Case, aether: &Observation, android: &Observation) -> (Class, String) {
    let memory_differs = aether.mapping.is_some()
        && android.mapping.is_some()
        && (aether.regions != android.regions || aether.mapping != android.mapping);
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
        if matches!(aether.outcome, Outcome::Return(_)) && aether.released != android.released {
            return (
                Class::Divergent,
                "liberação dos mapeamentos diferente".into(),
            );
        }
        return (Class::Equivalent, String::new());
    }
    if let Some((a, b, reference)) = &case.known {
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
        aether: None,
        android: None,
        class: Class::NotExecuted,
        reason,
    };
    if !case.artifact.ends_with(".so") {
        return not_executed(
            case,
            None,
            "a carga a partir do APK exige o caminho de app Android (M05)".into(),
        );
    }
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
    let name = format!("{}.so", case.id);
    let local = scratch.join(&name);
    std::fs::write(&local, &bytes).expect("grava a cópia do caso");

    let device = match device {
        Ok(device) => device,
        Err(reason) => return not_executed(case, Some(hash), reason.clone()),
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
    let remote_path = format!("{DEVICE_DIR}/{name}");
    let (mut aether_args, mut android_args) = (
        vec![case.mode.clone(), local_path.to_owned()],
        vec![case.mode.clone(), remote_path],
    );
    if case.mode == "call" {
        aether_args.push(case.symbol.clone());
        android_args.push(case.symbol.clone());
        aether_args.extend(case.args.iter().cloned());
        android_args.extend(case.args.iter().cloned());
    }
    let aether_output = Command::new(env!("CARGO_BIN_EXE_aether"))
        .args(&aether_args)
        .output()
        .expect("executa a CLI do Aether");
    let aether = Observation::parse(&aether_output);
    let aether_hash = String::from_utf8_lossy(&aether_output.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("sha256: ").map(str::to_owned));
    if aether_hash.as_deref().is_some_and(|h| h != hash) {
        return not_executed(case, Some(hash), "o Aether leu outro SHA-256".into());
    }
    let android = match device.run(&android_args.join(" ")) {
        Ok(output) => Observation::parse(&output),
        Err(e) => return not_executed(case, Some(hash), format!("runner Android: {e}")),
    };
    let (class, reason) = classify(&case, &aether, &android);
    Result_ {
        case,
        sha256: Some(hash),
        aether: Some(aether),
        android: Some(android),
        class,
        reason,
    }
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
        "{{\"saida\": {}, \"resultado\": {}, \"mapeamento\": {}, \"regioes\": {}, \"liberado\": {}, \"detalhes\": {}}}",
        o.exit.map_or("null".into(), |c| c.to_string()),
        json_str(&o.outcome.token()),
        o.mapping.map_or("null".into(), |m| m.to_string()),
        json_list(&o.regions),
        o.released,
        json_list(&o.detail),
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
    let filter: Vec<String> = std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .collect();
    let device = Device::find();
    let scratch = root().join("target/differential/casos");
    std::fs::create_dir_all(&scratch).expect("cria target/differential/casos");

    if let Ok(device) = &device {
        let runner = root().join("tests/differential/runner/build/aether-ref");
        let ready = device.shell(&format!("mkdir -p {DEVICE_DIR}")).is_ok()
            && device.push(&runner, "aether-ref").is_ok()
            && device
                .shell(&format!("chmod 755 {DEVICE_DIR}/aether-ref"))
                .is_ok();
        assert!(ready, "não foi possível instalar o runner em {DEVICE_DIR}");
    }

    let results: Vec<Result_> = load_cases()
        .into_iter()
        .filter(|c| filter.is_empty() || filter.iter().any(|f| c.id.contains(f.as_str())))
        .map(|case| run_case(case, &device, &scratch))
        .collect();

    let mut json = String::from("{\n  \"metadados\": {");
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
        let matches = r.class == r.case.expected;
        if !matches {
            mismatches += 1;
        }
        let _ = writeln!(
            json,
            "    {{\"id\": {}, \"origem\": {}, \"artefato\": {}, \"transformacao\": {}, \"sha256\": {}, \"aether\": {}, \"android\": {}, \"classificacao\": {}, \"esperado\": {}, \"motivo\": {}}}{}",
            json_str(&r.case.id),
            json_str(&r.case.origin),
            json_str(&r.case.artifact),
            r.case.transform.as_deref().map_or("null".into(), json_str),
            r.sha256.as_deref().map_or("null".into(), json_str),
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
    json.push_str("  ]\n}\n");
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
    if mismatches > 0 || results.is_empty() {
        println!("{mismatches} caso(s) diferem da classificação esperada");
        ExitCode::FAILURE
    } else {
        println!("todos os casos coincidem com a classificação esperada");
        ExitCode::SUCCESS
    }
}
