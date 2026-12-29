//! Content providers of other installed apps, on both sides (AET-200).
//!
//! `getContentProvider` answers at once with a holder that has no provider,
//! as r1 does while the process of the provider starts. The app waits by
//! itself for `notifyContentProviderPublishStatus`.
use super::*;
use crate::android::package::parcel_info::{PathPermission, ProviderInfo};

pub(in super::super) const NOTIFY_PUBLISHED: u32 = 58;
const REF_PROVIDER: u32 = 32;
const CHECK_URI: u32 = 53;
const GRANT_URI: u32 = 56;
const REVOKE_URI: u32 = 57;
pub(in super::super) const REMOVE_PROVIDER: u32 = 71;
const UNSTABLE_DIED: u32 = 137;
/// The connections an app has to providers of others.
const FIRST_LINK_NODE: u64 = 1 << 35;

const MODES: i32 = provider::READ | provider::WRITE;
const PREFIX: i32 = 0x80;
const PERSISTABLE: i32 = 0x40;
const MAX_WANTED: usize = 256;
const MAX_LEASES: usize = 1024;
const MAX_GRANTS: usize = 1024;

/// The provider of an authority, in an app that this one sees.
pub(crate) struct OtherProvider {
    pub(crate) package: String,
    pub(crate) uid: u32,
    pub(crate) info: ProviderInfo,
    /// Why the manifest does not let this app in.
    pub(crate) refusal: Option<String>,
}

/// A provider that this app uses.
pub(super) struct Wanted {
    id: u32,
    authority: String,
    info: ProviderInfo,
    pub(super) provider: Option<u32>,
    /// The threads that wait for it.
    waiting: Vec<u32>,
    stable: i32,
    unstable: i32,
    /// The other app ended before it answered, and was brought back.
    again: bool,
}

/// A provider of this app that another app uses, by the session that asked.
pub(super) struct Lease {
    pub(super) session: u32,
    id: u32,
}

/// `Context.grantUriPermission`, until the session ends.
struct Grant {
    package: String,
    uri: String,
    modes: i32,
    prefix: bool,
}

#[derive(Default)]
pub(super) struct Providers {
    pub(super) issued: u32,
    pub(super) leases: Vec<Lease>,
    grants: Vec<Grant>,
    /// What other apps asked before this one was ready.
    pub(super) early: Vec<(u32, u32, u32, String)>,
}

pub(in super::super) fn answers(code: u32) -> bool {
    matches!(
        code,
        REF_PROVIDER | CHECK_URI | GRANT_URI | REVOKE_URI | UNSTABLE_DIED
    )
}

/// Whether the node is the connection to a provider of another app.
pub(in super::super) fn is_link(node: u64) -> bool {
    (FIRST_LINK_NODE..FIRST_LINK_NODE << 1).contains(&node)
}

