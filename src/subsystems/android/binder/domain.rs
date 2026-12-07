//! Posse do nó de contexto na prova de um único worker Binder.

use super::policy::{FixturePrincipal, Policy};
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

/// Dados de uma sessão experimental. A identidade é admitida junto com o canal.
pub(crate) struct Domain {
    principal: FixturePrincipal,
    policy: Mutex<Policy>,
    context: Mutex<Context>,
}

impl Domain {
    pub(crate) fn new(channel: UnixStream, principal: FixturePrincipal) -> std::io::Result<Self> {
        Ok(Self {
            principal,
            policy: Mutex::new(Policy::new(channel)?),
            context: Mutex::new(Context {
                last_uid: None,
                node: Weak::new(),
            }),
        })
    }

    pub(crate) fn require_manager_policy(&self) -> std::io::Result<()> {
        use std::io::ErrorKind;
        let mut policy = self.policy.lock().map_err(|_| ErrorKind::Other)?;
        if policy.context_manager(self.principal)? {
            Ok(())
        } else {
            Err(ErrorKind::PermissionDenied.into())
        }
    }

    pub(crate) fn security_context(&self) -> &'static str {
        self.principal.context()
    }

    pub(crate) fn uid(&self) -> u32 {
        self.principal.uid()
    }

    pub(crate) fn compute_access(&self, request: &[u8]) -> std::io::Result<Vec<u8>> {
        use std::io::ErrorKind;
        let request = std::str::from_utf8(request).map_err(|_| ErrorKind::InvalidInput)?;
        let mut tokens = request.split_ascii_whitespace();
        let source = tokens.next().ok_or(ErrorKind::InvalidInput)?;
        if source != self.security_context() {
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

    pub(crate) fn install_context(
        &self,
        node: ContextNode,
    ) -> Result<Arc<ContextNode>, ContextError> {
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
            .context_manager(self.principal)
            .map_err(|_| ContextError::PolicyUnavailable)?;
        if !allowed {
            return Err(ContextError::Denied);
        }
        let uid = self.principal.uid();
        if context.last_uid.is_some_and(|previous| previous != uid) {
            return Err(ContextError::DifferentUid);
        }
        let node = Arc::new(node);
        context.last_uid = Some(uid);
        context.node = Arc::downgrade(&node);
        Ok(node)
    }
}
