//! Posse do nó de contexto na prova de um único worker Binder.

use super::{
    context_transport::RemoteContext,
    policy::{FixturePrincipal, Policy},
};
use std::{
    os::unix::net::UnixStream,
    sync::{Arc, Mutex, Weak},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ContextNode {
    pub binder: u64,
    pub cookie: u64,
    pub flags: u32,
}

pub(crate) enum ContextError {
    Busy,
    Denied,
    DifferentUid,
    PolicyUnavailable,
}

struct Context {
    last_uid: Option<u32>,
    node: Weak<ContextNode>,
}

enum ContextOwner {
    Local(Authority),
    Remote(Arc<RemoteContext>),
}

pub(crate) enum Lease {
    Local { _node: Arc<ContextNode> },
    Remote { _connection: RemoteLease },
}

pub(crate) struct RemoteLease(Arc<RemoteContext>);

impl Drop for RemoteLease {
    fn drop(&mut self) {
        self.0.release();
    }
}

/// Autoridade compartilhada do domínio experimental, fora dos workers.
pub(super) struct Authority {
    policy: Mutex<Policy>,
    context: Mutex<Context>,
}

impl Authority {
    pub(super) fn new(channel: UnixStream) -> std::io::Result<Self> {
        Ok(Self {
            policy: Mutex::new(Policy::new(channel)?),
            context: Mutex::new(Context {
                last_uid: None,
                node: Weak::new(),
            }),
        })
    }
}

/// Dados do processo admitido. O papel vem do compositor, nunca do convidado.
pub(crate) struct Domain {
    principal: FixturePrincipal,
    owner: ContextOwner,
}

impl Domain {
    pub(crate) fn new(channel: UnixStream, principal: FixturePrincipal) -> std::io::Result<Self> {
        Ok(Self {
            principal,
            owner: ContextOwner::Local(Authority::new(channel)?),
        })
    }

    pub(crate) fn remote(
        channel: UnixStream,
        principal: FixturePrincipal,
    ) -> std::io::Result<Self> {
        Ok(Self {
            principal,
            owner: ContextOwner::Remote(Arc::new(RemoteContext::new(channel)?)),
        })
    }

    pub(crate) fn require_manager_policy(&self) -> std::io::Result<()> {
        match &self.owner {
            ContextOwner::Local(local) => local.require_manager_policy(self.principal),
            ContextOwner::Remote(remote) => remote.require_manager_policy(),
        }
    }

    pub(crate) fn security_context(&self) -> &'static str {
        self.principal.context()
    }

    pub(crate) fn uid(&self) -> u32 {
        self.principal.uid()
    }

    pub(crate) fn compute_access(&self, request: &[u8]) -> std::io::Result<Vec<u8>> {
        match &self.owner {
            ContextOwner::Local(local) => local.compute_access(request, self.principal),
            ContextOwner::Remote(remote) => remote.compute_access(request),
        }
    }

    pub(crate) fn install_context(&self, node: ContextNode) -> Result<Lease, ContextError> {
        match &self.owner {
            ContextOwner::Local(authority) => authority.install_context(node, self.principal),
            ContextOwner::Remote(remote) => {
                remote.install(node)?;
                Ok(Lease::Remote {
                    _connection: RemoteLease(Arc::clone(remote)),
                })
            }
        }
    }
}

impl Authority {
    pub(super) fn require_manager_policy(
        &self,
        principal: FixturePrincipal,
    ) -> std::io::Result<()> {
        use std::io::ErrorKind;
        let mut policy = self.policy.lock().map_err(|_| ErrorKind::Other)?;
        if policy.context_manager(principal)? {
            Ok(())
        } else {
            Err(ErrorKind::PermissionDenied.into())
        }
    }

    pub(super) fn compute_access(
        &self,
        request: &[u8],
        principal: FixturePrincipal,
    ) -> std::io::Result<Vec<u8>> {
        use std::io::ErrorKind;
        let request = std::str::from_utf8(request).map_err(|_| ErrorKind::InvalidInput)?;
        let mut tokens = request.split_ascii_whitespace();
        let source = tokens.next().ok_or(ErrorKind::InvalidInput)?;
        if source != principal.context() {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let target = tokens.next().ok_or(ErrorKind::InvalidInput)?;
        let class = tokens
            .next()
            .and_then(|c| c.parse::<u16>().ok())
            .ok_or(ErrorKind::InvalidInput)?;
        let requested = tokens
            .next()
            .and_then(|a| u32::from_str_radix(a, 16).ok())
            .ok_or(ErrorKind::InvalidInput)?;
        if tokens.next().is_some()
            || !target
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_:-,.".contains(&b))
        {
            return Err(ErrorKind::InvalidInput.into());
        }
        let query = format!("av {source} {target} {class} {requested:x}");
        let [allowed, decided, auditallow, auditdeny, seqno, flags] = self
            .policy
            .lock()
            .map_err(|_| ErrorKind::Other)?
            .access_vector(&query)?
            .ok_or(ErrorKind::InvalidInput)?;
        Ok(
            format!("{allowed:x} {decided:x} {auditallow:x} {auditdeny:x} {seqno} {flags:x}")
                .into_bytes(),
        )
    }

    pub(super) fn install_context(
        &self,
        node: ContextNode,
        principal: FixturePrincipal,
    ) -> Result<Lease, ContextError> {
        let mut context = self
            .context
            .lock()
            .map_err(|_| ContextError::PolicyUnavailable)?;
        if context.node.strong_count() != 0 {
            return Err(ContextError::Busy);
        }
        let allowed = self
            .policy
            .lock()
            .map_err(|_| ContextError::PolicyUnavailable)?
            .context_manager(principal)
            .map_err(|_| ContextError::PolicyUnavailable)?;
        if !allowed {
            return Err(ContextError::Denied);
        }
        let uid = principal.uid();
        if context.last_uid.is_some_and(|previous| previous != uid) {
            return Err(ContextError::DifferentUid);
        }
        let node = Arc::new(node);
        context.last_uid = Some(uid);
        context.node = Arc::downgrade(&node);
        Ok(Lease::Local { _node: node })
    }
}