pub(super) fn authority_of(uri: &str) -> Option<&str> {
    // A user before the name belongs to another profile.
    (uri.strip_prefix("content://")?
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
    let mut met = |mode: i32, whole: &Option<String>, of: fn(&PathPermission) -> &Option<String>| {
        if modes & mode == 0 || whole.as_deref().is_some_and(&mut held) {
            return true;
        }
        let mut open = whole.is_none();
        let paths = info.path_permissions.iter().flatten().rev();
        for name in paths.filter(|p| p.pattern.accepts(path)).filter_map(|p| of(p).as_deref()) {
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
    let rest = uri.strip_prefix("content://").unwrap_or(uri);
    let path = rest.find('/').map_or("", |at| &rest[at..]);
    path.split(['?', '#']).next().unwrap_or_default()
}

pub(in super::super) fn names(info: &ProviderInfo, authority: &str) -> bool {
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
    /// The provider of another app, once the own ones do not have it.
    /// Whether the reply is written.
    pub(in super::super) fn other_provider(
        &mut self,
        authority: &str,
        thread: u32,
        stable: bool,
        reply: &mut Writer,
        offsets: &mut Vec<u64>,
    ) -> Result<bool, Refusal> {
        for neighbor in &mut self.neighbors.known {
            let wanted = (neighbor.wanted.iter_mut()).find(|w| names(&w.info, authority));
            let Some(wanted) = wanted else { continue };
            wanted.count(stable, 1);
            if wanted.provider.is_none() {
                wanted.waiting.push(thread);
            }
            reply.i32(1);
            wanted.write(reply, offsets);
            return Ok(true);
        }
        let Some(others) = &mut self.start.others else {
            return Ok(false);
        };
        let found = (others)
            .provider(authority, &holds(&self.start.permissions, self.start.uid))
            .map_err(|error| unanswered(format!("another app: {error}")))?;
        let Some(found) = found else {
            return Ok(false);
        };
        let here = |n: &Neighbor| n.package == found.package && n.root.is_some();
        if let Some(reason) = found.refusal
            // Only the other session knows what was granted, and it has no
            // grants while it is not open.
            && !(found.info.grant_uri_permissions && self.neighbors.known.iter().any(here))
        {
            return Err(Refusal::Exception(
                EX_SECURITY,
                format!("Permission Denial: {reason}"),
            ));
        }
        let wanted = |n: &Neighbor| n.wanted.len();
        if self.neighbors.known.iter().map(wanted).sum::<usize>() >= MAX_WANTED {
            return Err(unanswered("too many providers of other apps"));
        }
        let at = self.neighbor(found.package, found.uid)?;
        self.neighbors.providers.issued += 1;
        let mut wanted = Wanted {
            id: self.neighbors.providers.issued,
            authority: authority.to_owned(),
            info: found.info,
            provider: None,
            waiting: vec![thread],
            stable: 0,
            unstable: 0,
            again: false,
        };
        wanted.count(stable, 1);
        reply.i32(1);
        wanted.write(reply, offsets);
        self.neighbors.known[at].wanted.push(wanted);
        if self.neighbors.known[at].root.is_some() {
            let last = self.neighbors.known[at].wanted.len() - 1;
            self.ask_provider(at, last);
        } else {
            self.reach(at);
        }
        Ok(true)
    }

    pub(super) fn ask_provider(&self, at: usize, index: usize) {
        let neighbor = &self.neighbors.known[at];
        let (Some(root), Some(wanted)) = (neighbor.root, neighbor.wanted.get(index)) else {
            return;
        };
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(LINK).i32(wanted.id as i32);
        w.string(&wanted.authority);
        push_binder(&mut w, &mut objects, ACTIVITY_MANAGER_NODE);
        if let Err(error) = self.app.send(root, PROVIDE, Parcel::new(w.bytes, objects)) {
            eprintln!("neighbors: {}: {error}", neighbor.package);
        }
    }

    /// The answer of the other session to `PROVIDE`.
    pub(super) fn provided(&mut self, uid: u32, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let id = request.i32().map_err(malformed)? as u32;
        let provider = request.nullable_handle().map_err(malformed)?;
        finish(request)?;
        let known = &mut self.neighbors.known;
        let Some(at) = known.iter().position(|n| n.uid == uid) else {
            return Ok(());
        };
        let waits = |w: &Wanted| w.id == id && w.provider.is_none();
        let Some(index) = known[at].wanted.iter().position(waits) else {
            return Ok(());
        };
        let Some(provider) = provider else {
            let mut wanted = known[at].wanted.swap_remove(index);
            self.published(&mut wanted);
            self.leave_neighbor(at);
            return Ok(());
        };
        self.services.hold(self.app, provider)?;
        let mut wanted = self.neighbors.known[at].wanted.swap_remove(index);
        wanted.provider = Some(provider);
        self.published(&mut wanted);
        self.neighbors.known[at].wanted.push(wanted);
        Ok(())
    }

    /// `notifyContentProviderPublishStatus`, with no provider for a failure.
    pub(super) fn published(&self, wanted: &mut Wanted) {
        for thread in std::mem::take(&mut wanted.waiting) {
            let (mut w, mut objects) = (Writer::default(), Vec::new());
            w.interface(bind::DESCRIPTOR).i32(1);
            wanted.write(&mut w, &mut objects);
            w.string(&wanted.authority).i32(0);
            w.i32(wanted.provider.is_some().into());
            if let Err(error) =
                (self.app).send(thread, NOTIFY_PUBLISHED, Parcel::new(w.bytes, objects))
            {
                eprintln!("neighbors: provider {}: {error}", wanted.authority);
            }
        }
    }

    /// The calls of `IActivityManager` about them, one-way ones included.
    pub(in super::super) fn provider_call(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        request
            .interface(ACTIVITY_MANAGER)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        // The driver gives no PID with a one-way call.
        let known = if call.code == REMOVE_PROVIDER {
            self.session_notification(call)
        } else {
            self.session_client(call)
                && FixturePrincipal::matches_visual_context(call.security_context)
        };
        if !known {
            return Err(Refusal::Exception(EX_SECURITY, "caller".into()));
        }
        match call.code {
            REF_PROVIDER => {
                let link = self.link(request)?;
                let stable = request.i32().map_err(malformed)?;
                let unstable = request.i32().map_err(malformed)?;
                finish(request)?;
                let live = link.is_some();
                if let Some((at, index)) = link {
                    let wanted = &mut self.neighbors.known[at].wanted[index];
                    wanted.count(true, stable);
                    wanted.count(false, unstable);
                    self.leave_provider(at, index);
                }
                reply.i32(live.into());
            }
            REMOVE_PROVIDER => {
                let link = self.link(request)?;
                let stable = request.i32().map_err(malformed)? != 0;
                finish(request)?;
                if let Some((at, index)) = link {
                    self.neighbors.known[at].wanted[index].count(stable, -1);
                    self.leave_provider(at, index);
                }
            }
            // r1 looks whether it is so. Here the next use asks for it anew,
            // which is the same when the app was wrong. The notice of the
            // death may still be on its way.
            UNSTABLE_DIED => {
                let link = self.link(request)?;
                finish(request)?;
                if let Some((at, index)) = link {
                    let wanted = &mut self.neighbors.known[at].wanted[index];
                    if wanted.provider.is_some() {
                        (wanted.stable, wanted.unstable) = (0, 0);
                        self.leave_provider(at, index);
                    }
                }
            }
            CHECK_URI => {
                let uri = nullable_uri(request)?;
                let _pid = request.i32().map_err(malformed)?;
                let uid = request.i32().map_err(malformed)? as u32;
                let modes = request.i32().map_err(malformed)?;
                let _user = request.i32().map_err(malformed)?;
                let _token = request.nullable_handle().map_err(malformed)?;
                finish(request)?;
                if uid == self.start.uid {
                    return Err(unanswered("URI permission of the app itself"));
                }
                let granted = uri.is_some_and(|uri| self.granted(uid, &uri, modes));
                reply.i32(if granted { 0 } else { -1 });
            }
            GRANT_URI | REVOKE_URI => {
                let _caller = request.nullable_handle().map_err(malformed)?;
                let package = request.nullable_string().map_err(malformed)?;
                let uri = nullable_uri(request)?
                    .ok_or_else(|| Refusal::Exception(EX_ILLEGAL_ARGUMENT, "null uri".into()))?;
                let modes = request.i32().map_err(malformed)?;
                let _user = request.i32().map_err(malformed)?;
                finish(request)?;
                if call.code == GRANT_URI {
                    let package = package.ok_or_else(|| {
                        Refusal::Exception(EX_ILLEGAL_ARGUMENT, "null target".into())
                    })?;
                    self.grant(package, uri, modes)?;
                } else {
                    self.revoke(package.as_deref(), &uri, modes);
                }
            }
            _ => return Err(unanswered("provider call")),
        }
        Ok(())
    }

    fn link(&self, request: &mut Reader<'_>) -> Result<Option<(usize, usize)>, Refusal> {
        let node = (request.nullable_local_binder().map_err(malformed)?)
            .ok_or_else(|| Refusal::Exception(EX_ILLEGAL_ARGUMENT, "null connection".into()))?;
        let id = node.checked_sub(FIRST_LINK_NODE);
        Ok(
            (self.neighbors.known.iter().enumerate()).find_map(|(at, neighbor)| {
                let index = (neighbor.wanted.iter()).position(|w| Some(u64::from(w.id)) == id)?;
                Some((at, index))
            }),
        )
    }

    /// Give back a provider that nobody here uses.
    fn leave_provider(&mut self, at: usize, index: usize) {
        let neighbor = &mut self.neighbors.known[at];
        let wanted = &neighbor.wanted[index];
        // Counts saturate independently. Their sum need not fit in an i32.
        if wanted.stable > 0 || wanted.unstable > 0 || !wanted.waiting.is_empty() {
            return;
        }
        let wanted = neighbor.wanted.swap_remove(index);
        if let Some(root) = neighbor.root {
            let (mut w, mut objects) = (Writer::default(), Vec::new());
            w.interface(LINK).i32(wanted.id as i32);
            push_binder(&mut w, &mut objects, ACTIVITY_MANAGER_NODE);
            if let Err(error) = self
                .app
                .send(root, UNPROVIDE, Parcel::new(w.bytes, objects))
            {
                eprintln!("neighbors: provider: {error}");
            }
        }
        if let Some(provider) = wanted.provider {
            self.services.release(self.app, provider);
        }
        self.leave_neighbor(at);
    }

    /// The other app is gone and its providers with it. The app that uses
    /// one learns by its binder, and asks again when it needs it. One that
    /// was not answered yet waits once more, as r1 starts again a process that
    /// died while its providers were launching.
    pub(super) fn lose_providers(&mut self, at: usize, comes_back: bool) {
        for mut wanted in std::mem::take(&mut self.neighbors.known[at].wanted) {
            if comes_back && wanted.provider.is_none() && !wanted.again {
                wanted.again = true;
                self.neighbors.known[at].wanted.push(wanted);
                continue;
            }
            self.published(&mut wanted);
            if let Some(provider) = wanted.provider {
                self.services.release(self.app, provider);
            }
        }
    }

    /// A provider died, and the end of its app is still on its way. Whoever
    /// watches the binder lets go of it.
    pub(super) fn provider_died(&mut self, handle: u32) {
        for neighbor in &mut self.neighbors.known {
            (neighbor.wanted).retain(|wanted| wanted.provider != Some(handle));
        }
    }

    /// `PROVIDE` of another app, for a provider of this one.
    pub(super) fn provide(&mut self, uid: u32, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let id = request.i32().map_err(malformed)? as u32;
        let authority = request.string().map_err(malformed)?;
        let session = request.handle().map_err(malformed)?;
        finish(request)?;
        let providers = &self.neighbors.providers;
        if providers.early.len() + providers.leases.len() >= MAX_LEASES {
            return Err(unanswered("too many uses of providers"));
        }
        self.neighbors.attended = true;
        self.services.hold(self.app, session)?;
        if self.neighbors.ready {
            self.provide_now(uid, id, session, &authority);
        } else {
            (self.neighbors.providers.early).push((uid, id, session, authority));
        }
        Ok(())
    }

    /// Whichever process of this app declares it. As in r1, whether the caller
    /// may use it is decided before any process starts.
    pub(super) fn provide_now(&mut self, uid: u32, id: u32, session: u32, authority: &str) {
        let info = (self.start.packages.as_ref())
            .and_then(|packages| packages.declared_provider(&self.start.bind.info, authority).ok()?);
        let Some(info) = info.filter(|info| self.lets_in(uid, info)) else {
            eprintln!("neighbors: provider {authority} is not for uid {uid}");
            return self.settle_provider(session, id, None);
        };
        let process = (info.component.process_name.as_deref())
            .unwrap_or(&self.start.bind.package_name)
            .to_owned();
        match self.provider_for_other(&process, authority, session, id) {
            Ok(Some(handle)) => self.settle_provider(session, id, Some(handle)),
            Ok(None) => {}
            Err(Refusal::Exception(_, reason)) => {
                eprintln!("neighbors: provider {authority}: {reason}");
                self.settle_provider(session, id, None);
            }
        }
    }

    /// Answer `PROVIDE`. The session that asked stays held while it uses it.
    pub(in super::super) fn settle_provider(
        &mut self,
        session: u32,
        id: u32,
        handle: Option<u32>,
    ) {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(LINK).i32(id as i32);
        match handle {
            Some(handle) => w.handle(&mut objects, handle),
            None => w.null_binder(),
        }
        if let Err(error) = (self.app).send(session, PROVIDED, Parcel::new(w.bytes, objects)) {
            eprintln!("neighbors: provider: {error}");
        }
        if handle.is_some() {
            (self.neighbors.providers.leases).push(Lease { session, id });
        } else {
            self.services.release(self.app, session);
        }
    }

    /// `ContentProviderHelper.checkContentProviderPermission`. The provider
    /// itself checks each call again.
    fn lets_in(&mut self, uid: u32, info: &ProviderInfo) -> bool {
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

    pub(super) fn unprovide(&mut self, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let id = request.i32().map_err(malformed)? as u32;
        let session = request.handle().map_err(malformed)?;
        finish(request)?;
        let leases = &mut self.neighbors.providers.leases;
        let same = |lease: &Lease| lease.session == session && lease.id == id;
        if let Some(at) = leases.iter().position(same) {
            leases.swap_remove(at);
            self.services.release(self.app, session);
        } else {
            for _ in 0..self.forget_waiting(session, Some(id)) {
                self.services.release(self.app, session);
            }
        }
        Ok(())
    }

    /// `UriGrantsManagerService.checkGrantUriPermission` for this app, which
    /// may only grant what its own providers offer.
    fn grant(&mut self, package: String, uri: String, modes: i32) -> Result<(), Refusal> {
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
        let info = (self.start.packages.as_ref())
            .and_then(|packages| packages.declared_provider(&self.start.bind.info, authority).ok()?);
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
    fn revoke(&mut self, package: Option<&str>, uri: &str, modes: i32) {
        (self.neighbors.providers.grants).retain_mut(|grant| {
            if package.is_none_or(|package| package == grant.package)
                && Grant::matches_uri(uri, true, &grant.uri)
            {
                grant.modes &= !modes;
            }
            grant.modes & MODES != 0
        });
    }

    fn granted(&mut self, uid: u32, uri: &str, modes: i32) -> bool {
        let modes = modes & MODES;
        let package = (self.start.others.as_mut()).and_then(|others| others.package(uid));
        modes != 0
            && package.is_some_and(|package| {
                (self.neighbors.providers.grants.iter())
                    .any(|grant| grant.covers(&package, uri, modes))
            })
    }
}

fn nullable_uri(request: &mut Reader<'_>) -> Result<Option<String>, Refusal> {
    match request.i32().map_err(malformed)? {
        0 => Ok(None),
        1 => provider::read_uri(request).map(Some),
        _ => Err(malformed(io::ErrorKind::InvalidData.into())),
    }
}

impl Wanted {
    fn count(&mut self, stable: bool, by: i32) {
        let count = if stable {
            &mut self.stable
        } else {
            &mut self.unstable
        };
        *count = count.saturating_add(by).max(0);
    }

    /// `ContentProviderHolder.writeToParcel`.
    fn write(&self, w: &mut Writer, objects: &mut Vec<u64>) {
        self.info.write_to(w);
        match self.provider {
            Some(handle) => w.handle(objects, handle),
            None => w.null_binder(),
        }
        push_binder(w, objects, FIRST_LINK_NODE + u64::from(self.id));
        w.i32(0).i32(0);
    }
}
