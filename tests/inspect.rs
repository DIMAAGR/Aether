//! Integração do comando `inspect` com o APK de teste (AET-020).

mod common;

use std::path::{Path, PathBuf};

use common::{aether, artifact, report_value, stderr, stdout, temp_file, zip};

fn apk() -> PathBuf {
    artifact("probe-apk/build/probe.apk")
}

fn inspect(path: &Path) -> (Option<i32>, String, String) {
    let output = aether(&["inspect", path.to_str().unwrap()]);
    (output.status.code(), stdout(&output), stderr(&output))
}

/// Inspeciona `bytes` e confere que foram rejeitados com `expected`.
fn assert_rejected(name: &str, bytes: &[u8], expected: &str) {
    let path = temp_file(name, bytes);
    let (code, out, err) = inspect(&path);
    std::fs::remove_file(&path).ok();
    assert_eq!(code, Some(3), "{name}: {out}{err}");
    assert!(
        err.contains(expected),
        "{name}: esperado `{expected}`:\n{err}"
    );
    assert!(out.is_empty(), "{name}: inventário parcial:\n{out}");
}

#[test]
fn reports_package_activity_dex_and_abis() {
    let (code, out, err) = inspect(&apk());
    assert_eq!(code, Some(0), "{out}{err}");
    assert_eq!(report_value(&out, "pacote"), Some("dev.aether.probe"));
    assert_eq!(report_value(&out, "versão"), Some("1 (1.0)"));
    assert_eq!(report_value(&out, "SDK"), Some("mínimo 35, alvo 35"));
    assert_eq!(
        report_value(&out, "Activity inicial"),
        Some("dev.aether.probe.MainActivity")
    );
    assert_eq!(
        report_value(&out, "DEX"),
        Some("classes.dex (632 bytes, versão 039, 1 classe(s), Adler-32 conferido)")
    );
    assert_eq!(report_value(&out, "ABIs nativas"), Some("arm64-v8a"));
    assert!(
        out.lines()
            .any(|line| line == "  activity: dev.aether.probe.MainActivity")
    );
    assert!(
        out.contains("lib/arm64-v8a/libprobe.so: 1960 bytes, sem compressão, dados em 0x4000 (alinhados a 16 KiB)"),
        "{out}"
    );
    assert!(out.contains("nenhum código do APK foi executado"), "{out}");
}

#[test]
fn packaged_library_is_the_native_probe_artifact() {
    let (_, out, _) = inspect(&apk());
    let probe = std::fs::read(artifact("native-probe/build/libprobe.so")).unwrap();
    let expected: String = {
        use sha2::{Digest, Sha256};
        Sha256::digest(&probe)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    };
    assert!(out.contains(&format!("    sha256: {expected}")), "{out}");
}

#[test]
fn rejects_truncated_apks() {
    let bytes = std::fs::read(apk()).unwrap();
    for len in [0, 100, bytes.len() / 2, bytes.len() - 1] {
        assert_rejected(
            &format!("truncado-{len}.apk"),
            &bytes[..len],
            "erro: zip: truncado",
        );
    }
}

#[test]
fn rejects_duplicate_entries() {
    let bytes = zip(&[
        ("AndroidManifest.xml", b"a", false),
        ("lib/arm64-v8a/libprobe.so", b"1", false),
        ("lib/arm64-v8a/libprobe.so", b"2", false),
    ]);
    assert_rejected("duplicado.apk", &bytes, "erro: zip: entrada duplicada");
}

#[test]
fn rejects_invalid_paths() {
    // Renomeia a biblioteca, com o mesmo comprimento, nos cabeçalhos local e
    // central do APK real.
    let original = b"lib/arm64-v8a/libprobe.so";
    let traversal = b"../arm64-v8a//libprobe.so";
    let mut bytes = std::fs::read(apk()).unwrap();
    let mut replaced = 0;
    for at in 0..bytes.len() - original.len() {
        if &bytes[at..at + original.len()] == original {
            bytes[at..at + original.len()].copy_from_slice(traversal);
            replaced += 1;
        }
    }
    assert_eq!(replaced, 2, "nome esperado no cabeçalho local e no central");
    assert_rejected("travessia.apk", &bytes, "erro: zip: caminho inválido");

    for name in [
        "/abs/AndroidManifest.xml",
        "lib\\x86\\a.so",
        "assets/../../x",
    ] {
        let bytes = zip(&[(name, b"x", false)]);
        assert_rejected("caminho.apk", &bytes, "erro: zip: caminho inválido");
    }
}

#[test]
fn enforces_extraction_limits() {
    // 5 MiB de zeros comprimem para poucos KiB, acima do limite de 4 MiB do
    // manifesto.
    let big = vec![0u8; 5 * 1024 * 1024];
    let bytes = zip(&[("AndroidManifest.xml", &big, true)]);
    assert!(bytes.len() < 64 * 1024);
    assert_rejected("bomba.apk", &bytes, "erro: zip: limite");
}

#[test]
fn rejects_missing_or_invalid_manifest() {
    let bytes = zip(&[("classes.dex", b"x", false)]);
    assert_rejected(
        "sem-manifesto.apk",
        &bytes,
        "erro: manifesto: AndroidManifest.xml ausente",
    );
    let bytes = zip(&[("AndroidManifest.xml", b"<manifest package=\"x\"/>", false)]);
    assert_rejected("manifesto-texto.apk", &bytes, "erro: manifesto:");
}

#[test]
fn rejects_bad_usage() {
    assert_eq!(aether(&["inspect"]).status.code(), Some(2));
    let apk = apk();
    let apk = apk.to_str().unwrap();
    assert_eq!(aether(&["inspect", apk, apk]).status.code(), Some(2));
}
