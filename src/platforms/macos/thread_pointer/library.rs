//! Admite janelas RX auditadas e instala seus stubs próximos ao destino.
use super::{MRS, MSR, Plan, Strategy, add_svc, sha256_hex};
use crate::platforms::memory::{Protection, Reservation, anonymous, page_size};
use std::{fs::File, io, os::unix::fs::FileExt, sync::OnceLock};

/// Um PT_LOAD executável lido do próprio ELF. Os primeiros `data` bytes são
/// páginas inteiras sem seção executável e nunca recebem execução no host.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CodeSegment {
    pub offset: usize,
    pub size: usize,
    pub data: usize,
}

/// Código nativo do pacote que o Core admitiu por digest, registrado uma vez
/// antes de qualquer código do convidado.
#[derive(Debug)]
pub(crate) struct CodeImage {
    pub digest: String,
    pub len: u64,
    pub segments: Vec<CodeSegment>,
}
static PACKAGE_CODE: OnceLock<Vec<CodeImage>> = OnceLock::new();

pub(crate) fn admit_package_code(images: Vec<CodeImage>) -> io::Result<()> {
    PACKAGE_CODE
        .set(images)
        .map_err(|_| io::Error::other("código do pacote já admitido"))
}

// O catálogo é dado imutável da integração Linux. O backend mantém
// a leitura com a publicação para preservar o caminho ligado de sinais.
fn art_image(hash: &str) -> Option<[usize; 4]> {
    let mut fields = include_str!("../../../subsystems/linux/arch/aarch64_darwin/art-images.tsv")
        .lines()
        .find_map(|line| {
            let (id, metadata) = line.split_once(' ')?;
            (id == hash).then(|| metadata.split_whitespace())
        })?;
    let mut layout = [0; 4];
    for item in &mut layout {
        *item = usize::from_str_radix(fields.next()?, 16).ok()?;
    }
    Some(layout)
}

pub(crate) fn art_relro(hash: &str) -> Option<std::ops::Range<u64>> {
    let [_, _, start, end] = art_image(hash)?;
    (end > start).then_some(start as u64..end as u64)
}

/// O SHA identifica a biblioteca inteira. Os limites são o PT_LOAD RX
/// observado em llvm-readelf, antes de arredondar para a página. Para o
/// código de pacote admitido, o PT_LOAD cuja página inicial é `offset`.
fn executable_segment(hash: &str, offset: usize) -> Option<CodeSegment> {
    let (offset, size) = match hash {
        // Native Probe de teste, um trecho de retorno constante.
        "b3e0f52e6e0280b689c4ce37b5dbe2afbbc3012306e943ccfe3e45e8e278df20" => (0x25c, 8),
        "1c793885eb53259c0777f235161ca21667cbf57f786ec0a2edd65a3cc535b3c5" => (0x44000, 0x8a160), // libc
        "4841d2c7d1959019ccbdb252a9b844bd874f7c9c53003189353b18cd69bef747" => (0x4000, 0x2c0), // libdl
        "9cc799be57e74ba89f62cc264389d88db99f14f2444ff600fb2ea3804f1747c0" => (0x14000, 0x23380), // libm
        "1207b665253e04fb609064eb273f54d779138900a63cb7f6660c66b06a51b322" => (0x4000, 0x3c90), // libnetd_client
        "794eb8fafd7be35da3725e9ec0b15189c6f4f2544f5b78afd8a647dde5b69195" => (0x84d60, 0x798c8), // libc++
        "d212fa25df59ac0bdae57d720f52d7195765bcb343a27d19fbe42cf2b9151abd" => (0x28000, 0x62f40), // libvintf
        "758318a0fda5252a92a705897214a3864fdd60089a4f6bbdfa83e209fa777da3" => (0xc000, 0x11c70), // libtinyxml2
        "b49b489d32cebfb10038af34dc83fbcfba86319aa75c0532c56362ecc63d6ef6"
        | "e39eaa11ffae72d9c49d8a450719a819238a1824a1b0e645e982010fabed19a0" => (0x33c, 0x10), // Namespace Probe
        _ => match art_image(hash) {
            Some([start, size, ..]) => (start, size),
            None => return package_segment(PACKAGE_CODE.get()?, hash, offset),
        },
    };
    Some(CodeSegment {
        offset,
        size,
        data: 0,
    })
}

