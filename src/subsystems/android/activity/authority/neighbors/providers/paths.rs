use crate::core::constants::android::content as content_types;
use super::*;

pub(in super::super) fn authority_of(uri: &str) -> Option<&str> {
    // A user before the name belongs to another profile.
    (uri.strip_prefix(content_types::URI_PREFIX)?
        .split(['/', '?', '#'])
        .next())
    .filter(|name| !name.is_empty())
}

/// `checkHoldingPermissionsInternalUnlocked`, for another app that holds what
/// `held` says.
fn may_open(
    info: &ProviderInfo,
    path: &str,
    modes: i32,
    mut held: impl FnMut(&str) -> bool,
) -> bool {
    if !info.component.exported {
        return false;
    }
    let mut met =
        |mode: i32, whole: &Option<String>, of: fn(&PathPermission) -> &Option<String>| {
            if modes & mode == 0 || whole.as_deref().is_some_and(&mut held) {
                return true;
            }
            let mut open = whole.is_none();
            let paths = info.path_permissions.iter().flatten().rev();
            for name in paths
                .filter(|p| p.pattern.accepts(path))
                .filter_map(|p| of(p).as_deref())
            {
                if held(name) {
                    return true;
                }
                open = false;
            }
            open
        };
    met(provider::READ, &info.read_permission, |p| &p.read)
        && met(provider::WRITE, &info.write_permission, |p| &p.write)
}

fn path_of(uri: &str) -> &str {
    let rest = uri.strip_prefix(content_types::URI_PREFIX).unwrap_or(uri);
    let path = rest.find('/').map_or("", |at| &rest[at..]);
    path.split(['?', '#']).next().unwrap_or_default()
}

pub(in super::super::super) fn names(info: &ProviderInfo, authority: &str) -> bool {
    (info.authority.as_deref()).is_some_and(|own| own.split(';').any(|name| name == authority))
}

impl Grant {
    /// `UriPermission` for the exact URI, or for what is below it.
    fn covers(&self, package: &str, uri: &str, modes: i32) -> bool {
        self.package == package
            && self.modes & modes == modes
            && Self::matches_uri(&self.uri, self.prefix, uri)
    }

    fn matches_uri(base: &str, prefix: bool, uri: &str) -> bool {
        base == uri
            || prefix
                && uri
                    .strip_prefix(base.trim_end_matches('/'))
                    .is_some_and(|rest| rest.starts_with('/'))
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    /// `ContentProviderHelper.checkContentProviderPermission`. The provider
    /// itself checks each call again.
    pub(super) fn lets_in(&mut self, uid: u32, info: &ProviderInfo) -> bool {
        let Some(others) = &mut self.start.others else {
            return false;
        };
        let mut admits = |permission: Option<&str>| others.admits(uid, permission);
        if info.component.exported
            && (admits(info.read_permission.as_deref())
                || admits(info.write_permission.as_deref())
                || (info.path_permissions.iter().flatten())
                    .flat_map(|path| [&path.read, &path.write])
                    .flatten()
                    .any(|name| admits(Some(name))))
        {
            return true;
        }
        let Some(package) = others.package(uid) else {
            return false;
        };
        (self.neighbors.providers.grants.iter()).any(|grant| {
            grant.package == package
                && authority_of(&grant.uri).is_some_and(|name| names(info, name))
        })
    }

    /// `UriGrantsManagerService.checkGrantUriPermission` for this app, which
    /// may only grant what its own providers offer.
    pub(super) fn grant(
        &mut self,
        package: String,
        uri: String,
        modes: i32,
    ) -> Result<(), Refusal> {
        if modes & MODES == 0 {
            return Ok(());
        }
        let refused = || {
            let reason = format!("this app does not grant permission to {uri}");
            Err(Refusal::Exception(EX_SECURITY, reason))
        };
        let Some(authority) = authority_of(&uri) else {
            return refused();
        };
        let info = (self.start.packages.as_ref()).and_then(|packages| {
            packages
                .declared_provider(&self.start.bind.info, authority)
                .ok()?
        });
        let Some(info) = info else {
            // r1 only logs when no provider that this app sees has the name.
            let theirs = (self.start.others.as_mut())
                .is_some_and(|others| !matches!(others.provider(authority, &|_| false), Ok(None)));
            return if theirs { refused() } else { Ok(()) };
        };
        // A missing target can exit without looking at the path. Permission
        // checks and all patterns can borrow the same slice when needed.
        let path = std::cell::LazyCell::new(|| path_of(&uri));
        let holds = if package == self.start.bind.package_name {
            true
        } else {
            let Some(others) = &mut self.start.others else {
                return Ok(());
            };
            let failed = |error| unanswered(format!("package {package}: {error}"));
            // It does the same for an app that is not installed.
            let Some(uid) = others.uid_of_any(&package).map_err(failed)? else {
                return Ok(());
            };
            may_open(&info, &path, modes, |name| others.admits(uid, Some(name)))
        };
        // Whoever may already open it needs no simple grant.
        if holds && !info.force_uri_permissions && modes & (PERSISTABLE | PREFIX) == 0 {
            return Ok(());
        }
        let patterns = info.uri_permission_patterns.as_deref().unwrap_or_default();
        let allowed = match patterns {
            [] => info.grant_uri_permissions,
            _ => (patterns.iter()).any(|pattern| pattern.accepts(&path)),
        };
        if !allowed {
            return refused();
        }
        let grants = &mut self.neighbors.providers.grants;
        let prefix = modes & PREFIX != 0;
        let same = |g: &&mut Grant| g.package == package && g.uri == uri && g.prefix == prefix;
        if let Some(grant) = grants.iter_mut().find(same) {
            grant.modes |= modes & MODES;
        } else if grants.len() < MAX_GRANTS {
            grants.push(Grant {
                package,
                uri,
                modes: modes & MODES,
                prefix,
            });
        } else {
            return Err(unanswered("too many URI permissions"));
        }
        Ok(())
    }

    /// The owner takes back the grants of the URI and of all below it.
    pub(super) fn revoke(&mut self, package: Option<&str>, uri: &str, modes: i32) {
        (self.neighbors.providers.grants).retain_mut(|grant| {
            if package.is_none_or(|package| package == grant.package)
                && Grant::matches_uri(uri, true, &grant.uri)
            {
                grant.modes &= !modes;
            }
            grant.modes & MODES != 0
        });
    }

    pub(super) fn granted(&mut self, uid: u32, uri: &str, modes: i32) -> bool {
        let modes = modes & MODES;
        let package = (self.start.others.as_mut()).and_then(|others| others.package(uid));
        modes != 0
            && package.is_some_and(|package| {
                (self.neighbors.providers.grants.iter())
                    .any(|grant| grant.covers(&package, uri, modes))
            })
    }
}
