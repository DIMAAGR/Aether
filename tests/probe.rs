//! Integração do comando `probe` com o Native Probe isolado (AET-065) e
//! dentro do APK de teste (AET-066).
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

// --- AET-066: Native Probe a partir do APK ---

fn apk() -> std::path::PathBuf {
    artifact("probe-apk/build/probe.apk")
}

/// Executa o probe sobre `bytes` gravados como APK e devolve a saída.
fn probe_apk_bytes(name: &str, bytes: &[u8]) -> (Option<i32>, String, String) {
    let path = common::temp_file(name, bytes);
    let output = aether(&["probe", path.to_str().unwrap()]);
    std::fs::remove_file(&path).ok();
    (output.status.code(), stdout(&output), stderr(&output))
}

/// Manifesto binário do APK de teste, extraído com `unzip`.
fn compiled_manifest() -> Vec<u8> {
    let output = std::process::Command::new("unzip")
        .args(["-p", apk().to_str().unwrap(), "AndroidManifest.xml"])
        .output()
        .expect("executa unzip");
    assert!(output.status.success() && !output.stdout.is_empty());
    output.stdout
}

#[test]
fn native_probe_from_the_apk_returns_42_with_the_reference_library() {
    let apk = apk();
    let (value, hash, out) = run_probe(&apk);
    let reference = artifact("native-probe/build/libprobe.so");

    assert_eq!(value, 42, "{out}");
    assert_eq!(
        hash,
        sha256_hex(&reference),
        "ELF extraído difere do artefato isolado:\n{out}"
    );
    assert_eq!(
        report_value(&out, "sha256 do APK"),
        Some(sha256_hex(&apk).as_str())
    );
    assert_eq!(
        report_value(&out, "APK analisado"),
        Some("pacote dev.aether.probe, 4 entradas, ABIs arm64-v8a")
    );
    assert_eq!(
        report_value(&out, "biblioteca extraída"),
        Some("lib/arm64-v8a/libprobe.so (1960 bytes, CRC-32 conferido)")
    );
    assert!(
        out.contains("!lib/arm64-v8a/libprobe.so (1960 bytes)"),
        "{out}"
    );
}

#[test]
fn invalid_zip_stops_before_extraction() {
    let bytes = std::fs::read(apk()).unwrap();
    let (code, out, err) = probe_apk_bytes("probe-truncado.apk", &bytes[..bytes.len() / 2]);
    assert_eq!(code, Some(3), "{out}{err}");
    assert!(err.contains("erro: zip: truncado"), "{err}");
    assert!(out.starts_with("APK: "), "{out}");
    assert!(!out.contains("APK analisado"), "{out}");
}

#[test]
fn missing_library_stops_after_the_apk_is_analyzed() {
    // Renomeia a biblioteca, com o mesmo comprimento, nos dois cabeçalhos.
    let mut bytes = std::fs::read(apk()).unwrap();
    let (from, to) = (b"arm64-v8a/libprobe.so", b"arm64-v8a/libother.so");
    let mut replaced = 0;
    for at in 0..bytes.len() - from.len() {
        if &bytes[at..at + from.len()] == from {
            bytes[at..at + from.len()].copy_from_slice(to);
            replaced += 1;
        }
    }
    assert_eq!(replaced, 2);

    let (code, out, err) = probe_apk_bytes("probe-sem-lib.apk", &bytes);
    assert_eq!(code, Some(3), "{out}{err}");
    assert!(
        err.contains("erro: biblioteca: `lib/arm64-v8a/libprobe.so` ausente no APK"),
        "{err}"
    );
    assert!(out.contains("APK analisado"), "{out}");
    assert!(!out.contains("biblioteca extraída"), "{out}");
}

#[test]
fn rejected_elf_stops_after_extraction_and_before_mapping() {
    let library_4k = std::fs::read(artifact("elf-minimal/build/libaether_fixture_4k.so")).unwrap();
    let bytes = common::zip(&[
        ("AndroidManifest.xml", &compiled_manifest(), true),
        ("lib/arm64-v8a/libprobe.so", &library_4k, false),
    ]);

    let (code, out, err) = probe_apk_bytes("probe-4k.apk", &bytes);
    assert_eq!(code, Some(3), "{out}{err}");
    assert!(err.contains("erro: alinhamento:"), "{err}");
    assert!(out.contains("biblioteca extraída"), "{out}");
    assert!(!out.contains("mapeamento:"), "{out}");
}

#[test]
fn rejects_files_that_are_neither_elf_nor_apk() {
    let (code, _, err) = probe_apk_bytes("probe-texto.apk", b"texto qualquer");
    assert_eq!(code, Some(3));
    assert!(
        err.contains("erro: formato: o arquivo não é ELF nem APK"),
        "{err}"
    );
}
