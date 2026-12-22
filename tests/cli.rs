//! Integração do comando `call` com as fixtures da AET-002 e da AET-003.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

use common::{aether, artifact, mutated, stderr, stdout};

const SYMBOL: &str = "aether_fixture_combine";

fn fixture() -> PathBuf {
    artifact("elf-minimal/build/libaether_fixture.so")
}

fn call(library: &Path, args: &[&str]) -> Output {
    let mut all = vec!["call", library.to_str().unwrap(), SYMBOL];
    all.extend_from_slice(args);
    aether(&all)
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
        assert!(out.contains("mapeamentos liberados: "), "{out}");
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
    let truncated = mutated(&fixture(), "truncado", |b| b.truncate(100));
    let wrong_abi = mutated(&fixture(), "x86-64", |b| {
        b[18..20].copy_from_slice(&62u16.to_le_bytes())
    });
    // Mesma fonte linkada pelo NDK com páginas de 4 KiB.
    let only_4k = artifact("elf-minimal/build/libaether_fixture_4k.so");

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
    }
    std::fs::remove_file(truncated).ok();
    std::fs::remove_file(wrong_abi).ok();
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
    let library = artifact("elf-minimal/build/libaether_fault.so");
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

#[cfg(feature = "keystore")]
#[test]
fn visual_commands_reject_invalid_requests_before_provisioning() {
    for args in [
        &["install"][..],
        &["install", "counter", "--hold", "1"],
        &["install", "--yes"],
        &["uninstall"],
        &["uninstall", "--force", "org.example"],
        &["run", "counter", "--no-install"],
        &["run", "input", "--hold", "0"],
        &["run", "hello", "--hold", "301"],
    ] {
        assert_eq!(aether(args).status.code(), Some(2), "{args:?}");
    }
    for action in ["run", "install"] {
        let output = aether(&[
            action,
            artifact("elf-minimal/build/libaether_fixture.so")
                .to_str()
                .unwrap(),
        ]);
        assert_eq!(output.status.code(), Some(3));
        assert!(!stdout(&output).contains("evidência"));
    }
}
