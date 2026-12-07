//! Disponibilidade de famílias de socket no perfil de execução convidado.

use super::Pending;
use crate::subsystems::linux::errno::EBADF;

const AF_UNIX: u64 = 1;
const SOCK_DGRAM: u64 = 2;
const SOCK_NONBLOCK: u64 = 0o4000;
const SOCK_CLOEXEC: u64 = 0o2000000;
const EAFNOSUPPORT: i64 = 97;

pub(super) fn create(args: [u64; 6]) -> Result<i64, Pending> {
    let [family, kind, protocol, ..] = args;
    if family == AF_UNIX && kind == (SOCK_DGRAM | SOCK_CLOEXEC | SOCK_NONBLOCK) && protocol == 0 {
        // O perfil não fornece sockets datagrama Unix. A tentativa de log do
        // Bionic pode continuar pelo fallback sem reservar um descritor.
        return Ok(-EAFNOSUPPORT);
    }
    Err(Pending(
        "família, tipo ou protocolo de socket fora do perfil",
    ))
}

pub(super) fn get_option(args: [u64; 6]) -> Result<i64, Pending> {
    const SOL_SOCKET: u64 = 1;
    const SO_DOMAIN: u64 = 39;
    let [fd, level, option, ..] = args;
    if (level, option) != (SOL_SOCKET, SO_DOMAIN) {
        return Err(Pending("getsockopt: opção fora do perfil"));
    }
    let files = super::FILES.lock().unwrap_or_else(|e| e.into_inner());
    // A inspeção só alcança os descritores virtuais de arquivo deste perfil.
    Ok(if files.readable(fd as i32) {
        -88
    } else {
        -EBADF
    }) // ENOTSOCK ou EBADF.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_unavailable_datagram_family() {
        let request = [
            AF_UNIX,
            SOCK_DGRAM | SOCK_CLOEXEC | SOCK_NONBLOCK,
            0,
            0,
            0,
            0,
        ];
        assert_eq!(create(request), Ok(-EAFNOSUPPORT));
        let mut other = request;
        other[0] = 2;
        assert!(create(other).is_err());
    }
}
