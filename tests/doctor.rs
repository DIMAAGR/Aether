//! Diagnósticos estáticos para o APK do Native Probe e entradas de controle.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

use common::{aether, artifact, stderr, stdout, temp_file, zip};

fn apk() -> PathBuf {
    artifact("probe-apk/build/probe.apk")
}

fn diagnose(path: &Path) -> Output {
    aether(&["doctor", path.to_str().unwrap()])
}

fn fixture_entry(name: &str) -> Vec<u8> {
    let output = std::process::Command::new("unzip")
        .arg("-p")
        .arg(apk())
        .arg(name)
        .output()
        .expect("extrai a entrada da fixture");
    assert!(output.status.success() && !output.stdout.is_empty());
    output.stdout
}

fn diagnose_bytes(name: &str, bytes: &[u8]) -> Output {
    let path = temp_file(name, bytes);
    let result = diagnose(&path);
    std::fs::remove_file(path).unwrap();
    result
}

#[test]
fn distinguishes_static_evidence_from_execution_for_the_same_apk() {
    let path = apk();
    let report = diagnose(&path);
    let out = stdout(&report);
    assert_eq!(report.status.code(), Some(7), "{out}{}", stderr(&report));
    for expected in [
        "verificado [host] página Darwin de 16384 bytes",
        "verificado [apk] pacote dev.aether.probe, 4 entradas ZIP, SHA-256 ",
        "verificado [dex] classes.dex: cabeçalho DEX 039",
        "verificado [elf] lib/arm64-v8a/libprobe.so: AArch64, 3 PT_LOAD",
        "indeterminado [assinatura]",
        "indeterminado [execução]",
        "modo: inspeção estática",
        "resultado: indeterminado",
    ] {
        assert!(out.contains(expected), "{out}");
    }
    assert!(!out.contains("retorno:"), "{out}");

    let execution = aether(&["probe", path.to_str().unwrap()]);
    assert_eq!(execution.status.code(), Some(0), "{}", stderr(&execution));
    assert!(stdout(&execution).lines().any(|line| line == "retorno: 42"));
}

#[test]
fn diagnoses_unsupported_abi_and_invalid_or_incompatible_elf() {
    let manifest = fixture_entry("AndroidManifest.xml");
    let library = fixture_entry("lib/arm64-v8a/libprobe.so");
    let library_4k = std::fs::read(artifact("elf-minimal/build/libaether_fixture_4k.so")).unwrap();
    let mut mislabeled = library.clone();
    mislabeled[18..20].copy_from_slice(&62u16.to_le_bytes());
    for (name, path, data, expected) in [
        (
            "doctor-x86.apk",
            "lib/x86_64/libprobe.so",
            library.as_slice(),
            "incompatível [abi] o perfil exige arm64-v8a; ABIs encontradas: x86_64",
        ),
        (
            "doctor-mislabeled.apk",
            "lib/arm64-v8a/libprobe.so",
            mislabeled.as_slice(),
            "abi: e_machine 62 (x86-64)",
        ),
        (
            "doctor-invalid-elf.apk",
            "lib/arm64-v8a/libprobe.so",
            b"not ELF",
            "formato: assinatura ELF ausente",
        ),
        (
            "doctor-4k.apk",
            "lib/arm64-v8a/libprobe.so",
            library_4k.as_slice(),
            "p_align 0x1000 menor que 16 KiB",
        ),
    ] {
        let bytes = zip(&[
            ("AndroidManifest.xml", &manifest, true),
            (path, data, false),
        ]);
        let report = diagnose_bytes(name, &bytes);
        let out = stdout(&report);
        assert_eq!(report.status.code(), Some(3), "{out}{}", stderr(&report));
        assert!(out.contains(expected), "{out}");
        assert!(out.contains("resultado: incompatível"), "{out}");
        assert!(!out.contains("retorno:"), "{out}");
    }
}

#[test]
fn reports_bad_dex_without_publishing_a_partial_inventory() {
    let manifest = fixture_entry("AndroidManifest.xml");
    let mut dex = fixture_entry("classes.dex");
    *dex.last_mut().unwrap() ^= 1;
    let bytes = zip(&[
        ("AndroidManifest.xml", &manifest, true),
        ("classes.dex", &dex, false),
    ]);
    let report = diagnose_bytes("doctor-bad-dex.apk", &bytes);
    let out = stdout(&report);
    assert_eq!(report.status.code(), Some(3), "{out}{}", stderr(&report));
    assert!(out.contains("incompatível [dex] `classes.dex`:"), "{out}");
    assert!(out.contains("Adler-32"), "{out}");
    assert!(!out.contains("verificado [apk]"), "{out}");
}

#[test]
fn distinguishes_a_bad_zip_from_usage_and_host_read_errors() {
    let report = diagnose_bytes("doctor-truncated.apk", b"PK\x03\x04");
    assert_eq!(report.status.code(), Some(3));
    assert!(stdout(&report).contains("incompatível [zip] truncado"));

    let missing = temp_file("doctor-missing.apk", b"");
    std::fs::remove_file(&missing).unwrap();
    let report = diagnose(&missing);
    assert_eq!(report.status.code(), Some(4));
    assert!(stdout(&report).contains("indeterminado [leitura]"));

    assert_eq!(aether(&["doctor"]).status.code(), Some(2));
    assert_eq!(aether(&["doctor", "a.apk", "b.apk"]).status.code(), Some(2));
}