fn package_segment(images: &[CodeImage], hash: &str, offset: usize) -> Option<CodeSegment> {
    let page = page_size();
    let image = images.iter().find(|image| image.digest == hash)?;
    image
        .segments
        .iter()
        .find(|segment| segment.offset / page * page == offset)
        .copied()
}

// Largest image of the fixed inventory. Package code is bounded by the
// exact length of each admitted file instead.
const INVENTORY_LIMIT: u64 = 16 * 1024 * 1024;

fn within_profile(len: u64, images: Option<&Vec<CodeImage>>) -> bool {
    len <= INVENTORY_LIMIT || images.is_some_and(|images| images.iter().any(|i| i.len == len))
}

/// Um PT_LOAD RX já lido, identificado e conferido, ainda não instalado.
/// `payload` cobre as páginas pedidas, com zeros depois do fim do arquivo.
pub(crate) struct FixedCode {
    payload: Vec<u8>,
    hash: String,
    data: usize,
    text: std::ops::Range<usize>,
}

/// Lê e confere a janela RX sem tocar o espaço de endereços. Código de
/// pacote com SVC de imediato não Linux é recusado com PermissionDenied,
/// que o convidado vê como a recusa de execução do mmap.
pub(crate) fn inspect_fixed_code(file: &File, offset: usize, len: usize) -> io::Result<FixedCode> {
    let size = file.metadata()?.len();
    if !within_profile(size, PACKAGE_CODE.get()) {
        return Err(io::Error::other("arquivo executável acima do perfil"));
    }
    let mut bytes = vec![0; usize::try_from(size).map_err(io::Error::other)?];
    file.read_exact_at(&mut bytes, 0)?;
    let hash = sha256_hex(&bytes);
    let segment = match executable_segment(&hash, offset) {
        Some(segment) => segment,
        None if package_non_executable_image(&hash) => {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "biblioteca nativa de 4 KiB recusada no mmap RX sob W^X de 16 KiB",
            ));
        }
        None => return Err(io::Error::other("ELF fora do inventário executável")),
    };
    let package = package_image(&hash);
    fixed_code(&bytes, hash, segment, package, offset, len)
}

/// Verified package `.so` admitted by SHA-256 whose 4 KiB layout has zero
/// admitted 16 KiB RX segments (ADR 109 / AET-061). Returning PermissionDenied
/// turns `mmap(PROT_EXEC)` into `-EACCES` so Bionic `dlopen` fails cleanly
/// instead of terminating the whole process.
fn package_non_executable_image(hash: &str) -> bool {
    art_image(hash).is_none()
        && PACKAGE_CODE.get().is_some_and(|images| {
            images
                .iter()
                .any(|image| image.digest == hash && image.segments.is_empty())
        })
}

fn fixed_code(
    bytes: &[u8],
    hash: String,
    segment: CodeSegment,
    package: bool,
    offset: usize,
    len: usize,
) -> io::Result<FixedCode> {
    let page = page_size();
    let CodeSegment {
        offset: start,
        size,
        data,
    } = segment;
    let end = start + size;
    if start / page * page != offset || Some(end.next_multiple_of(page)) != offset.checked_add(len)
    {
        return Err(io::Error::other("faixa RX diverge de PT_LOAD auditado"));
    }
    // Pages before the first executable section stay out of the code window.
    let code = start + data;
    if end > bytes.len() || data != 0 && (code % page != 0 || code >= end) {
        return Err(io::Error::other("faixa RX diverge de PT_LOAD auditado"));
    }
    if package && foreign_system_call(&bytes[code..end]) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "código do pacote com SVC fora do Linux",
        ));
    }
    let mut payload = vec![0; len];
    let source = &bytes[offset..bytes.len().min(offset + len)];
    payload[..source.len()].copy_from_slice(source);
    Ok(FixedCode {
        payload,
        hash,
        data: if data == 0 { 0 } else { code - offset },
        text: code - offset..end - offset,
    })
}

fn package_image(hash: &str) -> bool {
    art_image(hash).is_none()
        && PACKAGE_CODE
            .get()
            .is_some_and(|images| images.iter().any(|image| image.digest == hash))
}

