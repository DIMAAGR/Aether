use std::{ffi::CString, io};

use super::Invocation;
use crate::platforms::memory::{Protection, Reservation};
use crate::subsystems::execution::elf::{PAGE_SIZE, ProcessImage};

// A ABI privada do intérprete da fixture conserva x29 e retorna via LR.
// Este marcador nunca é oferecido ao linker Bionic.
const AT_AETHER_TEST_RETURN: usize = 0x6a11;

pub(super) fn build(
    main: &ProcessImage<'_>,
    base: usize,
    interp: usize,
    invocation: &Invocation<'_>,
    cooperative: bool,
    #[cfg(feature = "vdso-clock-diagnostics")] vdso: Option<usize>,
) -> io::Result<(Reservation, usize)> {
    let page = PAGE_SIZE as usize;
    let stack_end = (invocation.stack_pages + 1) * page;
    let mut stack = Reservation::new(stack_end + page)?;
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
    } else {
        // A sessão não executa imagens set-ID nem promove credenciais.
        aux.push((17, 100)); // AT_CLKTCK, USER_HZ da ABI Linux arm64.
        aux.push((23, 0)); // AT_SECURE
        aux.push((25, 0)); // AT_RANDOM
    }
    #[cfg(feature = "vdso-clock-diagnostics")]
    if let Some(base) = vdso {
        aux.push((33, base)); // AT_SYSINFO_EHDR
    }
    aux.push((0, 0));
    // argc, argv[], NULL, envp[], NULL, auxv e as strings.
    let argc = invocation.argv.len();
    let env_start = argc + 2;
    let mut words = vec![0usize; env_start + invocation.env.len() + 1];
    words[0] = argc;
    let aux_start = words.len();
    for (key, value) in aux {
        words.extend([key, value]);
    }
    let slots = (1..=argc).chain(env_start..env_start + invocation.env.len());
    let args = invocation.argv.iter().chain(invocation.env);
    let mut data = vec![0; words.len() * 8];
    for (slot, string) in slots.clone().zip(args) {
        words[slot] = data.len();
        // A pilha já é dona dos bytes. Só o diagnóstico de NUL precisa
        // construir o erro de CString com a entrada original completa.
        let bytes = string.as_bytes();
        if bytes.contains(&0) {
            CString::new(*string).map_err(io::Error::other)?;
        }
        data.extend_from_slice(bytes);
        data.push(0);
    }
    let random_offset = data.len();
    if !cooperative {
        let mut random = [0; 16];
        crate::platforms::process::entropy(&mut random)?;
        data.extend(random);
    }
    if data.len() > page {
        return Err(io::Error::other("argumentos excedem uma página"));
    }
    let offset = stack_end - data.len().next_multiple_of(16);
    let sp = stack.base() + offset;
    for slot in slots {
        words[slot] += sp;
    }
    for entry in words[aux_start..].chunks_exact_mut(2) {
        if entry[0] == 25 {
            entry[1] = sp + random_offset;
        }
    }
    for (dst, value) in data.chunks_exact_mut(8).zip(words) {
        dst.copy_from_slice(&value.to_le_bytes());
    }
    stack.load(page..stack_end, offset, &data, Protection::ReadWrite)?;
    Ok((stack, sp))
}
