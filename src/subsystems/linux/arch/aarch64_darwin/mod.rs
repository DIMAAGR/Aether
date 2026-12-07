mod images;
mod library;
pub(crate) use images::{DALVIKVM, art_relro, prepare, prepare_with};
pub(crate) use library::publish_fixed_code;
pub(crate) fn prepare_dalvikvm(file: &[u8], tail: usize) -> io::Result<Adapted> {
    let identity = sha256_hex(file);
    if identity != DALVIKVM {
        return Err(io::Error::other("dalvikvm64 fora do inventário"));
    }
    let mut code = images::adapt(&identity, Strategy::PRODUCTION, file, tail)?;
    tp::add_svc(file, 0x4000..0x4ee0, &mut code, tail, None, None)?;
    Ok(code)
}

// Mesmo formato de trecho auxiliar. A ponte Linux restaura todos os
// registradores e grava o retorno cru em x0 em vez de devolver uma célula.
pub(crate) fn add_linux_gates(original: &[u8], code: &mut Adapted, tail: usize) -> io::Result<()> {
    if sha256_hex(original) != images::LINKER {
        return Err(io::Error::other("linker Linux desconhecido"));
    }
    tp::add_svc(
        original,
        0x4c000..0x15f9e0,
        code,
        tail,
        Some("eff0cd9e03e10a8305247bebd7b53f1cd96c945ade479c6b2f1e58d5f2e89ca9"),
        None,
    )?;
    tp::patch_x18(original, code, tail, 0, images::LINKER_X18)
}

use crate::platforms::thread_pointer::{self as tp, Adapted, Strategy};
use crate::shared::algorithms::digest::sha256_hex;
use std::io;
