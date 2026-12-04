//! Pilha e transferência de controle da prova de entrada ELF ARM64.
//! O mapeamento inicial pertence ao carregador de processo. Relocações,
//! dependências e RELRO são responsabilidade do intérprete selecionado.
use super::{
    elf::{PAGE_SIZE, ProcessImage},
    loader::LoadedImage,
};
use crate::platform::memory::{Protection, Reservation};
use std::{ffi::CString, io, io::Write};

std::arch::global_asm!(
    r#"
.text
.p2align 2
.private_extern _aether_enter_fixture
_aether_enter_fixture:
    stp x29, x30, [sp, #-32]!
    mov x29, sp
    stp x19, x20, [sp, #16]
    mov sp, x1
    blr x0
    mov sp, x29
    ldp x19, x20, [sp, #16]
    ldp x29, x30, [sp], #32
    ret
"#
);
unsafe extern "C" {
    fn aether_enter_fixture(entry: usize, sp: usize) -> i64;
}

// A ABI privada do intérprete da fixture conserva x29 e retorna via LR.
// Este marcador nunca é oferecido ao linker Bionic.
const AT_AETHER_TEST_RETURN: usize = 0x6a11;

fn initial_stack(
    main: &ProcessImage<'_>,
    base: usize,
    interp: usize,
    arg: &str,
    env: &str,
    cooperative: bool,
) -> io::Result<(Reservation, usize)> {
    let page = PAGE_SIZE as usize;
    if arg.len() > page || env.len() > page {
        return Err(io::Error::other("argumentos excedem uma página"));
    }
    let mut stack = Reservation::new(6 * page)?;
    let strings = ["aether-entry", arg, env].map(CString::new);
    let mut aux = vec![
        (3, base + main.phdr),
        (4, 56),
        (5, usize::from(main.phnum)),
        (6, page),
        (7, interp),
        (9, base + main.entry),
    ];
    if cooperative {
        aux.push((AT_AETHER_TEST_RETURN, 1));
    }
    aux.push((0, 0));
    // argc, argv[0..2], NULL, envp[0], NULL, auxv, depois as strings.
    let mut words = vec![2usize, 0, 0, 0, 0, 0];
    for (key, value) in aux {
        words.extend([key, value]);
    }
    let mut data = vec![0; words.len() * 8];
    for (slot, s) in [1, 2, 4].into_iter().zip(strings) {
        words[slot] = data.len();
        data.extend_from_slice(s.map_err(io::Error::other)?.as_bytes_with_nul());
    }
    if data.len() > page {
        return Err(io::Error::other("argumentos excedem uma página"));
    }
    let offset = 5 * page - data.len().next_multiple_of(16);
    let sp = stack.base() + offset;
    for slot in [1, 2, 4] {
        words[slot] += sp;
    }
    for (dst, value) in data.chunks_exact_mut(8).zip(words) {
        dst.copy_from_slice(&value.to_le_bytes());
    }
    stack.load(page..5 * page, offset, &data, Protection::ReadWrite)?;
    Ok((stack, sp))
}

pub const PROBE_INTERP: &str = "/data/local/tmp/aether-diff/aether-interp";
pub const BIONIC_INTERP: &str = "/system/bin/linker64";

/// Mede apenas as imagens próprias da prova e o bootstrap upstream identificado.
/// O resolvedor recebe o caminho PT_INTERP no ambiente Android.
///
/// # Safety
/// O executável e o intérprete cooperativo devem ser as fixtures verificadas:
/// usam apenas o bloco de entrada fornecido, conservam x29 e devolvem o
/// controle sincronicamente. O linker Bionic segue pelo diagnóstico separado.
pub unsafe fn probe(
    bytes: &[u8],
    resolve: impl FnOnce(&str) -> io::Result<Option<Vec<u8>>>,
    arg: &str,
    env: &str,
    out: &mut impl Write,
) -> Result<i64, Box<dyn std::error::Error>> {
    let main = ProcessImage::parse(bytes)?;
    let name = main.interpreter.ok_or("PT_INTERP ausente")?;
    let interpreter = resolve(name)?.ok_or_else(|| format!("intérprete ausente: {name}"))?;
    let interp = ProcessImage::parse(&interpreter)?;
    if interp.interpreter.is_some() || !matches!(name, PROBE_INTERP | BIONIC_INTERP) {
        return Err("intérprete fora da prova".into());
    }
    let app = LoadedImage::map_segments(&main.segments, main.bytes)?;
    let ld = LoadedImage::map_segments(&interp.segments, interp.bytes)?;
    let cooperative = name == PROBE_INTERP;
    let (stack, sp) = initial_stack(&main, app.base(), ld.base(), arg, env, cooperative)?;
    for (label, regions) in [
        ("PIE", app.regions()?),
        ("intérprete", ld.regions()?),
        ("pilha", stack.regions()?),
    ] {
        if label == "pilha" {
            let page = PAGE_SIZE as usize;
            let layout: Vec<_> = regions
                .iter()
                .map(|r| (r.range.clone(), r.protection.to_string()))
                .collect();
            if layout
                != [
                    (0..page, "---".into()),
                    (page..5 * page, "rw-".into()),
                    (5 * page..6 * page, "---".into()),
                ]
            {
                return Err("pilha ou guardas com proteção inesperada".into());
            }
        }
        if regions.is_empty()
            || regions
                .iter()
                .any(|r| r.protection.violates_wx() || (label == "pilha" && r.protection.execute))
        {
            return Err("proteções do processo incompatíveis".into());
        }
        writeln!(out, "processo: {label} mapeado, W^X verificado")?;
    }
    let entry = ld.base() + interp.entry;
    let result = if cooperative {
        // SAFETY: contrato documentado acima; as três reservas ficam vivas.
        Ok(unsafe { aether_enter_fixture(entry, sp) })
    } else {
        Err(bionic_boundary(entry, sp))
    };
    app.release()?;
    ld.release()?;
    stack.release()?;
    writeln!(out, "processo: três reservas liberadas e conferidas")?;
    Ok(result?)
}

// Ponto de observação para a prova em depurador, antes da transferência.
// O caminho normal mantém o TLS da thread Darwin sob controle do host.
#[inline(never)]
fn bionic_boundary(entry: usize, sp: usize) -> String {
    format!("bootstrap Bionic pendente: TLS inicial (TPIDR_EL0), entrada {entry:#x}, SP {sp:#x}")
}
