use crate::platforms::thread_pointer::{self as tp, Adapted, Strategy};
use crate::shared::algorithms::digest::sha256_hex;
use std::{io, ops::Range};

pub(super) const LINKER: &str = "3f3047ad0ce58675d3a106b1a5d67840e71f4c1a193f7062ec40ea740f349790";
const LINKER_SITES: &str = "cb086e7ba6ae6070343fbbe01d56644fef2c5a656539b0e54a53fa8cd2eab2ad";
pub(crate) const DALVIKVM: &str =
    "25d6cfdb0c6fd92d3076df03ec969bebeade7e6e59519501e937c8590a543d47";
/// Adapta o artefato com a estratégia de produção.
pub(crate) fn prepare(file: &[u8], tail: usize) -> io::Result<Adapted> {
    prepare_with(Strategy::PRODUCTION, file, tail)
}

pub(crate) fn prepare_with(strategy: Strategy, file: &[u8], tail: usize) -> io::Result<Adapted> {
    adapt(&sha256_hex(file), strategy, file, tail)
}

// Uma única identificação SHA-256 por imagem decide o perfil admitido.
pub(super) fn adapt(
    identity: &str,
    strategy: Strategy,
    file: &[u8],
    tail: usize,
) -> io::Result<Adapted> {
    let (text, expected_sites): (Range<usize>, Option<&str>) = match identity {
        LINKER => (0x4c000..0x15f908, Some(LINKER_SITES)),
        DALVIKVM => (0x4000..0x4ee0, None),
        tp::WINDOW | tp::HOT => (0..file.len(), None), // Assembly próprio, só instruções.
        _ => return Err(io::Error::other("imagem fora do inventário TLS")),
    };
    tp::adapt_image(file, text, tail, expected_sites, strategy)
}

fn art_image(hash: &str) -> Option<[usize; 4]> {
    let mut fields = include_str!("art-images.tsv").lines().find_map(|line| {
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
/// observado em llvm-readelf, antes de arredondar para a página.
pub(super) fn executable_segment(hash: &str) -> Option<(usize, usize)> {
    Some(match hash {
        // Native Probe de teste, um trecho de retorno constante.
        "b3e0f52e6e0280b689c4ce37b5dbe2afbbc3012306e943ccfe3e45e8e278df20" => (0x25c, 8),
        "1c793885eb53259c0777f235161ca21667cbf57f786ec0a2edd65a3cc535b3c5" => (0x44000, 0x8a160), // libc
        "4841d2c7d1959019ccbdb252a9b844bd874f7c9c53003189353b18cd69bef747" => (0x4000, 0x2c0), // libdl
        "9cc799be57e74ba89f62cc264389d88db99f14f2444ff600fb2ea3804f1747c0" => (0x14000, 0x23380), // libm
        "1207b665253e04fb609064eb273f54d779138900a63cb7f6660c66b06a51b322" => (0x4000, 0x3c90), // libnetd_client
        "794eb8fafd7be35da3725e9ec0b15189c6f4f2544f5b78afd8a647dde5b69195" => (0x84d60, 0x798c8), // libc++
        "b49b489d32cebfb10038af34dc83fbcfba86319aa75c0532c56362ecc63d6ef6"
        | "e39eaa11ffae72d9c49d8a450719a819238a1824a1b0e645e982010fabed19a0" => (0x33c, 0x10), // Namespace Probe
        _ => {
            let [offset, size, ..] = art_image(hash)?;
            (offset, size)
        }
    })
}

pub(super) const LINKER_X18: &[(usize, u32)] = &[(0x9fe54, 0xaa1303f2), (0xf0bb4, 0xa9094c12)];
pub(super) const LIBC_X18: &[(usize, u32)] = &[
    (0x6b970, 0xaa1303f2),
    (0x8113c, 0x92403643),
    (0x81444, 0x9272c652),
    (0x81448, 0xaa120072),
    (0xcaf08, 0xa9494c12),
    (0xcafa0, 0xa9094c12),
];
pub(super) fn x18_sites(hash: &str) -> &'static [(usize, u32)] {
    match hash {
        "1c793885eb53259c0777f235161ca21667cbf57f786ec0a2edd65a3cc535b3c5" => LIBC_X18,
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
    use super::tp;
    #[test]
    fn refuses_unknown_images_and_unreachable_stubs() {
        assert!(super::prepare(&tp::MRS.to_le_bytes(), 16384).is_err());
        assert!(tp::branch(0, 1 << 27).is_err());
        assert!(tp::branch(0, 3).is_err());
    }
}
