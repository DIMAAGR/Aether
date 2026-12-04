//! AET-007: relocações relativas e RELRO.
//!
//! A fixture `elf-reloc` tem seis `R_AARCH64_RELATIVE` em `DT_RELA`: quatro
//! ponteiros em `.data.rel.ro` e uma entrada do GOT, cobertos por
//! `PT_GNU_RELRO` num `PT_LOAD` RW próprio, e um ponteiro em `.data`, que
//! continua gravável. As mutações alteram cópias da fixture real nos
//! campos indicados e conferem antes o valor original, para que uma mudança
//! de layout da fixture falhe de forma explícita.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

use common::{aether, artifact, mutated, report_value, stderr, stdout};

const SPAN: &str = "65536";

fn library() -> PathBuf {
    artifact("elf-reloc/build/libaether_reloc.so")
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
        out.contains(&format!(
            "mapeamentos liberados: {SPAN} bytes, nenhuma região restante"
        )),
        "{out}"
    );
    report_value(&out, "retorno")
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| panic!("retorno ausente:\n{out}"))
}

#[test]
fn relocated_function_pointers_reach_their_targets() {
    // operations[0] = add_one, operations[1] = twice.
    assert_eq!(returned("aether_reloc_apply", &["0", "5"]), 6);
    assert_eq!(returned("aether_reloc_apply", &["1", "5"]), 10);
}

#[test]
fn relocated_value_minus_the_load_base_is_the_addend() {
    // Addends das duas primeiras relocações: os endereços virtuais de
    // add_one e twice no ELF.
    assert_eq!(returned("aether_reloc_offset", &["0"]), 0x453c);
    assert_eq!(returned("aether_reloc_offset", &["1"]), 0x4534);
}

#[test]
fn relocated_data_pointers_reach_rodata_and_data() {
    // "aether": 97 + 101 + 116 + 104 + 101 + 114.
    assert_eq!(returned("aether_reloc_string", &[]), 633);
    // counter = 40, lido pelo ponteiro em RELRO e pelo de .data.
    assert_eq!(returned("aether_reloc_data", &[]), 80);
    // .data continua gravável depois do RELRO.
    assert_eq!(returned("aether_reloc_data_write", &["7"]), 7);
}

#[test]
fn reports_relocations_and_the_final_relro_protection() {
    let output = call(&library(), "aether_reloc_data", &[]);
    let out = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{out}");
    assert!(
        out.contains("PT_GNU_RELRO 0x08548..0x09000, páginas 0x08000..0x0c000"),
        "{out}"
    );
    assert!(out.contains("relocações: 6 R_AARCH64_RELATIVE"), "{out}");

    let base = report_value(&out, "mapeamento")
        .and_then(|v| v.rsplit("0x").next())
        .and_then(|h| usize::from_str_radix(h, 16).ok())
        .unwrap_or_else(|| panic!("base ausente:\n{out}"));
    for (offset, addend) in [
        (0x8548, 0x453c),
        (0x8550, 0x4534),
        (0x8558, 0x460),
        (0x8560, 0xc648),
        (0x8638, 0x0),
        (0xc640, 0xc648),
    ] {
        let line = format!(
            "  +{offset:#07x} = base + {addend:#x} = {:#x}",
            base + addend
        );
        assert!(out.contains(&line), "{line} ausente:\n{out}");
    }
    assert!(
        out.contains("RELRO: +0x08000..+0x0c000 rw- durante a relocação, r-- depois"),
        "{out}"
    );
    // Proteções finais consultadas ao kernel.
    for region in [
        "  +0x00000..+0x04000 r--",
        "  +0x04000..+0x08000 r-x",
        "  +0x08000..+0x0c000 r--",
        "  +0x0c000..+0x10000 rw-",
    ] {
        assert!(out.contains(region), "{region} ausente:\n{out}");
    }
    assert!(
        out.contains("W^X: nenhuma região gravável e executável"),
        "{out}"
    );
}

