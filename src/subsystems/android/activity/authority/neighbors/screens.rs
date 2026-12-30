//! Activities of other installed apps (AET-200, part 7). The app that asks
//! goes on in its own session. The one that owns the screen checks the
//! request again, opens it and tells the result.

use crate::core::constants::android::activity::RESULT_OK;

use super::*;
use crate::android::activity::{authority::handoff::*, transaction::LaunchActivity};

/// `ActivityStarter` limits nothing here. A session has few windows.
const MAX_SCREENS: usize = 8;
const RESULT_CANCELED: i32 = 0;
/// Who wants the result is the list of accounts of the other window.
const BY_SYSTEM: i32 = 2;

/// Who gets the result of a screen of another app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hears {
    Nobody,
    /// The Activity, with the number of its request.
    Activity(i32),
    /// The account that the user is making there.
    Adding(u64),
}

/// A screen of another app that this one asked for.
pub(super) struct Wanted {
    id: u32,
    /// The Activity that asked.
    token: Token,
    hears: Hears,
    class: String,
    intent: Intent,
    /// It goes away with the session that has it.
    opened: bool,
}

/// A screen of this app that another one asked for.
struct Shown {
    session: u32,
    id: u32,
    /// Who hears of the result, for `getCallingActivity`.
    caller: Option<(String, String)>,
    /// It opened a task of its own.
    root: bool,
    /// Until its turn comes.
    launch: Option<Box<LaunchActivity>>,
    token: Option<u64>,
    told: bool,
}

#[derive(Default)]
pub(super) struct Screens {
    issued: u32,
    shown: Vec<Shown>,
    /// The apps that already opened something here. Android lets this one see
    /// them from then on.
    met: Vec<u32>,
    /// The apps that opened something for this one. The session of such an app
    /// ends with its window, so this one tells the next session that they met.
    /// Android remembers it until it restarts.
    met_there: Vec<u32>,
    /// The window goes away, and the session with it.
    over: bool,
}

impl Screens {
    pub(super) fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    /// The window goes away, and the session with it.
    pub(super) fn over(&self) -> bool {
        self.over
    }

    fn of(&self, token: u64) -> Option<&Shown> {
        self.shown.iter().find(|shown| shown.token == Some(token))
    }

