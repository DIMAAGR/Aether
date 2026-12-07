//! Transporte privado da posse do contexto Binder entre workers supervisionados.

use super::{
    ContextError, ContextNode, FixturePrincipal,
    domain::{Authority, Lease},
};
use std::{
    io::{self, Read, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    sync::Mutex,
    time::Duration,
};

const INSTALL: u8 = 1;
const RELEASE: u8 = 2;
const REQUIRE_MANAGER_POLICY: u8 = 3;
const COMPUTE_ACCESS: u8 = 4;
const MAX_ACCESS_SIZE: usize = 768;

pub(super) struct RemoteContext {
    channel: Mutex<UnixStream>,
}

impl RemoteContext {
    pub(super) fn new(channel: UnixStream) -> io::Result<Self> {
        channel.peer_addr()?;
        channel.set_nonblocking(false)?;
        let timeout = Some(Duration::from_secs(3));
        channel.set_read_timeout(timeout)?;
        channel.set_write_timeout(timeout)?;
        Ok(Self {
            channel: Mutex::new(channel),
        })
    }

    pub(super) fn install(&self, node: ContextNode) -> Result<(), ContextError> {
        let mut message = [0; 21];
        message[0] = INSTALL;
        message[1..5].copy_from_slice(&node.flags.to_le_bytes());
        message[5..13].copy_from_slice(&node.binder.to_le_bytes());
        message[13..].copy_from_slice(&node.cookie.to_le_bytes());
        self.request(&message)
    }

    pub(super) fn release(&self) {
        let _ = self.request(&[RELEASE]);
    }

    pub(super) fn require_manager_policy(&self) -> io::Result<()> {
        self.exchange(&[REQUIRE_MANAGER_POLICY], |_, code| match code {
            0 => Ok(()),
            2 => Err(io::ErrorKind::PermissionDenied.into()),
            _ => Err(io::ErrorKind::Other.into()),
        })
    }

    pub(super) fn compute_access(&self, request: &[u8]) -> io::Result<Vec<u8>> {
        if request.len() > MAX_ACCESS_SIZE {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut frame = Vec::with_capacity(3 + request.len());
        frame.push(COMPUTE_ACCESS);
        frame.extend_from_slice(&(request.len() as u16).to_le_bytes());
        frame.extend_from_slice(request);
        self.exchange(&frame, |channel, code| match code {
            0 => read_access_frame(channel),
            2 => Err(io::ErrorKind::PermissionDenied.into()),
            5 => Err(io::ErrorKind::InvalidInput.into()),
            _ => Err(io::ErrorKind::Other.into()),
        })
    }

    fn request(&self, request: &[u8]) -> Result<(), ContextError> {
        match self.exchange(request, |_, code| Ok(code)) {
            Ok(0) => Ok(()),
            Ok(1) => Err(ContextError::Busy),
            Ok(2) => Err(ContextError::Denied),
            Ok(3) => Err(ContextError::DifferentUid),
            _ => Err(ContextError::PolicyUnavailable),
        }
    }

    fn exchange<T>(
        &self,
        request: &[u8],
        read_response: impl FnOnce(&mut UnixStream, u8) -> io::Result<T>,
    ) -> io::Result<T> {
        let mut channel = self.channel.lock().map_err(|_| io::ErrorKind::Other)?;
        let mut result = [0];
        if let Err(error) = channel
            .write_all(request)
            .and_then(|()| channel.read_exact(&mut result))
        {
            // Revokes any lease on the broker side if delivery is ambiguous.
            let _ = channel.shutdown(Shutdown::Both);
            return Err(error);
        }
        let response = read_response(&mut channel, result[0]);
        if response.as_ref().is_err_and(|error| {
            !matches!(
                error.kind(),
                io::ErrorKind::InvalidInput
                    | io::ErrorKind::PermissionDenied
                    | io::ErrorKind::Other
            )
        }) {
            let _ = channel.shutdown(Shutdown::Both);
        }
        response
    }
}

fn read_access_frame(channel: &mut UnixStream) -> io::Result<Vec<u8>> {
    let mut packed = [0; 2];
    channel.read_exact(&mut packed)?;
    let len = usize::from(u16::from_le_bytes(packed));
    if len > MAX_ACCESS_SIZE {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; len];
    channel.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn policy_error(error: io::Error) -> u8 {
    match error.kind() {
        io::ErrorKind::PermissionDenied => 2,
        io::ErrorKind::InvalidInput => 5,
        _ => 4,
    }
}

pub(crate) fn supervise(
    policy: UnixStream,
    participants: Vec<(UnixStream, FixturePrincipal)>,
) -> io::Result<()> {
    let authority = Authority::new(policy)?;
    std::thread::scope(|scope| {
        let workers: Vec<_> = participants
            .into_iter()
            .map(|(channel, identity)| {
                let authority = &authority;
                scope.spawn(move || serve(authority, channel, identity))
            })
            .collect();
        for worker in workers {
            worker
                .join()
                .map_err(|_| io::Error::other("worker Binder interrompido"))??;
        }
        Ok(())
    })
}

fn serve(
    authority: &Authority,
    mut channel: UnixStream,
    identity: FixturePrincipal,
) -> io::Result<()> {
    let mut lease: Option<Lease> = None;
    let mut opcode = [0];
    while let Ok(()) = channel.read_exact(&mut opcode) {
        let code = match opcode[0] {
            INSTALL => {
                let mut data = [0; 20];
                channel.read_exact(&mut data)?;
                let node = ContextNode {
                    flags: u32::from_le_bytes(data[..4].try_into().expect("flags do nó")),
                    binder: u64::from_le_bytes(data[4..12].try_into().expect("endereço do nó")),
                    cookie: u64::from_le_bytes(data[12..].try_into().expect("cookie do nó")),
                };
                match authority.install_context(node, identity) {
                    Ok(owned) => {
                        lease = Some(owned);
                        0
                    }
                    Err(ContextError::Busy) => 1,
                    Err(ContextError::Denied) => 2,
                    Err(ContextError::DifferentUid) => 3,
                    Err(ContextError::PolicyUnavailable) => 4,
                }
            }
            RELEASE => {
                lease.take();
                0
            }
            REQUIRE_MANAGER_POLICY => authority
                .require_manager_policy(identity)
                .map_or_else(policy_error, |()| 0),
            COMPUTE_ACCESS => {
                let request = read_access_frame(&mut channel)?;
                match authority.compute_access(&request, identity) {
                    Ok(result) => {
                        let mut frame = Vec::with_capacity(3 + result.len());
                        frame.push(0);
                        frame.extend_from_slice(&(result.len() as u16).to_le_bytes());
                        frame.extend_from_slice(&result);
                        channel.write_all(&frame)?;
                        continue;
                    }
                    Err(error) => policy_error(error),
                }
            }
            _ => return Err(io::ErrorKind::InvalidData.into()),
        };
        if channel.write_all(&[code]).is_err() {
            break;
        }
    }
    // EOF or a broken reply drops the lease even when the worker died abruptly.
    if lease.take().is_some() {
        eprintln!("binder context authority: owner disconnected");
    }
    Ok(())
}
