//! Installation and first-unlock stabilization share the same volume lease.
//! Only Prepare can be retried. Each snapshot rechecks the owner and user.
use super::user_settings::{secure_after_recheck, user_directory};
use super::{LaunchLogs, Phase, identity, session, verify_owner, volume};
use std::{fs::File, io, path::Path};

pub(super) fn settings_snapshot(
    store: &Path,
    volume: &File,
    owner: &[u8; 16],
    user: &File,
) -> io::Result<Vec<u8>> {
    verify_owner(store, volume, owner)?;
    secure_after_recheck(user, volume)
}

pub(super) fn provision(
    workspace: &Path,
    store: &Path,
    client: &Path,
    digest: &str,
    logging: LaunchLogs,
    lease: Option<&volume::Lease>,
) -> io::Result<bool> {
    if !session(
        workspace,
        store,
        client,
        digest,
        Phase::Install,
        logging,
        lease,
    )? {
        return Ok(false);
    }
    // Android publishes its input and trust defaults only upon first unlock.
    // Never start the app or repeat PackageInstaller to settle these writes.
    let directory = match lease {
        Some(lease) => lease.binding.checked(store)?,
        None => File::open(store)?,
    };
    let initial = identity(&directory)?;
    let user = user_directory(&directory)?;
    for _ in 0..3 {
        let previous = settings_snapshot(store, &directory, &initial, &user)?;
        if !session(
            workspace,
            store,
            client,
            digest,
            Phase::Prepare,
            logging,
            lease,
        )? {
            return Ok(false);
        }
        let current = settings_snapshot(store, &directory, &initial, &user)?;
        if current == previous {
            return Ok(true);
        }
    }
    Err(io::Error::other(
        "configuração do usuário ainda não estabilizada",
    ))
}
