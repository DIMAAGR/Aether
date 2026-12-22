//! Processes of one session, by the identity the kernel gives to each of them.
//!
//! A process joins when its channel to the authority opens and leaves when the
//! channel ends, which for a supervised worker is when it dies.
use super::FixturePrincipal;
use crate::platforms::{fd_events, process_identity::ProcessIdentity};
use std::{
    collections::BTreeMap,
    fs::File,
    io,
    os::fd::OwnedFd,
    sync::{Arc, Mutex, MutexGuard},
};

#[derive(Clone)]
pub(super) struct Member {
    pub(super) identity: ProcessIdentity,
    pub(super) principal: FixturePrincipal,
    /// Reads as closed once the process leaves the session.
    pub(super) ended: Arc<File>,
}

#[derive(Default)]
pub(super) struct Members(Mutex<BTreeMap<u32, Member>>);

/// Keeps one process in the session.
pub(super) struct Membership<'a> {
    members: &'a Members,
    identity: ProcessIdentity,
    _alive: OwnedFd,
}

impl Members {
    fn lock(&self) -> MutexGuard<'_, BTreeMap<u32, Member>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn join(
        &self,
        identity: ProcessIdentity,
        principal: FixturePrincipal,
    ) -> io::Result<Membership<'_>> {
        let [ended, alive] = fd_events::pipe(true)?;
        self.lock().insert(
            identity.pid(),
            Member {
                identity,
                principal,
                ended: Arc::new(File::from(ended)),
            },
        );
        Ok(Membership {
            members: self,
            identity,
            _alive: alive,
        })
    }

    /// A process that is in the session now. PID 0 and negative numbers, which
    /// Linux calls give another meaning, never name one.
    pub(super) fn find(&self, pid: i32) -> Option<Member> {
        let pid = u32::try_from(pid).ok()?;
        self.lock().get(&pid).cloned()
    }
}

impl Drop for Membership<'_> {
    fn drop(&mut self) {
        let mut members = self.members.lock();
        // Darwin may already have given the PID to a newer member.
        if members
            .get(&self.identity.pid())
            .is_some_and(|member| member.identity == self.identity)
        {
            members.remove(&self.identity.pid());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, os::fd::AsFd, os::unix::net::UnixStream};

    fn identity(version: u32) -> ProcessIdentity {
        let (owner, mut peer) = UnixStream::pair().unwrap();
        peer.write_all(b"x").unwrap();
        let mut bytes = ProcessIdentity::of_peer(owner.as_fd()).unwrap().to_bytes();
        bytes[28..].copy_from_slice(&version.to_ne_bytes());
        ProcessIdentity::from_bytes(bytes)
    }

    #[test]
    fn leaving_the_session_ends_the_watch() {
        let members = Members::default();
        let pid = std::process::id() as i32;
        assert!(members.find(pid).is_none());
        let membership = members.join(identity(1), FixturePrincipal::Shell).unwrap();
        let member = members.find(pid).unwrap();
        let pending = fd_events::read_marker(member.ended.as_fd()).unwrap_err();
        assert_eq!(pending.kind(), io::ErrorKind::WouldBlock);
        drop(membership);
        crate::shared::testing::eventually(|| {
            match fd_events::read_marker(member.ended.as_fd()).map_err(|e| e.kind()) {
                Err(io::ErrorKind::UnexpectedEof) => true,
                Err(io::ErrorKind::WouldBlock) => false,
                other => panic!("{other:?}"),
            }
        });
        for pid in [pid, 0, -1, i32::MIN] {
            assert!(members.find(pid).is_none());
        }
    }

    #[test]
    fn a_reused_pid_belongs_to_the_newer_process() {
        let members = Members::default();
        let pid = std::process::id() as i32;
        let old = members.join(identity(1), FixturePrincipal::Shell).unwrap();
        let new = members
            .join(identity(2), FixturePrincipal::SystemServer)
            .unwrap();
        drop(old);
        assert_eq!(members.find(pid).unwrap().identity, identity(2));
        drop(new);
        assert!(members.find(pid).is_none());
    }
}
