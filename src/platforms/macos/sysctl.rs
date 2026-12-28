//! Leituras de tamanho conhecido do kernel Darwin. Um único ponto de FFI para
//! pressão de memória e identidade de boot. A interpretação pertence ao chamador.
use std::{ffi::CStr, io, sync::OnceLock};

/// Somente para valores imutáveis durante a vida do processo. Uma consulta
/// concorrente na primeira leitura pode repetir a chamada, mas publica um
/// único valor. Uma falha transitória não contamina leituras posteriores.
/// Pressão e uso de swap precisam sempre de uma amostra atual.
fn stable<T: Copy>(slot: &OnceLock<T>, read: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    if let Some(v) = slot.get() {
        return Ok(*v);
    }
    let current = read()?;
    Ok(*slot.get_or_init(|| current))
}

/// Exigir a largura exata evita confundir uma resposta truncada com zeros
/// válidos. Retornar bytes também impede instanciar um T: Copy arbitrário
/// com um padrão de bits inválido.
pub(super) fn bytes<const N: usize>(name: &CStr) -> io::Result<[u8; N]> {
    let mut output = [0u8; N];
    let mut size = N;
    // SAFETY: name termina em NUL. O kernel só recebe os N bytes exclusivos
    // da pilha e o tamanho nativo por esta chamada síncrona. Sem valor novo,
    // não há escrita no kernel nem ponteiro retido. Descartar saída em erro.
    if unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            output.as_mut_ptr().cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    if size != N {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(output)
}

/// O total físico alimenta tanto o perfil do aparelho quanto as amostras
/// de pressão. Os dois consumidores observam o mesmo Mac durante o processo.
pub(super) fn physical_bytes() -> io::Result<u64> {
    static TOTAL: OnceLock<u64> = OnceLock::new();
    stable(&TOTAL, || Ok(u64::from_ne_bytes(bytes(c"hw.memsize")?)))
}

/// Identidade local de inicialização do host. Nunca exportar ao convidado
/// ou à telemetria. Só a reserva privada compara esse valor entre processos.
#[cfg(feature = "telemetry")]
pub(crate) fn boot_session() -> io::Result<[u8; 16]> {
    static BOOT: OnceLock<[u8; 16]> = OnceLock::new();
    stable(&BOOT, || decode_boot(bytes(c"kern.bootsessionuuid")?))
}

#[cfg(feature = "telemetry")]
fn decode_boot(uuid: [u8; 37]) -> io::Result<[u8; 16]> {
    let invalid = io::ErrorKind::InvalidData;
    if uuid[36] != 0 {
        return Err(invalid.into());
    }
    let mut hex = [0; 32];
    let mut digits = hex.iter_mut();
    for (i, byte) in uuid[..36].iter().copied().enumerate() {
        match i {
            8 | 13 | 18 | 23 if byte == b'-' => (),
            8 | 13 | 18 | 23 => return Err(invalid.into()),
            _ if byte.is_ascii_hexdigit() => *digits.next().ok_or(invalid)? = byte,
            _ => return Err(invalid.into()),
        }
    }
    let parsed = u128::from_str_radix(std::str::from_utf8(&hex).map_err(|_| invalid)?, 16)
        .map_err(|_| invalid)?;
    if parsed == 0 {
        return Err(invalid.into());
    }
    Ok(parsed.to_be_bytes())
}
#[cfg(all(test, feature = "telemetry"))]
mod reconstrucao_sysctl {
    use super::*;

    #[test]
    fn host_session_is_stable_and_checked() -> io::Result<()> {
        let boot = boot_session()?;
        // No host or session identifier should appear in test logs.
        assert!(boot != [0; 16] && boot_session()? == boot);
        assert!(decode_boot(bytes(c"kern.bootsessionuuid")?)? == boot);
        assert!(bytes::<38>(c"kern.bootsessionuuid").is_err());
        assert!(bytes::<2>(c"kern.bootsessionuuid").is_err());
        assert_eq!(physical_bytes()?, u64::from_ne_bytes(bytes(c"hw.memsize")?));
        let valid = *b"12345678-90ab-CDEF-1234-567890ABCDEF\0";
        assert_eq!(
            decode_boot(valid)?,
            0x1234567890abcdef1234567890abcdef_u128.to_be_bytes()
        );
        for pos in 0..valid.len() {
            let mut malformed = valid;
            malformed[pos] = b'?';
            assert!(decode_boot(malformed).is_err());
        }
        assert!(decode_boot(*b"00000000-0000-0000-0000-000000000000\0").is_err());
        Ok(())
    }

    #[test]
    fn only_successful_constants_are_reused() -> io::Result<()> {
        let slot = OnceLock::new();
        let mut reads = 0;
        let mut sample = || {
            reads += 1;
            match reads {
                1 => Err(io::ErrorKind::Interrupted.into()),
                n => Ok(n),
            }
        };
        assert!(stable(&slot, &mut sample).is_err());
        assert_eq!(stable(&slot, &mut sample)?, 2);
        assert_eq!(stable(&slot, &mut sample)?, 2);
        assert_eq!(reads, 2);
        Ok(())
    }
}
