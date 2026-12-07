//! Admite janelas RX auditadas e instala seus stubs próximos ao destino.
use super::images::{executable_segment, x18_sites};
use crate::platforms::memory::{Protection, Reservation, anonymous, page_size};
use crate::platforms::thread_pointer::{self as tp, MRS, MSR, Strategy};
use crate::shared::algorithms::digest::sha256_hex;
use std::{fs::File, io, os::unix::fs::FileExt};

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
    let x18 = x18_sites(&hash);
    let sites = payload[text.clone()]
        .chunks_exact(4)
        .filter(|word| {
            let op = u32::from_le_bytes((*word).try_into().unwrap());
            matches!(op & !31, MRS | MSR) || op & 0xffe0_001f == 0xd400_0001
        })
        .count()
        + x18.len();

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
        let mut code = tp::adapt_image(&payload, text.clone(), tail, None, Strategy::PRODUCTION)?;
        let thread_sites =
            if hash == "1c793885eb53259c0777f235161ca21667cbf57f786ec0a2edd65a3cc535b3c5" {
                Some([0x81098 - offset, 0x810c4 - offset])
            } else {
                None
            };
        tp::add_svc(&payload, text, &mut code, tail, None, thread_sites)?;
        tp::patch_x18(&payload, &mut code, tail, offset, x18)?;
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
