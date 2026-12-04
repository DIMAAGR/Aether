//! Utilitários compartilhados pelos testes de integração da CLI.
//!
//! As fixtures são geradas por `tests/fixtures/build-all.sh`, que exige o
//! Android NDK r28c. Se algum artefato faltar, os testes tentam gerá-lo e
//! falham com uma instrução explícita quando o NDK não está disponível.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

const ARTIFACTS: &[&str] = &[
    "elf-minimal/build/libaether_fixture.so",
    "elf-minimal/build/libaether_fault.so",
    "elf-minimal/build/libaether_fixture_4k.so",
    "native-probe/build/libprobe.so",
    "native-probe/build/libprobe_control.so",
];

/// Caminho de um artefato relativo a `tests/fixtures`, gerando-o se preciso.
pub fn artifact(relative: &str) -> PathBuf {
    assert!(
        ARTIFACTS.contains(&relative),
        "artefato desconhecido: {relative}"
    );
    fixtures_root().join(relative)
}

fn fixtures_root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let ready = || ARTIFACTS.iter().all(|a| root.join(a).is_file());
        if !ready() {
            let status = Command::new(root.join("build-all.sh")).status();
            assert!(
                status.is_ok_and(|s| s.success()) && ready(),
                "fixtures ausentes: rode tests/fixtures/build-all.sh com o NDK r28c \
                 (ANDROID_NDK_HOME)"
            );
        }
        root
    })
}

pub fn aether(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_aether"))
        .args(args)
        .output()
        .expect("executa a CLI")
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Valor de uma linha `chave: valor` do relatório.
pub fn report_value<'a>(out: &'a str, key: &str) -> Option<&'a str> {
    out.lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(": "))
}

/// Copia `source` com uma alteração, num arquivo temporário exclusivo.
pub fn mutated(source: &Path, name: &str, change: impl FnOnce(&mut Vec<u8>)) -> PathBuf {
    let mut bytes = std::fs::read(source).unwrap();
    change(&mut bytes);
    let path = std::env::temp_dir().join(format!("aether-{}-{name}.so", std::process::id()));
    std::fs::write(&path, bytes).unwrap();
    path
}
