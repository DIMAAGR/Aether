//! Utilitários compartilhados pelos testes de integração da CLI.
//!
//! As fixtures são geradas por `tests/fixtures/build-all.sh`, que exige o
//! Android NDK r28c. Se algum artefato faltar, os testes tentam gerá-lo e
//! falham com uma instrução explícita quando o NDK não está disponível.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

/// Executa `body` num processo filho em que só esse teste roda. Serve aos
/// testes de integração que carregam e liberam mapeamentos: no processo
/// compartilhado do libtest, dois testes da mesma biblioteca podem mapear
/// memória no mesmo intervalo virtual logo após a liberação e confundir a
/// conferência do outro. Análogo a `aether::shared::testing::isolated`, que
/// não é exportado para os testes de integração.
pub fn isolated(name: &str, body: impl FnOnce()) {
    const CHILD: &str = "AETHER_ISOLATED_TEST";
    if std::env::var_os(CHILD).is_some_and(|current| current == name) {
        body();
        return;
    }
    let output = Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--test-threads=1"])
        .env(CHILD, name)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "{name} falhou no processo isolado:\n{stdout}\n{stderr}"
    );
    // Um filtro que não encontra o teste também termina com sucesso.
    assert!(
        stdout.contains("test result: ok. 1 passed"),
        "{name} não executou no processo isolado:\n{stdout}"
    );
}

const ARTIFACTS: &[&str] = &[
    "elf-abi/build/libaether_abi.so",
    "elf-minimal/build/libaether_fixture.so",
    "elf-minimal/build/libaether_fault.so",
    "elf-minimal/build/libaether_fixture_4k.so",
    "elf-minimal/build/libaether_stack_nx.so",
    "elf-import/build/libaether_provider.so",
    "elf-import/build/libaether_import.so",
    "elf-lifecycle/build/libaether_provider.so",
    "elf-lifecycle/build/libaether_lifecycle.so",
    "elf-data/build/libaether_data.so",
    "elf-reloc/build/libaether_reloc.so",
    "elf-reloc/build/libaether_reloc_abs.so",
    "native-probe/build/libprobe.so",
    "native-probe/build/libprobe_control.so",
    "probe-apk/build/probe.apk",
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
        // A inicialização também é compartilhada entre executáveis libtest.
        use std::os::fd::AsRawFd;
        let lock_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        std::fs::create_dir_all(&lock_dir).unwrap();
        let lock = std::fs::File::create(lock_dir.join("fixture-build.lock")).unwrap();
        // SAFETY: o descritor permanece aberto durante o build e a verificação.
        assert_eq!(unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) }, 0);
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

/// Monta um ZIP mínimo; `deflate` comprime a entrada. Não valida nada, para
/// permitir montar arquivos inválidos de propósito.
pub fn zip(entries: &[(&str, &[u8], bool)]) -> Vec<u8> {
    fn crc32(bytes: &[u8]) -> u32 {
        !bytes.iter().fold(!0u32, |mut crc, &b| {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    0xEDB8_8320 ^ (crc >> 1)
                } else {
                    crc >> 1
                };
            }
            crc
        })
    }
    let mut out = Vec::new();
    let mut central = Vec::new();
    for &(name, data, deflate) in entries {
        let offset = out.len() as u32;
        let (method, payload) = if deflate {
            (8u16, miniz_oxide::deflate::compress_to_vec(data, 6))
        } else {
            (0u16, data.to_vec())
        };
        let fields = |h: &mut Vec<u8>| {
            h.extend_from_slice(&0u16.to_le_bytes()); // flags
            h.extend_from_slice(&method.to_le_bytes());
            h.extend_from_slice(&[0; 4]); // hora e data
            h.extend_from_slice(&crc32(data).to_le_bytes());
            h.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            h.extend_from_slice(&(data.len() as u32).to_le_bytes());
            h.extend_from_slice(&(name.len() as u16).to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes()); // extra
        };
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        fields(&mut out);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&payload);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        fields(&mut central);
        central.extend_from_slice(&[0; 10]); // comentário, disco, atributos
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let cd_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Grava `bytes` num arquivo temporário exclusivo.
pub fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    let path = std::env::temp_dir().join(format!("aether-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).unwrap();
    path
}
