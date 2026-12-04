//! AET-006: dados inicializados, BSS e proteção efetiva de cada segmento.
//!
//! A fixture `elf-data` tem três `PT_LOAD` (R, R E e RW). O RW traz `.data`
//! do arquivo e um BSS de 64 KiB que ocupa páginas além do conteúdo do
//! arquivo. Cada chamada roda em um processo filho novo.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

use common::{aether, artifact, mutated, stderr, stdout};

fn library() -> PathBuf {
    artifact("elf-data/build/libaether_data.so")
}

fn call(library: &Path, symbol: &str, args: &[&str]) -> Output {
    let mut argv = vec!["call", library.to_str().unwrap(), symbol];
    argv.extend_from_slice(args);
    aether(&argv)
}

fn returned(symbol: &str, args: &[&str]) -> i64 {
    let output = call(&library(), symbol, args);
    let out = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{out}{}", stderr(&output));
    assert!(
        out.contains("mapeamentos liberados: 114688 bytes, nenhuma região restante"),
        "{out}"
    );
    common::report_value(&out, "retorno")
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| panic!("retorno ausente:\n{out}"))
}

#[test]
fn initialized_data_comes_from_the_file_and_is_writable() {
    // 40 + 1 + 2 + 3 + 4.
    assert_eq!(returned("aether_data_sum", &[]), 50);
    // Escrita e releitura em .data; cada processo recomeça do valor do arquivo.
    assert_eq!(returned("aether_data_add", &["2"]), 42);
    assert_eq!(returned("aether_data_add", &["-40"]), 0);
}

#[test]
fn bss_starts_zeroed_and_is_writable_up_to_its_last_page() {
    assert_eq!(returned("aether_bss_nonzero", &[]), 0);
    assert_eq!(returned("aether_bss_fill", &["3"]), 3 * 8192);
    assert_eq!(returned("aether_bss_fill", &["-1"]), -8192);
}

#[test]
fn read_only_data_is_readable() {
    assert_eq!(returned("aether_rodata_read", &[]), 0x5a5a);
}

#[test]
fn reports_bss_and_the_effective_protection_of_each_segment() {
    let output = call(&library(), "aether_data_sum", &[]);
    let out = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    for line in [
        "PT_LOAD 0x00000..0x003c0 r-- offset 0x0 align 0x4000\n",
        "PT_LOAD 0x043c0..0x044b4 r-x offset 0x3c0 align 0x4000\n",
        "PT_LOAD 0x084b8..0x18570 rw- offset 0x4b8 align 0x4000, arquivo 0xb8, zerados 0x10000\n",
        // Proteções consultadas ao kernel: o BSS inteiro fica em rw-.
        "  +0x00000..+0x04000 r--\n",
        "  +0x04000..+0x08000 r-x\n",
        "  +0x08000..+0x1c000 rw-\n",
        "W^X: nenhuma região gravável e executável\n",
    ] {
        assert!(out.contains(line), "linha ausente: {line}{out}");
    }
}

#[test]
fn guest_accesses_against_segment_protection_fault_in_the_child() {
    // Escrita em r--, escrita em r-x e execução em rw-. O macOS entrega
    // SIGBUS nesses acessos; Linux/Android entregaria SIGSEGV.
    for symbol in [
        "aether_rodata_write",
        "aether_text_write",
        "aether_data_execute",
    ] {
        let output = call(&library(), symbol, &[]);
        let (out, err) = (stdout(&output), stderr(&output));
        assert_eq!(output.status.code(), Some(5), "{symbol}: {out}{err}");
        assert!(out.contains(&format!("chamada: {symbol}()")), "{out}");
        assert!(out.contains("encerrado por SIGBUS"), "{symbol}: {out}");
        assert!(!out.contains("retorno:"), "{symbol}: {out}");
    }
}

/// Alteração aplicada a uma cópia da fixture.
type Mutation = Box<dyn FnOnce(&mut Vec<u8>)>;

/// Altera `p_flags` do program header `index` (ordem do arquivo).
fn with_flags(index: usize, change: fn(u32) -> u32) -> Mutation {
    Box::new(move |b: &mut Vec<u8>| {
        let phoff = u64::from_le_bytes(b[32..40].try_into().unwrap()) as usize;
        let at = phoff + index * 56 + 4;
        let flags = u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        b[at..at + 4].copy_from_slice(&change(flags).to_le_bytes());
    })
}

/// Índice do program header de tipo `kind` com flags `flags`.
fn program_header(kind: u32, flags: u32) -> usize {
    let b = std::fs::read(library()).unwrap();
    let phoff = u64::from_le_bytes(b[32..40].try_into().unwrap()) as usize;
    let phnum = u16::from_le_bytes(b[56..58].try_into().unwrap()) as usize;
    (0..phnum)
        .find(|i| {
            let at = phoff + i * 56;
            u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) == kind
                && u32::from_le_bytes(b[at + 4..at + 8].try_into().unwrap()) == flags
        })
        .expect("program header")
}

#[test]
fn rejects_incompatible_segment_permissions_before_mapping() {
    const PT_LOAD: u32 = 1;
    const X: u32 = 1;
    const W: u32 = 2;
    const R: u32 = 4;
    let rw = program_header(PT_LOAD, R | W);
    let rx = program_header(PT_LOAD, R | X);

    for (name, change, expected) in [
        (
            "rwx",
            with_flags(rw, |f| f | X),
            "gravável e executável viola W^X",
        ),
        (
            "sem-leitura",
            with_flags(rx, |f| f & !R),
            "segmento sem leitura",
        ),
    ] {
        let path = mutated(&library(), name, change);
        let output = call(&path, "aether_data_sum", &[]);
        let (out, err) = (stdout(&output), stderr(&output));
        std::fs::remove_file(&path).ok();
        assert_eq!(output.status.code(), Some(3), "{name}: {out}{err}");
        assert!(err.contains(expected), "{name}: {err}");
        assert!(
            !out.contains("mapeamento:"),
            "{name} chegou a mapear:\n{out}"
        );
    }
}

#[test]
fn exec_stack_request_keeps_the_stack_non_executable() {
    let stack = program_header(0x6474_e551, 6);
    let path = mutated(&library(), "pilha-x", with_flags(stack, |f| f | 1));
    let output = call(&path, "aether_data_sum", &[]);
    std::fs::remove_file(path).unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(stdout(&output).contains("pilha: rw-"));
    assert!(stdout(&output).contains("retorno: 50"));
}
