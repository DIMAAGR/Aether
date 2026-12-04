//! Admite janelas RX auditadas e instala seus stubs próximos ao destino.
use super::{MRS, MSR, Plan, Strategy, add_svc, encode, sha256_hex};
use crate::platform::memory::{Protection, Reservation, anonymous, page_size};
use std::{fs::File, io, os::unix::fs::FileExt};

/// O SHA identifica a biblioteca inteira. Os limites são o PT_LOAD RX
/// observado em llvm-readelf, antes de arredondar para a página.
fn executable_segment(hash: &str) -> Option<(usize, usize)> {
    Some(match hash {
        // Native Probe de teste, um trecho de retorno constante.
        "b3e0f52e6e0280b689c4ce37b5dbe2afbbc3012306e943ccfe3e45e8e278df20" => (0x25c, 8),
        "1c793885eb53259c0777f235161ca21667cbf57f786ec0a2edd65a3cc535b3c5" => (0x44000, 0x8a160), // libc
        "4841d2c7d1959019ccbdb252a9b844bd874f7c9c53003189353b18cd69bef747" => (0x4000, 0x2c0), // libdl
        "9cc799be57e74ba89f62cc264389d88db99f14f2444ff600fb2ea3804f1747c0" => (0x14000, 0x23380), // libm
        "1207b665253e04fb609064eb273f54d779138900a63cb7f6660c66b06a51b322" => (0x4000, 0x3c90), // libnetd_client
        "794eb8fafd7be35da3725e9ec0b15189c6f4f2544f5b78afd8a647dde5b69195" => (0x84d60, 0x798c8), // libc++
        _ => return None,
    })
}

/// # Safety
/// O intervalo de destino pertence integralmente ao espaço Linux e ainda
/// está sob o controle exclusivo da carga. O chamador retém a reserva de
/// stubs pelo tempo de vida de todas as páginas de código correspondentes.
pub(crate) unsafe fn publish_fixed_code(
    file: &File,
    address: usize,
    offset: usize,
    len: usize,
) -> io::Result<Option<Reservation>> {
    let size = usize::try_from(file.metadata()?.len()).map_err(io::Error::other)?;
    if size > 16 * 1024 * 1024 {
        return Err(io::Error::other("arquivo executável acima do perfil"));
    }
    let mut bytes = vec![0; size];
    file.read_exact_at(&mut bytes, 0)?;
    let hash = sha256_hex(&bytes);
    let (start, amount) = executable_segment(&hash)
        .ok_or_else(|| io::Error::other("ELF fora do inventário executável"))?;
    let page = page_size();
    let end = start + amount;
    if start / page * page != offset || Some(end.next_multiple_of(page)) != offset.checked_add(len)
    {
        return Err(io::Error::other("faixa RX diverge de PT_LOAD auditado"));
    }
    let text = start - offset..end - offset;
    let mut payload = vec![0; len];
    let source = &bytes[offset..bytes.len().min(offset + len)];
    payload[..source.len()].copy_from_slice(source);
    let sites = payload[text.clone()]
        .chunks_exact(4)
        .filter(|word| {
            let op = u32::from_le_bytes((*word).try_into().unwrap());
            matches!(op & !31, MRS | MSR) || op & 0xffe0_001f == 0xd400_0001
        })
        .count();

    let aux = if sites == 0 {
        None
    } else {
        let capacity = (128 + 128 * sites).next_multiple_of(page);
        let hint = address
            .checked_add(len)
            .ok_or_else(|| io::Error::other("destino RX inválido"))?;
        let mut aux = Reservation::with_hint(capacity, hint)?;
        let tail = aux
            .base()
            .checked_sub(address)
            .filter(|delta| *delta >= len)
            .ok_or_else(|| io::Error::other("stubs precisam de endereço acima da janela RX"))?;
        let mut code = encode(
            &payload,
            text.clone(),
            tail,
            None,
            &Plan::resolve(Strategy::PRODUCTION)?,
        )?;
        add_svc(&payload, text, &mut code, tail, None)?;
        if hash == "1c793885eb53259c0777f235161ca21667cbf57f786ec0a2edd65a3cc535b3c5" {
            super::x18::patch(&payload, &mut code, tail, offset, super::x18::LIBC_X18)?;
        }
        aux.load(0..capacity, 0, &code.stubs, Protection::ReadExecute)?;
        payload = code.file;
        Some(aux)
    };
    let mut image = Reservation::new(len)?;
    image.load(0..len, 0, &payload, Protection::ReadExecute)?;
    // SAFETY: o chamador confirmou posse do destino; a origem é imutável e RX.
    unsafe { anonymous::install_rx(&image, address)? };
    Ok(aux)
}
