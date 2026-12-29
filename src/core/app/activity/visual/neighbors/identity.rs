//! UID allocation and permission decisions for already identified apps.
use super::*;

/// Stable for an app, so that what an app remembers of another holds in the
/// next session. Two names that meet take the next number.
pub(super) fn number(package: &str, known: &BTreeMap<String, Option<Arc<Known>>>) -> io::Result<u32> {
    let hash = (package.bytes()).fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    // Build occupancy under the caller's State lock. Collision chains must
    // not rescan the package map for each candidate. The temporary bitmap
    // is 1,240 bytes and needs no invalidation when a package disappears.
    let mut used = [0_u64; (UIDS as usize).div_ceil(64)];
    for other in known.values().flatten() {
        let slot = other.uid.wrapping_sub(FIRST_UID);
        if slot < UIDS {
            used[slot as usize / 64] |= 1 << (slot % 64);
        }
    }
    (0..UIDS)
        .map(|step| (hash % UIDS + step) % UIDS)
        .find(|&slot| used[slot as usize / 64] & (1 << (slot % 64)) == 0)
        .map(|slot| FIRST_UID + slot)
        // package(), admits() and shares_signature() resolve by UID alone.
        .ok_or_else(|| io::Error::other("neighbor UID range exhausted"))
}

/// Whether `caller` holds a permission that `owner` declares.
pub(super) fn granted_by(caller: &Known, owner: &Known, permission: &str) -> io::Result<bool> {
    let declared = permission_decl::definitions(&owner.manifest)?;
    Ok(granted_among(&declared, caller, owner, permission))
}

/// The same for one of several permissions, with what `owner` declares already
/// read. The user has no way yet to allow a runtime permission of an app, so
/// that one is denied.
pub(super) fn granted_among(
    declared: &[permission_decl::Definition],
    caller: &Known,
    owner: &Known,
    permission: &str,
) -> bool {
    let Some(definition) = declared.iter().find(|definition| definition.name == permission) else {
        return false;
    };
    caller.manifest.permissions.iter().any(|p| p == permission)
        && match definition.base() {
            permission_decl::PROTECTION_NORMAL => true,
            permission_decl::PROTECTION_SIGNATURE => {
                owner.who().shares(caller.who(), package::signature::PERMISSION)
            }
            _ => false,
        }
}

/// The platform permissions of an app that is not of this session.
pub(super) fn permissions(app: &Known) -> io::Result<Permissions> {
    let mut registry = system_profile::permission_source()?.registry()?;
    registry.install(app.uid, &app.manifest, None, || {
        Ok(system_profile::platform_splits(false)?.to_vec())
    })?;
    let directory = container::located(&app.package)?;
    registry.apply(app.uid, &Decisions::load(&directory, &app.package)?)?;
    Ok(registry)
}

pub(super) fn holds(app: &Known, permission: &str) -> io::Result<bool> {
    let answer = permissions(app)?.check(Some(permission), app.uid, 0, app.uid)?;
    Ok(answer == PERMISSION_GRANTED)
}

/// What the installation of another app recorded. Its session may be open,
/// so this reads what it last sealed and never takes its lock.
pub(super) fn recorded(app: &Known) -> io::Result<package::settings::LaunchState> {
    let directory = container::located(&app.package)?;
    let version = app
        .manifest
        .version_code
        .ok_or(io::ErrorKind::InvalidData)?;
    let mut last = io::Error::from(io::ErrorKind::NotFound);
    for place in ["data", "runtime"] {
        let volume = private_files::open_directory(&directory, place.as_bytes())
            .and_then(|place| private_files::open_directory(&place, b"volume"));
        match volume {
            Ok(volume) => {
                return package_cache::state_of_another(
                    &volume,
                    identity(&volume)?,
                    &app.package,
                    version,
                    app_info::target_sdk(&app.manifest)?,
                );
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}
