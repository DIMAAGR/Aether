//! Integração do comando `probe` com o Native Probe (AET-065).
//!
//! O build principal devolve 42 e o de controle devolve 7 pelo mesmo
//! caminho. O hash relatado pelo runner precisa ser o do arquivo executado.

mod common;

use std::path::Path;

use common::{aether, artifact, report_value, stderr, stdout};
use sha2::{Digest, Sha256};

fn sha256_hex(path: &Path) -> String {
    Sha256::digest(std::fs::read(path).unwrap())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Executa o probe e devolve (retorno, sha256 relatado, relatório).
fn run_probe(library: &Path) -> (i64, String, String) {
    let output = aether(&["probe", library.to_str().unwrap()]);
    let out = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{out}{}", stderr(&output));
    let value = report_value(&out, "retorno")
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| panic!("retorno ausente:\n{out}"));
    let hash = report_value(&out, "sha256")
        .unwrap_or_else(|| panic!("sha256 ausente:\n{out}"))
        .to_owned();
    (value, hash, out)
}

#[test]
fn native_probe_returns_42_from_the_loaded_binary() {
    let library = artifact("native-probe/build/libprobe.so");
    let (value, hash, out) = run_probe(&library);

    assert_eq!(value, 42, "{out}");
    assert_eq!(hash, sha256_hex(&library), "{out}");
    assert_eq!(
        report_value(&out, "assinatura"),
        Some("int32_t aether_probe(void)")
    );
    assert!(
        out.contains("W^X: nenhuma região gravável e executável"),
        "{out}"
    );
    assert!(
        out.contains("mapeamentos liberados: 49152 bytes, nenhuma região restante no intervalo"),
        "{out}"
    );
}

#[test]
fn control_build_returns_its_own_value_through_the_same_path() {
    let probe = artifact("native-probe/build/libprobe.so");
    let control = artifact("native-probe/build/libprobe_control.so");
    let (probe_value, probe_hash, _) = run_probe(&probe);
    let (control_value, control_hash, out) = run_probe(&control);

    assert_eq!(control_value, 7, "{out}");
    assert_eq!(control_hash, sha256_hex(&control), "{out}");
    assert_ne!(control_value, probe_value);
    assert_ne!(control_hash, probe_hash);
}

#[test]
fn probe_requires_the_probe_symbol() {
    let library = artifact("elf-minimal/build/libaether_fixture.so");
    let output = aether(&["probe", library.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(3));
    assert!(
        stderr(&output).contains("erro: símbolo: `aether_probe` não é exportado"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn probe_rejects_bad_usage() {
    let library = artifact("native-probe/build/libprobe.so");
    let library = library.to_str().unwrap();
    assert_eq!(aether(&["probe"]).status.code(), Some(2));
    assert_eq!(aether(&["probe", library, "1"]).status.code(), Some(2));
}
