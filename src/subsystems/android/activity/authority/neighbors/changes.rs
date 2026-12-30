//! `ContentService.notifyChange` between sessions that are joined (AET-200).
//!
//! Android has one content service. Here each session has its own, so a
//! change is told to the sessions joined to this one, and the session that
//! owns the provider tells the others. A session that is not joined to it
//! does not hear.

use crate::core::constants::units::KIB;

use super::*;
use crate::android::facades::content::{Notice, named};
use crate::android::package::app_info::provider_class;

const MAX_VISITORS: usize = 64;
/// How much of a message the URIs take.

const MAX_NEWS: usize = 256 * KIB as usize;

impl<A: App> ActivityAuthority<'_, A> {
    /// Tell the other session where this one answers.
    pub(super) fn announce(&self, root: u32) {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(LINK);
        push_binder(&mut w, &mut objects, ACTIVITY_MANAGER_NODE);
        if let Err(error) = (self.app).send(root, VISIT, Parcel::new(w.bytes, objects)) {
            eprintln!("neighbors: visit: {error}");
        }
    }

    pub(super) fn visited(&mut self, uid: u32, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let visitor = request.handle().map_err(malformed)?;
        finish(request)?;
        let visitors = &self.neighbors.visitors;
        if visitors.len() >= MAX_VISITORS || visitors.iter().any(|(_, known)| *known == visitor) {
            return Err(unanswered("one more visitor"));
        }
        self.services.hold(self.app, visitor)?;
        self.neighbors.visitors.push((uid, visitor));
        self.tell_if_it_stays(visitor, !self.ends());
        Ok(())
    }

    fn tell_if_it_stays(&self, visitor: u32, stays: bool) {
        let mut w = Writer::default();
        w.interface(LINK).i32(stays.into());
        if let Err(error) = (self.app).send(visitor, STAYS, Parcel::new(w.bytes, Vec::new())) {
            eprintln!("neighbors: stay: {error}");
        }
    }

    pub(super) fn told_if_it_stays(
        &mut self,
        uid: u32,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let stays = match request.i32().map_err(malformed)? {
            0 => false,
            1 => true,
            _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
        };
        finish(request)?;
        let mut here = self.neighbors.known.iter_mut();
        if let Some(neighbor) = here.find(|n| n.uid == uid && n.root.is_some()) {
            neighbor.stays = Some(stays);
        }
        Ok(())
    }

    /// Whether the window is on its way out, and the session with it. The
    /// process of Android would stay without a window.
    pub(super) fn ends(&self) -> bool {
        self.closing() || self.window_leaves() || self.neighbors.screens.over()
    }

    /// Tell it once, while the bridges still stand.
    pub(super) fn take_leave(&mut self) {
        if self.neighbors.farewell || !self.ends() {
            return;
        }
        self.neighbors.farewell = true;
        for (_, visitor) in &self.neighbors.visitors {
            self.tell_if_it_stays(*visitor, false);
        }
    }

    fn owns(&self, uri: &str) -> bool {
        let own = &self.start.bind.package_name;
        let manifest = (self.start.packages.iter())
            .flat_map(|packages| &packages.packages)
            .find(|package| package.manifest.package == *own);
        providers::authority_of(uri).is_some_and(|authority| {
            manifest.is_some_and(|package| {
                provider_class(&package.manifest, authority).is_ok_and(|class| class.is_some())
            })
        })
    }

    /// `checkContentProviderAccess` for what a call to the content service
    /// names, before the service answers it.
    pub(in super::super) fn find_observed(&mut self, call: &Call<'_>) {
        // A call that is not well formed is refused by the service.
        for uri in named(call).unwrap_or_default() {
            let known = |facades: &Facades<'_, A>| facades.knows_authority(&uri);
            if self.facades.as_ref().is_none_or(known) {
                continue;
            }
            let open = self.owns(&uri)
                || match (providers::authority_of(&uri), &mut self.start.others) {
                    // Those of the session have their own rules.
                    (Some("settings" | "media"), _) | (None, _) | (_, None) => false,
                    (Some(authority), Some(others)) => {
                        let holds = holds(&self.start.permissions, self.start.uid);
                        match others.provider(authority, &holds) {
                            Ok(found) => found.is_some_and(|found| found.refusal.is_none()),
                            Err(error) => {
                                eprintln!("neighbors: observe {authority}: {error}");
                                false
                            }
                        }
                    }
                };
            if open && let Some(facades) = &mut self.facades {
                facades.admit_authority(&uri);
            }
        }
    }

    pub(in super::super) fn tell_neighbors(&self, call: &Call<'_>) {
        if self.neighbors.visitors.is_empty()
            && self.neighbors.known.iter().all(|neighbor| neighbor.root.is_none())
        {
            return;
        }
        if let Ok(notice) = Notice::read(call) {
            self.tell_change(None, notice.flags, &notice.uris);
        }
    }

    fn tell_change(&self, except: Option<u32>, flags: i32, uris: &[String]) {
        let joined = (self.neighbors.known.iter())
            .filter_map(|neighbor| Some((neighbor.uid, neighbor.root?)))
            .chain(self.neighbors.visitors.iter().copied());
        let mut told = Vec::new();
        let mut destinations = joined.filter_map(|(uid, session)| {
            if except == Some(uid) || told.contains(&uid) {
                return None;
            }
            told.push(uid);
            Some(session)
        });
        let Some(mut last) = destinations.next() else {
            return;
        };
        let mut w = Writer::default();
        w.interface(LINK).i32(flags).i32(uris.len() as i32);
        for uri in uris {
            w.string8(Some(uri));
        }
        if w.bytes.len() > MAX_NEWS {
            eprintln!("neighbors: change of {} URIs not told", uris.len());
            return;
        }
        let send = |session, bytes| {
            if let Err(error) = self.app.send(session, CHANGED, Parcel::new(bytes, Vec::new())) {
                eprintln!("neighbors: change: {error}");
            }
        };
        // Each send takes ownership. The final recipient can use the original.
        for next in destinations {
            send(last, w.bytes.clone());
            last = next;
        }
        send(last, w.bytes);
    }

    pub(super) fn told_of_change(
        &mut self,
        uid: u32,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let flags = request.i32().map_err(malformed)?;
        let count = request.i32().map_err(malformed)?;
        let mut uris = Vec::new();
        for _ in 0..count {
            let uri = request.string8().map_err(malformed)?.unwrap_or_default();
            // Nobody outside speaks for what the session itself keeps.
            if !matches!(
                providers::authority_of(&uri),
                None | Some("settings" | "media")
            ) {
                uris.push(uri);
            }
        }
        finish(request)?;
        if let Some(facades) = &self.facades {
            facades.changed(flags, &uris, None);
        }
        // What a third app said of a provider of this one.
        uris.retain(|uri| self.owns(uri));
        if !uris.is_empty() {
            self.tell_change(Some(uid), flags, &uris);
        }
        Ok(())
    }
}