#[test]
fn writing_to_relro_faults_in_the_child() {
    let output = call(&library(), "aether_relro_write", &[]);
    assert_eq!(output.status.code(), Some(5), "{}", stdout(&output));
    assert!(
        stderr(&output).contains("encerrado por SIGBUS"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn symbolic_relocation_is_outside_the_scope() {
    let abs = artifact("elf-reloc/build/libaether_reloc_abs.so");
    let output = call(&abs, "aether_abs_call", &["4"]);
    let (out, err) = (stdout(&output), stderr(&output));
    assert_eq!(output.status.code(), Some(3), "{out}{err}");
    assert!(
        err.contains("erro: fora do recorte: relocação R_AARCH64_ABS64 (tipo 257) em 0x8300"),
        "{err}"
    );
    assert!(!out.contains("mapeamento:"), "{out}");
}

// Posições na fixture (SHA-256 fixado em tests/fixtures/elf-reloc).
const RELA: usize = 0x3d0;
const RELA_ENTRY: usize = 24;
const DYNAMIC: usize = 0x568;
const PHDRS: usize = 0x40;
const PHDR: usize = 56;
const RELRO_PHDR: usize = 6;
const DT_RELAENT: u64 = 9;
const DT_RELASZ: u64 = 8;

fn u64_at(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap())
}

/// Altera o campo de 64 bits em `at`, conferindo antes o valor original.
fn set(bytes: &mut [u8], at: usize, expected: u64, value: u64) {
    assert_eq!(
        u64_at(bytes, at),
        expected,
        "layout da fixture mudou em {at:#x}"
    );
    bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
}

/// Posição do valor da entrada dinâmica `tag`.
fn dynamic_value(bytes: &[u8], tag: u64) -> usize {
    (0..)
        .map(|i| DYNAMIC + i * 16)
        .find(|&at| u64_at(bytes, at) == tag)
        .unwrap()
        + 8
}

type Mutation = Box<dyn FnOnce(&mut Vec<u8>)>;

fn rela(field: usize, expected: u64, value: u64) -> Mutation {
    Box::new(move |b| set(b, RELA + field, expected, value))
}

#[test]
fn rejects_malformed_relocations_before_mapping() {
    let cases: Vec<(&str, Mutation, &str)> = vec![
        (
            "destino-texto",
            rela(0, 0x8548, 0x4470),
            "formato: destino de relocação 0x4470 em PT_LOAD sem escrita (r-x)",
        ),
        (
            "destino-fora",
            rela(0, 0x8548, 0x2_0000),
            "formato: destino de relocação 0x20000 fora dos PT_LOAD",
        ),
        (
            "destino-overflow",
            rela(0, 0x8548, u64::MAX - 7),
            "formato: destino de relocação 0xfffffffffffffff8 inválido",
        ),
        (
            "destino-desalinhado",
            rela(0, 0x8548, 0x8549),
            "formato: destino de relocação 0x8549 não alinhado a 8 bytes",
        ),
        (
            "destino-fim-do-segmento",
            rela(RELA_ENTRY * 5, 0xc640, 0xc650),
            "formato: destino de relocação 0xc650 fora dos PT_LOAD",
        ),
        (
            "tipo-abs64",
            rela(8, 0x403, 0x101),
            "fora do recorte: relocação R_AARCH64_ABS64 (tipo 257) em 0x8548",
        ),
        (
            "tipo-desconhecido",
            rela(8, 0x403, 0x7fff),
            "fora do recorte: relocação desconhecida (tipo 32767) em 0x8548",
        ),
        (
            "relativa-com-simbolo",
            rela(8, 0x403, (1 << 32) | 0x403),
            "fora do recorte: R_AARCH64_RELATIVE em 0x8548 referencia o símbolo 1",
        ),
        (
            "relaent",
            Box::new(|b| {
                let at = dynamic_value(b, DT_RELAENT);
                set(b, at, 24, 16)
            }),
            "formato: DT_RELAENT diferente de 24",
        ),
        (
            "relasz",
            Box::new(|b| {
                let at = dynamic_value(b, DT_RELASZ);
                set(b, at, 144, 143)
            }),
            "formato: DT_RELASZ não é múltiplo de 24",
        ),
        (
            "tabela-fora",
            Box::new(|b| {
                let at = dynamic_value(b, DT_RELASZ);
                set(b, at, 144, 144 + 24 * 0x1000)
            }),
            "formato: tabela DT_RELA fora dos bytes de arquivo de um PT_LOAD",
        ),
        (
            "relro-em-texto",
            Box::new(|b| set(b, PHDRS + RELRO_PHDR * PHDR + 16, 0x8548, 0x4468)),
            "formato: PT_GNU_RELRO 0x4468..0x4f20 fora de um PT_LOAD gravável",
        ),
        (
            "relro-alem-do-segmento",
            Box::new(|b| set(b, PHDRS + RELRO_PHDR * PHDR + 40, 0xab8, 0x4000)),
            "formato: PT_GNU_RELRO 0x8548..0xc548 fora de um PT_LOAD gravável",
        ),
    ];
    for (name, change, expected) in cases {
        let path = mutated(&library(), &format!("reloc-{name}"), change);
        let output = call(&path, "aether_reloc_data", &[]);
        let (out, err) = (stdout(&output), stderr(&output));
        std::fs::remove_file(&path).ok();
        assert_eq!(output.status.code(), Some(3), "{name}: {out}{err}");
        assert!(err.contains(&format!("erro: {expected}")), "{name}: {err}");
        assert!(
            !out.contains("mapeamento:"),
            "{name} chegou a mapear:\n{out}"
        );
    }
}

#[test]
fn relative_addends_are_values_and_need_not_be_dereferenceable() {
    for value in [u64::MAX, 0x10000, 0x7000, 0x1_0000_0000] {
        let path = mutated(&library(), "addend", |b| set(b, RELA + 16, 0x453c, value));
        let output = call(&path, "aether_reloc_offset", &["0"]);
        std::fs::remove_file(path).unwrap();
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert_eq!(
            report_value(&stdout(&output), "retorno")
                .unwrap()
                .parse::<i64>()
                .unwrap(),
            value as i64
        );
    }
}