// Any SVC whose immediate is not the Linux #0, such as Darwin's #0x80.
fn foreign_system_call(text: &[u8]) -> bool {
    text.chunks_exact(4).any(|word| {
        let op = u32::from_le_bytes(word.try_into().unwrap());
        op & 0xffe0_001f == 0xd400_0001 && op != 0xd400_0001
    })
}

/// # Safety
/// O intervalo de destino pertence integralmente ao espaço Linux e ainda
/// está sob o controle exclusivo da carga. O chamador retém a reserva de
/// stubs pelo tempo de vida de todas as páginas de código correspondentes.
pub(crate) unsafe fn publish_fixed_code(
    inspected: FixedCode,
    address: usize,
    offset: usize,
    len: usize,
) -> io::Result<Option<Reservation>> {
    let FixedCode {
        mut payload,
        hash,
        data,
        text,
    } = inspected;
    if payload.len() != len {
        return Err(io::Error::other("faixa RX diverge da inspeção"));
    }
    let page = page_size();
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
        // Darwin can skip a large occupied region above the image. A second
        // non-fixed hint searches the negative half of the AArch64 B range.
        // Both candidates are private reservations. Never displace a mapping.
        const REACH: usize = 1 << 27;
        if aux.base() < hint || aux.base().saturating_sub(address).saturating_add(capacity) > REACH
        {
            let before = hint.saturating_sub(REACH - page);
            if let Ok(lower) = Reservation::with_hint(capacity, before)
                && lower.base() >= before
                && lower
                    .base()
                    .checked_add(capacity)
                    .is_some_and(|end| end <= address)
            {
                aux = lower;
            }
        }
        let origin = address.min(aux.base());
        let tail = aux.base() - origin;
        let mut code = super::adaptation::encode_at(
            &payload,
            text.clone(),
            address - origin,
            tail,
            None,
            &Plan::resolve(Strategy::PRODUCTION)?,
        )?;
        let thread_sites =
            if hash == "1c793885eb53259c0777f235161ca21667cbf57f786ec0a2edd65a3cc535b3c5" {
                Some([0x81098 - offset, 0x810c4 - offset])
            } else {
                None
            };
        add_svc(&payload, text, &mut code, tail, None, thread_sites)?;
        super::x18::patch(&payload, &mut code, tail, offset, x18)?;
        aux.load(0..capacity, 0, &code.stubs, Protection::ReadExecute)?;
        payload = code.file;
        Some(aux)
    };
    let code = len - data;
    let mut image = Reservation::new(code)?;
    image.load(0..code, 0, &payload[data..], Protection::ReadExecute)?;
    if data != 0 {
        // SAFETY: the caller owns the whole target. These pages are private,
        // written once here and read-only before the guest can reach them.
        // They never hold execute permission.
        unsafe {
            anonymous::map(Some(address), data, Protection::ReadWrite)?;
            std::ptr::copy_nonoverlapping(payload.as_ptr(), address as *mut u8, data);
            anonymous::protect(address, data, Protection::Read)?;
        }
    }
    // SAFETY: o chamador confirmou posse do destino; a origem é imutável e RX.
    unsafe { anonymous::install_rx(&image, address + data)? };
    Ok(aux)
}

