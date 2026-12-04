//! Integração da CLI com as fixtures ELF da AET-002 e da AET-003.
//!
//! A fixture é gerada por `tests/fixtures/elf-minimal/build.sh`, que exige o
//! Android NDK r28c. Se o artefato não existir, os testes tentam gerá-lo e
//! falham com uma instrução explícita quando o NDK não está disponível.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

const SYMBOL: &str = "aether_fixture_combine";

fn fixture_dir() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/elf-minimal");
        let build = dir.join("build");
        let ready = || {
            ["libaether_fixture.so", "libaether_fault.so"]
                .iter()
                .all(|name| build.join(name).is_file())
        };
        if !ready() {
            let status = Command::new(dir.join("build.sh")).status();
            assert!(
                status.is_ok_and(|s| s.success()) && ready(),
                "fixtures ausentes: rode tests/fixtures/elf-minimal/build.sh com o NDK r28c \
                 (ANDROID_NDK_HOME)"
            );
        }
        build
    })
}

fn fixture() -> PathBuf {
    fixture_dir().join("libaether_fixture.so")
}

fn aether(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_aether"))
        .args(args)
        .output()
        .expect("executa a CLI")
}

fn call(library: &Path, args: &[&str]) -> Output {
    let mut all = vec!["call", library.to_str().unwrap(), SYMBOL];
    all.extend_from_slice(args);
    aether(&all)
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Copia a fixture com uma alteração, num arquivo temporário exclusivo.
fn mutated(name: &str, change: impl FnOnce(&mut Vec<u8>)) -> PathBuf {
    let mut bytes = std::fs::read(fixture()).unwrap();
    change(&mut bytes);
    let path = std::env::temp_dir().join(format!("aether-{}-{name}.so", std::process::id()));
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn returns_the_values_defined_by_the_fixture() {
    for (args, expected) in [
        (["2", "5"], 2005),
        (["5", "2"], 5002),
        (["-7", "42"], -6958),
    ] {
        let output = call(&fixture(), &args);
        let out = stdout(&output);
        assert_eq!(output.status.code(), Some(0), "{out}{}", stderr(&output));
        assert!(out.contains(&format!("retorno: {expected}\n")), "{out}");
        assert!(out.contains("mapeamentos liberados\n"), "{out}");
    }
}

#[test]
fn reports_observed_protections_with_wx() {
    let output = call(&fixture(), &["1", "1"]);
    let out = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    for region in [
        "+0x00000..+0x04000 r--",
        "+0x04000..+0x08000 r-x",
        "+0x08000..+0x0c000 rw-",
    ] {
        assert!(out.contains(region), "região {region} ausente:\n{out}");
    }
    assert!(
        out.contains("W^X: nenhuma região gravável e executável"),
        "{out}"
    );
}

#[test]
fn runs_the_call_in_a_child_process() {
    let output = call(&fixture(), &["2", "5"]);
    let out = stdout(&output);
    let child_pid: u32 = out
        .lines()
        .find_map(|l| l.strip_prefix("filho ")?.split(':').next()?.parse().ok())
        .unwrap_or_else(|| panic!("linha do filho ausente:\n{out}"));
    assert_ne!(child_pid, std::process::id());
    assert!(
        out.contains(&format!("filho {child_pid}: saída 0")),
        "{out}"
    );
}

#[test]
fn rejects_invalid_inputs_before_mapping() {
    let truncated = mutated("truncado", |b| b.truncate(100));
    let wrong_abi = mutated("x86-64", |b| {
        b[18..20].copy_from_slice(&62u16.to_le_bytes())
    });
    // p_align do primeiro PT_LOAD (segundo program header) para 4 KiB.
    let only_4k = mutated("4k", |b| {
        let at = 64 + 56 + 48;
        b[at..at + 8].copy_from_slice(&0x1000u64.to_le_bytes());
    });

    for (path, kind) in [
        (&truncated, "formato"),
        (&wrong_abi, "abi"),
        (&only_4k, "alinhamento"),
    ] {
        let output = call(path, &["1", "2"]);
        let (out, err) = (stdout(&output), stderr(&output));
        assert_eq!(output.status.code(), Some(3), "{kind}: {out}{err}");
        assert!(err.contains(&format!("erro: {kind}:")), "{kind}: {err}");
        assert!(
            !out.contains("mapeamento:"),
            "{kind} chegou a mapear:\n{out}"
        );
        std::fs::remove_file(path).ok();
    }
}

#[test]
fn rejects_missing_symbol() {
    let output = aether(&["call", fixture().to_str().unwrap(), "nao_existe"]);
    assert_eq!(output.status.code(), Some(3));
    assert!(
        stderr(&output).contains("erro: símbolo:"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn rejects_bad_usage() {
    assert_eq!(aether(&[]).status.code(), Some(2));
    assert_eq!(call(&fixture(), &["1", "2", "3"]).status.code(), Some(2));
    assert_eq!(call(&fixture(), &["um"]).status.code(), Some(2));
}

#[test]
fn reports_a_controlled_trap_in_the_child() {
    let library = fixture_dir().join("libaether_fault.so");
    let output = aether(&["call", library.to_str().unwrap(), "aether_fixture_trap"]);
    let (out, err) = (stdout(&output), stderr(&output));

    assert_eq!(output.status.code(), Some(5), "{out}{err}");
    assert!(out.contains("chamada: aether_fixture_trap()"), "{out}");
    assert!(
        out.lines()
            .any(|line| line.starts_with("filho ") && line.contains("encerrado por SIGTRAP")),
        "{out}"
    );
    assert!(
        err.contains("o processo filho foi encerrado por SIGTRAP"),
        "{err}"
    );
    assert!(!out.contains("retorno:"), "{out}");
}
