//! Identidade e execução das fixtures de entrada. O modo vive no driver de testes.
use super::{Case, Class, DEVICE_DIR, Device, Observation, Outcome, root, sha256};
use aether::execution::process;
use std::{fs, path::Path, process::ExitCode};

const FIXTURES: &str = include_str!("../fixtures/process-entry/sha256.lock");
const BIONIC: &str = include_str!("bionic.lock");
const BUILD: &str = "tests/fixtures/process-entry/build";

fn locked(table: &'static str, name: &str) -> &'static str {
    // As tabelas são entradas versionadas do build de testes.
    table
        .lines()
        .filter_map(|l| l.split_once("  "))
        .find(|(_, path)| Path::new(path).file_name().is_some_and(|f| f == name))
        .unwrap()
        .0
}

pub(super) fn prepare(device: &Device, case: &Case, remote: &str) -> Result<(), String> {
    device.shell(&format!("chmod 755 {remote}"))?;
    if case.id == "entry_missing" {
        device.shell(&format!("test ! -e {DEVICE_DIR}/absent-interp"))?;
    } else if case.id == "entry_bionic" {
        let directory = root().join("target/differential/bionic");
        fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
        let alias = device.shell("readlink -f /system/bin/linker64")?;
        if String::from_utf8_lossy(&alias.stdout).trim() != "/apex/com.android.runtime/bin/linker64"
        {
            return Err("destino inesperado de /system/bin/linker64".into());
        }
        for (hash, path) in BIONIC.lines().map(|l| l.split_once("  ").unwrap()) {
            let out = device.shell(&format!("sha256sum {path}"))?;
            if String::from_utf8_lossy(&out.stdout)
                .split_whitespace()
                .next()
                != Some(hash)
            {
                return Err(format!("SHA-256 da referência diferente: {path}"));
            }
            let dest = directory.join(Path::new(path).file_name().unwrap());
            let out = device
                .adb(&["pull", path, dest.to_str().unwrap()])
                .map_err(|e| e.to_string())?;
            if !out.status.success() || sha256(&fs::read(dest).map_err(|e| e.to_string())?) != hash
            {
                return Err(format!("falha ao conferir a cópia de {path}"));
            }
        }
        super::bionic_resources::capture(device)?;
    } else {
        let name = "aether-interp";
        device.push(&root().join(BUILD).join(name), name)?;
        if device.sha256(name).as_deref() != Some(locked(FIXTURES, name)) {
            return Err("SHA-256 do intérprete da fixture diferente".into());
        }
        device.shell(&format!("chmod 755 {DEVICE_DIR}/{name}"))?;
    }
    Ok(())
}

pub(super) fn child(args: &[String]) -> ExitCode {
    let [path, arg, env] = args else {
        return ExitCode::from(2);
    };
    let run = || -> Result<i64, Box<dyn std::error::Error>> {
        let bytes = fs::read(path)?;
        let hash = sha256(&bytes);
        println!("sha256: {hash}");
        if !["entry", "missing", "bionic-entry"]
            .iter()
            .any(|name| locked(FIXTURES, name) == hash)
        {
            return Err("PIE fora da prova".into());
        }
        let resolve = |name: &str| -> std::io::Result<Option<Vec<u8>>> {
            let (path, expected) = match name {
                process::PROBE_INTERP => (
                    root().join(BUILD).join("aether-interp"),
                    locked(FIXTURES, "aether-interp"),
                ),
                process::BIONIC_INTERP => (
                    root().join("target/differential/bionic/linker64"),
                    locked(BIONIC, "linker64"),
                ),
                _ => return Ok(None),
            };
            let interpreter = fs::read(path)?;
            let hash = sha256(&interpreter);
            if hash != expected {
                return Err(std::io::Error::other(
                    "intérprete diferente da revisão fixada",
                ));
            }
            println!("processo: intérprete sha256 {hash}");
            Ok(Some(interpreter))
        };
        let out = &mut std::io::stdout().lock();
        let mode = std::env::args().nth(1);
        // SAFETY: os buffers imutáveis são os artefatos identificados acima.
        unsafe {
            match mode.as_deref() {
                Some("original-prefix") => {
                    process::measure_original_prefix(&bytes, resolve, arg, env, out)
                }
                Some("linux-worker") => {
                    super::bionic_resources::publish(Path::new(path))?;
                    let tls = match std::env::var("AETHER_BIONIC_TLS").as_deref() {
                        Ok("bridge") => aether::execution::tls::Strategy::Bridge,
                        _ => aether::execution::tls::Strategy::PRODUCTION,
                    };
                    process::bootstrap_worker(
                        &bytes,
                        resolve,
                        arg,
                        env,
                        out,
                        tls,
                        std::env::var_os("AETHER_BIONIC_NO_TRACE").is_none(),
                    )
                }
                _ => process::probe(&bytes, resolve, arg, env, out),
            }
        }
    };
    match run() {
        Ok(value) => {
            println!("retorno: {value}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            let message = e.to_string();
            let rejected = message.starts_with("intérprete ausente:")
                || message.starts_with("bootstrap Bionic pendente:");
            eprintln!("erro: {e}");
            ExitCode::from(if rejected { 3 } else { 4 })
        }
    }
}

/// Publicação de código do build observado (AET-093).
const PUBLICATION: &str = if cfg!(feature = "jit-publication") {
    "jit"
} else {
    "copy"
};

const TLS_BOUNDARY: &str = "ADAPTED_BOUNDARY sites=664 tls_matches_x0=yes pc=0xb9f24 syscall=getpid x8=172 executed_svc=no";

pub(super) fn observe_bootstrap(pie: &Path, observation: &mut Observation) {
    let output =
        std::process::Command::new(root().join("tests/differential/host/bionic-prefix.sh"))
            .arg("--adapted")
            .env("AETHER_DIFF_DRIVER", std::env::current_exe().unwrap())
            .env("AETHER_OBSERVED_PIE", pie)
            .env("AETHER_OBSERVED_PUBLICATION", PUBLICATION)
            .output();
    if let Ok(o) = output {
        let stdout = String::from_utf8_lossy(&o.stdout);
        let lines: Vec<_> = stdout.lines().collect();
        match lines.as_slice() {
            [hashes, boundary]
                if o.status.success()
                    && hashes.starts_with("TLS_HASHES elf=")
                    && *boundary == TLS_BOUNDARY =>
            {
                observation
                    .detail
                    .extend([hashes.to_string(), boundary.to_string()]);
                return;
            }
            _ => {}
        }
        observation.detail.push(format!(
            "observador: falhou ({}) {}",
            o.status,
            String::from_utf8_lossy(&o.stderr).trim()
        ));
    }
}

const LINUX_PREFIX: &str = "BOOTSTRAP_LINUX getpid=gettid=set_tid_address=gettid mmap_16k=ok getrandom=40 guarda=ok sigaltstack=ok";

pub(super) fn observe_linux_worker(pie: &Path, observation: &mut Observation) {
    let Ok(driver) = std::env::current_exe() else {
        return;
    };
    let Ok(output) = super::bounded(&driver)
        .arg("linux-worker")
        .arg(pie)
        .args(["1", "AETHER_PROBE=5"])
        .output()
    else {
        return;
    };
    let text = String::from_utf8_lossy(&output.stderr);
    let records: Vec<_> = text
        .lines()
        .filter(|line| line.starts_with("linux: "))
        .collect();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let base = stdout.lines().find_map(|line| {
        u64::from_str_radix(line.strip_prefix("processo: base do intérprete 0x")?, 16).ok()
    });
    if let Some(base) = base {
        let live_image: Vec<_> = text
            .lines()
            .filter_map(|line| {
                let (kind, record) = line.strip_prefix("imagem: ")?.split_once(' ')?;
                let (address, rest) = record.strip_prefix("0x")?.split_once(' ')?;
                let offset = u64::from_str_radix(address, 16).ok()?.checked_sub(base)?;
                (offset < 0x188000).then(|| format!("IMAGEM_LINKER {kind} +{offset:#x} {rest}"))
            })
            .collect();
        observation.detail.extend(live_image);
    }
    if observed_linux_prefix(&records) {
        observation.detail.push(LINUX_PREFIX.into());
    }
    let relro: Vec<_> = text
        .lines()
        .filter(|l| l.starts_with("biblioteca: RELRO selado "))
        .collect();
    if relro.len() == 5 && relro.iter().all(|line| line.ends_with("efetivo=true")) {
        observation
            .detail
            .push("BOOTSTRAP_LINUX relro_bibliotecas=5 efetivo=ok".into());
    }
    let actual = output.status.code();
    if let (Some(code), Some(last)) = (actual, records.last()) {
        if *last == format!("linux: exit_group={code}") {
            observation.outcome = Outcome::Return(i64::from(code));
            observation.exit = actual;
            observation.released = false;
            observation.release_state = "fim-do-processo";
            observation
                .detail
                .retain(|line| !line.starts_with("erro: bootstrap Bionic pendente"));
            observation
                .detail
                .push(format!("BOOTSTRAP_LINUX exit_group={code} wait=ok"));
            observation.detail.extend(
                stdout
                    .lines()
                    .chain(text.lines())
                    .filter(|line| line.starts_with("medição:"))
                    .map(str::to_owned),
            );
            return;
        }
    }
    let boundary = records
        .iter()
        .find(|line| line.starts_with("linux: syscall pendente"));
    observation.detail.push(format!(
        "worker Linux: sequência inesperada ({}) {boundary:?}",
        output.status
    ));
}

fn observed_linux_prefix(records: &[&str]) -> bool {
    let [
        pid,
        tid,
        map,
        registered,
        tid_after,
        access,
        entropy,
        pool,
        name,
        scheduler,
        stack,
        guard,
        signal_stack,
        ..,
    ] = records
    else {
        return false;
    };
    let number = |line: &str, prefix: &str| {
        line.strip_prefix(prefix)
            .and_then(|s| u64::from_str_radix(s, 16).ok())
    };
    let pid = number(pid, "linux: nr=172 retorno=0x");
    let tid = number(tid, "linux: nr=178 retorno=0x");
    let map = number(map, "linux: nr=222 retorno=0x");
    let registered = number(registered, "linux: nr=96 retorno=0x");
    let tid_after = number(tid_after, "linux: nr=178 retorno=0x");
    pid.is_some_and(|v| v > 0 && v <= i32::MAX as u64)
        && pid == tid
        && tid == registered
        && registered == tid_after
        && map.is_some_and(|addr| {
            addr > 0 && addr <= i64::MAX as u64 && addr % aether::linux::PAGE_SIZE as u64 == 0
        })
        && *access == "linux: nr=48 retorno=0x0"
        && *entropy == "linux: nr=278 retorno=0x28"
        && number(pool, "linux: nr=222 retorno=0x").is_some_and(|v| v > 0 && v <= i64::MAX as u64)
        && *name == "linux: nr=167 retorno=0x0"
        && *scheduler == "linux: nr=120 retorno=0x0"
        && number(stack, "linux: nr=222 retorno=0x").is_some_and(|v| v > 0 && v <= i64::MAX as u64)
        && *guard == "linux: nr=226 retorno=0x0"
        && *signal_stack == "linux: nr=132 retorno=0x0"
}

pub(super) fn classify(case: &Case, mac: &Observation, android: &Observation) -> (Class, String) {
    let has = |o: &Observation, text: &str| o.detail.iter().any(|l| l == text);
    if !has(android, "processo: término confirmado por waitpid") {
        return (
            Class::Insufficient,
            "sem término confirmado no Android".into(),
        );
    }
    if android.outcome.token() != case.oracle {
        return (
            Class::Divergent,
            "saída Android fora do oráculo da entrada".into(),
        );
    }
    if case.id == "entry_missing" {
        if mac.outcome == Outcome::Rejected
            && has(
                mac,
                "erro: intérprete ausente: /data/local/tmp/aether-diff/absent-interp",
            )
            && has(android, "erro: execve errno=2")
        {
            return (
                Class::Equivalent,
                "PT_INTERP ausente antes da entrada".into(),
            );
        }
        return (
            Class::Divergent,
            "causa de falha de PT_INTERP diferente".into(),
        );
    }
    let expected = if case.id == "entry_bionic" {
        locked(BIONIC, "linker64")
    } else {
        locked(FIXTURES, "aether-interp")
    };
    if !has(mac, &format!("processo: intérprete sha256 {expected}")) {
        return (
            Class::Insufficient,
            "identidade do intérprete ausente".into(),
        );
    }
    if !["PIE", "intérprete", "pilha"]
        .iter()
        .all(|name| has(mac, &format!("processo: {name} mapeado, W^X verificado")))
        || !has(mac, "processo: três reservas liberadas e conferidas")
    {
        return (
            Class::Insufficient,
            "faltam proteções ou liberação das reservas do controle".into(),
        );
    }
    if case.id == "entry_bionic" {
        if !has(mac, TLS_BOUNDARY) {
            return (
                Class::Insufficient,
                "TLS e PC sem observação nesta execução".into(),
            );
        }
        if !has(mac, LINUX_PREFIX) {
            return (
                Class::Insufficient,
                "prefixo Linux sem observação nesta execução".into(),
            );
        }
        let image = [
            "IMAGEM_LINKER protege +0x160000 0xc000 r-- efetivo=true",
            "IMAGEM_LINKER nome +0x170000 0x18000 .bss",
            "IMAGEM_LINKER protege +0x178000 0x4000 r-- efetivo=true",
            "IMAGEM_LINKER protege +0x178000 0x4000 rw- efetivo=true",
            "IMAGEM_LINKER protege +0x178000 0x4000 r-- efetivo=true",
        ];
        let mut records = mac.detail.iter();
        if !image
            .iter()
            .all(|expected| records.any(|line| line == expected))
        {
            return (
                Class::Insufficient,
                "proteções efetivas da imagem incompletas".into(),
            );
        }
        if !has(mac, "BOOTSTRAP_LINUX relro_bibliotecas=5 efetivo=ok") {
            return (
                Class::Insufficient,
                "RELRO das dependências sem proteção efetiva confirmada".into(),
            );
        }
        if let Outcome::Return(value) = mac.outcome {
            if mac.outcome == android.outcome
                && has(mac, "processo: 664 acessos TLS adaptados na carga")
                && has(mac, &format!("BOOTSTRAP_LINUX exit_group={value} wait=ok"))
            {
                return (
                    Class::Equivalent,
                    "linker e libc originais concluíram a fixture".into(),
                );
            }
        }
    } else if mac.outcome == android.outcome {
        return (
            Class::Equivalent,
            "pilha inicial validada e resultado observado".into(),
        );
    }
    (
        Class::Divergent,
        "entradas de processo com resultados diferentes".into(),
    )
}