fn x18_sites(hash: &str) -> &'static [(usize, u32)] {
    match hash {
        "1c793885eb53259c0777f235161ca21667cbf57f786ec0a2edd65a3cc535b3c5" => super::x18::LIBC_X18,
        "a5012fc665ac8aaa42ddc0466be721bc1275370914e7d4b4c003dcb34bb03c0e" => {
            &[(0x810fd4, 0xa9094c12)]
        }
        "ed263281cf9b0aad51e6d974aa15bfc2cbb9fce08e9e87d2def02a5e21b55a69" => {
            &[(0x7f2684, 0xa9094c12)]
        }
        // Mesmo sítio com o 0004: o construtor do LOS cresceu e deslocou o texto em 0x100.
        "77b129f6262e42d0ff567f81fd32cb1bb9ce8971058d8a15f3bfbb6e27ed83ba" => {
            &[(0x7f2784, 0xa9094c12)]
        }
        "9117a6d788900dba55f5ad5a87c16da0a11da58e27d20522f7dce248c3c62099"
        | "c048d3970cf411bd1fb53b3f8032711f766689400052b581e32e841766ad749a" => {
            &[(0x5fcac, 0xa9094c12)]
        }
        "bd235d14db5c78cb930424143b5693117ec349ea1832a28a6a646e66a22c68eb" => {
            &[(0x85dc, 0xa9094d12)]
        }
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_non_linux_svc_immediate_is_foreign() {
        let words = |ops: &[u32]| {
            ops.iter()
                .flat_map(|op| op.to_le_bytes())
                .collect::<Vec<_>>()
        };
        assert!(!foreign_system_call(&words(&[0xd503_201f, 0xd400_0001])));
        assert!(foreign_system_call(&words(&[0xd400_1001]))); // svc #0x80
        assert!(foreign_system_call(&words(&[0xd503_201f, 0xd41f_ffe1]))); // svc #0xffff
        assert!(!foreign_system_call(&words(&[0xd400_0002, 0xd400_0003]))); // hvc, smc
    }

    // A data page shaped like `svc #0x80` and like a TLS read, then code.
    fn merged() -> (Vec<u8>, CodeSegment) {
        let page = page_size();
        let mut bytes = vec![0; 2 * page];
        bytes[8..12].copy_from_slice(&0xd400_1001u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&MRS.to_le_bytes());
        bytes[page..page + 4].copy_from_slice(&0xd65f_03c0u32.to_le_bytes()); // ret
        let segment = CodeSegment {
            offset: 0,
            size: page + 4,
            data: page,
        };
        (bytes, segment)
    }

    fn inspect(bytes: &[u8], segment: CodeSegment) -> io::Result<FixedCode> {
        fixed_code(bytes, String::new(), segment, true, 0, 2 * page_size())
    }

    #[test]
    fn data_sharing_the_code_segment_is_readable_and_never_executable() -> io::Result<()> {
        let page = page_size();
        let (bytes, segment) = merged();
        // Taken as code, the same bytes are refused.
        let whole = CodeSegment { data: 0, ..segment };
        assert_eq!(
            inspect(&bytes, whole).err().map(|e| e.kind()),
            Some(io::ErrorKind::PermissionDenied)
        );
        let target = Reservation::new(2 * page)?;
        // SAFETY: the reservation owns both pages and outlives their use.
        let aux =
            unsafe { publish_fixed_code(inspect(&bytes, segment)?, target.base(), 0, 2 * page)? };
        assert!(aux.is_none(), "no site of the data page is rewritten");
        let regions = target.regions()?;
        assert_eq!(regions.len(), 2);
        assert_eq!(regions[0].range, 0..page);
        let [data, code] = [0, 1].map(|i| regions[i].effective_protection());
        assert!(data.read && !data.write && !data.execute);
        assert!(code.read && !code.write && code.execute);
        // SAFETY: the data page was just published readable.
        let copy = unsafe { std::slice::from_raw_parts(target.base() as *const u8, page) };
        assert_eq!(copy, &bytes[..page]);
        Ok(())
    }

    #[test]
    fn a_foreign_call_in_the_code_window_is_still_refused() {
        let page = page_size();
        let (mut bytes, segment) = merged();
        bytes[page..page + 4].copy_from_slice(&0xd400_1001u32.to_le_bytes());
        assert_eq!(
            inspect(&bytes, segment).err().map(|e| e.kind()),
            Some(io::ErrorKind::PermissionDenied)
        );
        // A data prefix that is not whole pages, or covers all of it, is not one.
        for data in [4, 2 * page] {
            assert!(inspect(&bytes, CodeSegment { data, ..segment }).is_err());
        }
    }

    #[test]
    fn only_the_length_of_an_admitted_file_may_pass_the_inventory_limit() {
        let images = vec![CodeImage {
            digest: String::new(),
            len: INVENTORY_LIMIT + 9,
            segments: Vec::new(),
        }];
        assert!(within_profile(INVENTORY_LIMIT, None));
        assert!(!within_profile(INVENTORY_LIMIT + 9, None));
        assert!(within_profile(INVENTORY_LIMIT + 9, Some(&images)));
        assert!(!within_profile(INVENTORY_LIMIT + 8, Some(&images)));
    }
}
