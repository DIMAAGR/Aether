//! Fronteira da primeira dependência ELF e limpeza em falhas parciais.
mod common;

use aether::{execution::abi::Invocation, runner};
use common::{aether, artifact, stderr, stdout};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

const PROVIDER: &str = "libaether_provider.so";
struct Fixture(PathBuf);

impl Fixture {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("aether-import-{}-{name}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let fixture = Self(dir);
        for file in [PROVIDER, "libaether_import.so"] {
            fs::copy(
                artifact(&format!("elf-import/build/{file}")),
                fixture.0.join(file),
            )
            .unwrap();
        }
        fixture
    }
    fn consumer(&self) -> PathBuf {
        self.0.join("libaether_import.so")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

struct RemoveBeforeCall<'a> {
    provider: &'a Path,
    report: Vec<u8>,
}
impl Write for RemoveBeforeCall<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.report.write(data)
    }
    fn flush(&mut self) -> io::Result<()> {
        fs::remove_file(self.provider)
    }
}

#[test]
fn bound_provider_remains_live_through_call_and_is_released() {
    let files = Fixture::new("lifetime");
    let path = files.0.join(PROVIDER);
    let mut out = RemoveBeforeCall {
        provider: &path,
        report: Vec::new(),
    };
    let value = runner::call(
        &files.consumer(),
        "aether_import",
        Invocation::Int64(&[5]),
        &mut out,
    )
    .unwrap();
    assert_eq!(value, 17);
    assert!(!path.exists());
    let report = String::from_utf8(out.report).unwrap();
    assert!(
        report.contains("provedor | mapeamentos liberados: 49152 bytes, nenhuma região restante")
    );
    assert!(report.contains("\nmapeamentos liberados: 49152 bytes, nenhuma região restante"));
}

#[test]
fn missing_import_releases_both_reservations_before_reporting_failure() {
    let files = Fixture::new("rollback");
    let path = files.consumer();
    let mut bytes = fs::read(&path).unwrap();
    let idx = bytes
        .windows(13)
        .position(|s| s == b"aether_scale\0")
        .unwrap();
    bytes[idx] = b'x';
    fs::write(&path, bytes).unwrap();
    let result = aether(&["call", path.to_str().unwrap(), "aether_import", "5"]);
    let error = stderr(&result);
    assert_eq!(result.status.code(), Some(3), "{error}");
    for field in [
        "libaether_import.so",
        "ABS64 em 0x8318",
        "xether_scale",
        PROVIDER,
        "rollback confirmado pelo kernel (consumidor 49152 bytes, provedor 49152 bytes)",
    ] {
        assert!(error.contains(field), "{error}");
    }
    assert!(!stdout(&result).contains("chamada:"));
}

#[test]
fn provider_must_have_the_declared_identity_and_be_a_leaf() {
    let files = Fixture::new("identity");
    for other in [
        artifact("elf-reloc/build/libaether_reloc_abs.so"),
        files.consumer(),
    ] {
        fs::copy(other, files.0.join(PROVIDER)).unwrap();
        let result = aether(&[
            "call",
            files.consumer().to_str().unwrap(),
            "aether_import",
            "5",
        ]);
        assert_eq!(result.status.code(), Some(3));
        assert!(stderr(&result).contains("provedor folha com SONAME correspondente"));
        assert!(!stdout(&result).contains("chamada:"));
    }
}

#[test]
fn rejects_out_of_scope_dependency_and_runpath_before_opening_files() {
    let files = Fixture::new("admission");
    let path = files.consumer();
    let original = fs::read(&path).unwrap();
    for (field, expected) in [
        ("libaether_provider.so", "DT_NEEDED fora da prova"),
        ("$ORIGIN", "DT_RUNPATH=$ORIGIN"),
    ] {
        let mut bytes = original.clone();
        let i = bytes
            .windows(field.len())
            .position(|s| s == field.as_bytes())
            .unwrap();
        bytes[i] = b'/';
        fs::write(&path, bytes).unwrap();
        let result = aether(&["call", path.to_str().unwrap(), "aether_import", "5"]);
        assert_eq!(result.status.code(), Some(3));
        assert!(stderr(&result).contains(expected));
        assert!(!stdout(&result).contains("provedor:"));
    }
}