    pub(super) fn forget(&mut self, session: u32) {
        self.shown.retain(|shown| shown.session != session);
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    /// `startActivity` of another app: the start code of `ActivityManager`.
    pub(in super::super) fn open_other(
        &mut self,
        intent: Intent,
        request: Option<i32>,
    ) -> Result<i32, Refusal> {
        self.open_there(intent, request.map_or(Hears::Nobody, Hears::Activity))
    }

    /// The screen where the user makes an account.
    pub(in super::super) fn open_for_adding(
        &mut self,
        intent: Intent,
        id: u64,
    ) -> Result<i32, Refusal> {
        self.open_there(intent, Hears::Adding(id))
    }

    fn open_there(&mut self, mut intent: Intent, mut hears: Hears) -> Result<i32, Refusal> {
        let failed = |error: io::Error| unanswered(format!("another app: {error}"));
        let (Some((package, class)), Some(others)) =
            (intent.component.as_ref(), &mut self.start.others)
        else {
            return Ok(START_CLASS_NOT_FOUND);
        };
        // Android opens the screen of an authenticator itself, whether the app
        // sees it or not. The other session checks that it was offered.
        let system = matches!(hears, Hears::Adding(_));
        let uid = match system {
            true => others.uid_of_any(package),
            false => others.uid(package),
        };
        let Some(uid) = uid.map_err(failed)? else {
            eprintln!("neighbors: {package} is not visible");
            return Ok(START_CLASS_NOT_FOUND);
        };
        let found = others.activity(
            package,
            class,
            &holds(&self.start.permissions, self.start.uid),
        );
        match found.map_err(failed)? {
            _ if system => {}
            None => return Ok(START_CLASS_NOT_FOUND),
            Some(Err(reason)) => {
                let reason = format!("Permission Denial: starting {package}/{class}: {reason}");
                return Err(Refusal::Exception(EX_SECURITY, reason));
            }
            Some(Ok(())) => {}
        }
        let known = &self.neighbors.known;
        if known.iter().map(|n| n.screens.len()).sum::<usize>() >= MAX_SCREENS {
            return Ok(START_ABORTED);
        }
        let package = package.to_owned();
        self.keep_extras(&mut intent)?;
        let token = self.token();
        if intent.flags & NEW_TASK != 0
            && let Hears::Activity(request) = hears
        {
            hears = Hears::Nobody;
            // `ActivityStarter.sendNewTaskResultRequestIfNeeded`.
            self.deliver(token, request, RESULT_CANCELED, None)?;
        }
        let asker = &self.start.launch.info.component.item;
        let class = asker.name.clone().unwrap_or_default();
        let at = self.neighbor(package, uid)?;
        let screens = &mut self.neighbors.screens;
        screens.issued = screens.issued.wrapping_add(1);
        let id = screens.issued;
        self.neighbors.known[at].screens.push(Wanted {
            id,
            token,
            hears,
            class,
            intent,
            opened: false,
        });
        if self.neighbors.known[at].root.is_some() {
            let last = self.neighbors.known[at].screens.len() - 1;
            self.ask_screen(at, last);
        } else {
            self.reach(at);
        }
        Ok(0)
    }

    pub(super) fn ask_screen(&self, at: usize, index: usize) {
        let neighbor = &self.neighbors.known[at];
        let (Some(root), Some(wanted)) = (neighbor.root, neighbor.screens.get(index)) else {
            return;
        };
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(LINK).i32(wanted.id as i32);
        push_binder(&mut w, &mut objects, ACTIVITY_MANAGER_NODE);
        w.string(&wanted.class).i32(match wanted.hears {
            Hears::Nobody => 0,
            Hears::Activity(_) => 1,
            Hears::Adding(_) => BY_SYSTEM,
        });
        let met = self.neighbors.screens.met_there.contains(&neighbor.uid);
        w.i32(met.into()).i32(1);
        (wanted.intent).write_with_objects(&mut w, &mut objects, |_| false);
        if let Err(error) = self.app.send(root, SCREEN, Parcel::new(w.bytes, objects)) {
            eprintln!("neighbors: {}: {error}", neighbor.package);
        }
    }

    pub(super) fn screen_opened(
        &mut self,
        uid: u32,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let id = request.i32().map_err(malformed)? as u32;
        finish(request)?;
        let known = self.neighbors.known.iter_mut().filter(|n| n.uid == uid);
        let mut opened = false;
        for wanted in known.flat_map(|neighbor| &mut neighbor.screens) {
            wanted.opened |= wanted.id == id;
            opened |= wanted.id == id;
        }
        let met = &mut self.neighbors.screens.met_there;
        if opened && !met.contains(&uid) {
            met.push(uid);
        }
        Ok(())
    }

    /// The other session is gone, and what it showed. A session that was
    /// leaving when it was asked did not open the rest, and the next one does.
    pub(super) fn lose_screens(&mut self, at: usize, comes_back: bool) {
        let screens = std::mem::take(&mut self.neighbors.known[at].screens);
        let (kept, gone): (Vec<_>, Vec<_>) =
            (screens.into_iter()).partition(|wanted| comes_back && !wanted.opened);
        self.neighbors.known[at].screens = kept;
        for wanted in gone {
            self.screen_left(wanted, RESULT_CANCELED, None);
        }
    }

    /// The other app told the result.
    pub(super) fn screen_done(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let id = request.i32().map_err(malformed)? as u32;
        let code = request.i32().map_err(malformed)?;
        let data = match request.i32().map_err(malformed)? {
            0 => None,
            1 => {
                let mut intent = Intent::read_activity(request).map_err(malformed)?;
                if intent.clip.is_some() || self.strange_extras(&intent, call.objects.len()) {
                    return Err(unanswered("result of another app"));
                }
                self.keep_extras(&mut intent)?;
                Some(intent)
            }
            _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
        };
        finish(request)?;
        let known = &mut self.neighbors.known;
        let found = known.iter().enumerate().find_map(|(at, neighbor)| {
            if neighbor.uid != call.uid {
                return None;
            }
            let index = neighbor.screens.iter().position(|wanted| wanted.id == id)?;
            Some((at, index))
        });
        let Some((at, index)) = found else {
            return Ok(());
        };
        let wanted = known[at].screens.remove(index);
        self.leave_neighbor(at);
        self.screen_left(wanted, code, data);
        Ok(())
    }

    /// The user is back. The Activity that asked hears `onResume` again, after
    /// the result it waits for.
    pub(super) fn screen_left(&mut self, wanted: Wanted, code: i32, data: Option<Intent>) {
        let token = wanted.token;
        if let Hears::Adding(id) = wanted.hears {
            self.adding_left(id, code == RESULT_OK, data.as_ref());
        }
        if !self.lives(token) {
            return;
        }
        let told = match wanted.hears {
            Hears::Activity(request) => self.deliver(token, request, code, data),
            _ if self.state == State::Resumed && self.token() == token => {
                self.schedule([Item::NoResults { token }])
            }
            _ => Ok(()),
        };
        if let Err(Refusal::Exception(_, reason)) = told {
            eprintln!("neighbors: result: {reason}");
        }
    }

    /// `startActivity` of an app in another session, for a screen of this one.
    pub(super) fn screen_asked(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let id = request.i32().map_err(malformed)? as u32;
        let session = request.handle().map_err(malformed)?;
        let asked = self.asked_screen(call, request);
        self.neighbors.attended = true;
        let (launch, caller) = match asked {
            Ok(asked) => asked,
            Err(refusal) => {
                self.tell_screen(session, id, RESULT_CANCELED, None);
                return Err(refusal);
            }
        };
        self.services.hold(self.app, session)?;
        self.neighbors.screens.shown.push(Shown {
            session,
            id,
            caller,
            root: launch.intent.flags & NEW_TASK != 0,
            launch: Some(launch),
            token: None,
            told: false,
        });
        self.show_screens();
        Ok(())
    }

    /// What the manifest of this app says, whatever the other session saw.
    fn asked_screen(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(Box<LaunchActivity>, Option<(String, String)>), Refusal> {
        let class = request.string().map_err(malformed)?;
        let wants = request.i32().map_err(malformed)?;
        // It only names itself, so its word is enough.
        let met = match request.i32().map_err(malformed)? {
            0 => false,
            1 => true,
            _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
        };
        let mut intent = Self::intent(request)?;
        finish(request)?;
        let carried = call.objects.len().saturating_sub(1);
        if carried != 0 && self.strange_extras(&intent, carried) {
            return Err(denied());
        }
        if self.neighbors.screens.shown.len() >= MAX_SCREENS {
            return Err(unanswered("too many screens for other apps"));
        }
        let package = (self.start.others.as_ref())
            .and_then(|others| others.package(call.uid))
            .ok_or_else(denied)?;
        self.keep_extras(&mut intent)?;
        // The other session does not decide this alone. The authenticator here
        // must have answered that app with this same screen.
        let offered = wants == BY_SYSTEM && self.accounts.offered(call.uid, &intent);
        let mut launch = self.own_screen_launch(intent)?;
        let info = &launch.info;
        let admitted = offered
            || info.component.exported
            && (self.start.others.as_mut())
                .is_some_and(|others| others.admits(call.uid, info.permission.as_deref()));
        if !admitted {
            let name = info.component.item.name.as_deref().unwrap_or_default();
            let reason = format!("{name} is not for this app");
            return Err(Refusal::Exception(EX_SECURITY, reason));
        }
        // `ActivityRecord.getFilteredReferrer`: an app that this one could
        // not see yet stays unnamed.
        let known = self.neighbors.screens.met.contains(&call.uid);
        let seen = met
            || known
            || (self.start.others.as_mut()).is_some_and(|others| others.sees(&package));
        launch.referrer = seen.then(|| package.clone());
        if !known {
            self.neighbors.screens.met.push(call.uid);
        }
        Ok((launch, (wants != 0).then_some((package, class))))
    }

    /// Open what waits, one at a time, when no other Activity is on its way.
    pub(in super::super) fn show_screens(&mut self) {
        self.leave_screens();
        self.show_adding();
        while self.neighbors.ready && !self.neighbors.screens.over {
            let first = self.start.background && self.state == State::Attached;
            if !first && self.rest.is_none() && !self.takes_another() {
                return;
            }
            let shown = &mut self.neighbors.screens.shown;
            let Some(at) = shown.iter().position(|shown| shown.launch.is_some()) else {
                return;
            };
            if self.rest.is_some() {
                if let Err(Refusal::Exception(_, reason)) = self.wake() {
                    eprintln!("neighbors: {reason}");
                }
                return;
            }
            let Some(launch) = shown[at].launch.take() else {
                return;
            };
            let opened = if first {
                self.show_first(*launch)
            } else {
                self.visit(launch, None)
            };
            match opened {
                Ok(0) => {
                    let token = self.arriving().unwrap_or(self.handoff.node());
                    self.neighbors.screens.shown[at].token = Some(token);
                    self.tell_open(at);
                }
                other => {
                    // One that was already open got the Intent, or none could.
                    if let Err(Refusal::Exception(_, reason)) = other {
                        eprintln!("neighbors: screen: {reason}");
                    }
                    let shown = self.neighbors.screens.shown.remove(at);
                    self.end_screen(&shown);
                }
            }
        }
    }

    fn tell_open(&self, at: usize) {
        let shown = &self.neighbors.screens.shown[at];
        let mut w = Writer::default();
        w.interface(LINK).i32(shown.id as i32);
        let parcel = Parcel::new(w.bytes, Vec::new());
        if let Err(error) = self.app.send(shown.session, SCREEN_OPEN, parcel) {
            eprintln!("neighbors: screen: {error}");
        }
    }

    /// The next one that waits, for the window that the last one leaves.
    pub(in super::super) fn waiting_screen(&mut self) -> Option<Box<LaunchActivity>> {
        let shown = &mut self.neighbors.screens.shown;
        shown.iter_mut().find_map(|shown| shown.launch.take())
    }

    /// It is on its way, as the Activity that the one on top leaves for.
    pub(in super::super) fn waiting_screen_opens(&mut self) {
        let token = self.arriving();
        let shown = &mut self.neighbors.screens.shown;
        let Some(at) =
            (shown.iter()).position(|shown| shown.launch.is_none() && shown.token.is_none())
        else {
            return;
        };
        shown[at].token = token;
        self.tell_open(at);
    }

    /// Whether the window opened after its only Activity left. The session
    /// ends once it is closed.
    pub(in super::super) fn close_late_window(&mut self) -> bool {
        let Some(actions) = &mut self.start.actions else {
            return false;
        };
        if !actions.is_open() {
            return false;
        }
        self.neighbors.screens.over = true;
        if let Err(error) = actions.close() {
            eprintln!("neighbors: window: {error}");
        }
        true
    }

    /// The first Activity of a session that had none.
    fn show_first(&mut self, launch: LaunchActivity) -> Result<i32, Refusal> {
        if let Some(actions) = self.start.later_actions.take() {
            self.start.actions = Some(actions);
        }
        self.windowless = true;
        self.start.launch = launch;
        self.launch()?;
        Ok(0)
    }

    /// The ones that are gone without a result.
    fn leave_screens(&mut self) {
        let arriving = self.arriving();
        while let Some(at) = self.neighbors.screens.shown.iter().position(|shown| {
            let here = |token| {
                self.state != State::Attached
                    && (Some(token) == arriving || self.lives(Token::Node(token)))
            };
            shown.token.is_some_and(|token| !here(token))
        }) {
            let shown = self.neighbors.screens.shown.remove(at);
            self.end_screen(&shown);
        }
    }

    fn end_screen(&mut self, shown: &Shown) {
        if !shown.told {
            self.tell_screen(shown.session, shown.id, RESULT_CANCELED, None);
        }
        self.services.release(self.app, shown.session);
    }

    /// The Activity finished with this result.
    pub(in super::super) fn screen_finished(
        &mut self,
        token: u64,
        code: i32,
        data: Option<&Intent>,
    ) {
        let shown = &mut self.neighbors.screens.shown;
        let Some(shown) =
            (shown.iter_mut()).find(|shown| shown.token == Some(token) && !shown.told)
        else {
            return;
        };
        shown.told = true;
        let (session, id) = (shown.session, shown.id);
        self.tell_screen(session, id, code, data);
    }

    fn tell_screen(&self, session: u32, id: u32, code: i32, data: Option<&Intent>) {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(LINK).i32(id as i32).i32(code);
        match data {
            Some(data) => {
                w.i32(1);
                data.write_with_objects(&mut w, &mut objects, |_| false);
            }
            None => drop(w.i32(0)),
        }
        if let Err(error) = (self.app).send(session, SCREEN_DONE, Parcel::new(w.bytes, objects)) {
            eprintln!("neighbors: screen: {error}");
        }
    }

    /// Whether `token` was opened by another app, and if so whether it is the
    /// root of a task.
    pub(in super::super) fn screen_is_root(&self, token: u64) -> Option<bool> {
        self.neighbors.screens.of(token).map(|shown| shown.root)
    }

    /// The Activity of another app that waits for the result of this one.
    pub(in super::super) fn screen_caller(&self, token: u64) -> Option<(&str, &str)> {
        let (package, class) = self.neighbors.screens.of(token)?.caller.as_ref()?;
        Some((package, class))
    }
}
