//! A screen of another app, seen by the session that asks and by the one that
//! has it.
use super::{super::super::tests::calculator_plan, *};
use crate::android::activity::{authority::handoff::*, transaction};
use crate::android::binder::bundle::{Extra, PrivateExtras};

const OPEN: &str = "Open";

fn asker(recorder: &Recorder) -> ActivityAuthority<'_, Recorder> {
    let mut owner = session(recorder, World::default());
    owner.window_drawn = true;
    owner
}

/// A session without a window of an app with one screen for everybody.
fn holder(recorder: &Recorder) -> ActivityAuthority<'_, Recorder> {
    let mut plan = calculator_plan();
    plan.others = Some(Box::new(World::default()));
    plan.background = true;
    let mut owner = ActivityAuthority::new(recorder, plan);
    owner.thread = Some(THREAD);
    owner.state = State::Attached;
    owner.neighbors.ready = true;
    owner
}

/// The Activity that the launcher opens is always exported.
fn exported(owner: &ActivityAuthority<'_, Recorder>) -> Intent {
    let info = &owner.start.launch.info.component.item;
    intent(
        info.package_name.as_deref().unwrap(),
        info.name.as_deref().unwrap(),
    )
}

fn carried(recorder: &Recorder, code: u32) -> Parcel {
    let sent = std::mem::take(&mut *recorder.sent.borrow_mut());
    let mut found = sent.into_iter().filter(|(_, sent, _)| *sent == code);
    let (.., parcel) = found.next().expect("nothing was sent");
    assert!(found.next().is_none());
    parcel
}

/// What the asking session writes, with the session as handle `session`.
fn request(id: i32, target: &Intent, wants: impl Into<i32>, session: u32) -> Parcel {
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface(LINK).i32(id);
    w.handle(&mut objects, session);
    w.string("dev.other.Main").i32(wants.into()).i32(0);
    put_intent(&mut w, target);
    Parcel::new(w.bytes, objects)
}

/// The same, from an app that this one opened a screen for in the past.
fn request_again(id: i32, target: &Intent, met: i32) -> Parcel {
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface(LINK).i32(id);
    w.handle(&mut objects, 71);
    w.string("dev.other.Main").i32(1).i32(met);
    put_intent(&mut w, target);
    Parcel::new(w.bytes, objects)
}

/// The transactions that the app received, without what comes between them.
fn items(recorder: &Recorder) -> Vec<Item> {
    (recorder.sent.borrow_mut().drain(..))
        .filter(|(_, code, _)| *code == transaction::SCHEDULE_TRANSACTION)
        .flat_map(|(.., parcel)| transaction::read_schedule(&parcel.bytes).unwrap())
        .collect()
}

/// The results that the other session was told: its number, code and action.
fn told(recorder: &Recorder) -> Vec<(i32, i32, Option<String>)> {
    let sent = std::mem::take(&mut *recorder.sent.borrow_mut());
    (sent.iter().filter(|(_, code, _)| *code == SCREEN_DONE))
        .map(|(_, _, parcel)| {
            let mut r = Reader::with_objects(&parcel.bytes, &parcel.offsets);
            r.interface(LINK).unwrap();
            let (id, code, data) = (r.i32().unwrap(), r.i32().unwrap(), r.i32().unwrap());
            let data = (data == 1).then(|| Intent::read_activity(&mut r).unwrap());
            (id, code, data.and_then(|data| data.action))
        })
        .collect()
}

fn answer(id: i32, code: i32) -> Parcel {
    let mut w = Writer::default();
    w.interface(LINK).i32(id).i32(code).i32(1);
    Intent {
        action: Some("answered".into()),
        content_user_hint: -2,
        ..Default::default()
    }
    .write(&mut w);
    Parcel::new(w.bytes, Vec::new())
}

fn results(recorder: &Recorder) -> Vec<(i32, i32, bool)> {
    (items(recorder).into_iter())
        .filter_map(|item| match item {
            Item::Result { result, .. } => {
                Some((result.request, result.code, result.data.is_some()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_app_that_asks_hears_the_result_of_its_own_request() {
    let recorder = Recorder::default();
    let mut owner = asker(&recorder);
    let mut target = intent("dev.other", OPEN);
    target.extras = Some(
        PrivateExtras::default()
            .with(&[], &[("a", Extra::Integer(1))])
            .unwrap(),
    );
    assert_eq!(owner.open_other(target, Some(7)).ok(), Some(0));
    // It waits for the other session, and this Activity goes on.
    assert!(recorder.codes().is_empty() && owner.state == State::Resumed);
    arrive(&mut owner, OTHER_UID, ROOT);
    let sent = carried(&recorder, SCREEN);
    let mut r = Reader::with_objects(&sent.bytes, &sent.offsets);
    r.interface(LINK).unwrap();
    let id = r.i32().unwrap();
    assert_eq!(
        r.nullable_local_binder().unwrap(),
        Some(ACTIVITY_MANAGER_NODE)
    );
    r.string().unwrap();
    let mut next = || r.i32().unwrap();
    assert_eq!([next(), next(), next()], [1, 0, 1], "for a result, not met");
    let named = Intent::read_activity(&mut r).unwrap();
    assert_eq!(named.component.unwrap().1, OPEN);
    assert_eq!(named.extras.unwrap().entries().unwrap().len(), 1);

    // Neither another number nor another app answers it.
    link(&mut owner, OTHER_UID, SCREEN_DONE, &answer(id + 1, 42));
    link(&mut owner, OTHER_UID + 1, SCREEN_DONE, &answer(id, 42));
    assert!(results(&recorder).is_empty());
    link(&mut owner, OTHER_UID, SCREEN_DONE, &answer(id, 42));
    assert_eq!(results(&recorder), [(7, 42, true)]);
    assert!(owner.neighbors.known.is_empty() && recorder.watched.borrow().is_empty());
    link(&mut owner, OTHER_UID, SCREEN_DONE, &answer(id, 42));
    assert!(results(&recorder).is_empty(), "answered twice");
}

#[test]
fn a_screen_that_android_refuses_opens_nothing() {
    let recorder = Recorder::default();
    let mut owner = asker(&recorder);
    let mut open = |package: &str, class: &str| match owner.open_other(intent(package, class), None)
    {
        Ok(code) => code,
        Err(Refusal::Exception(code, _)) => code,
    };
    assert_eq!(open("dev.other", "Private"), EX_SECURITY);
    assert_eq!(open("dev.other", "Absent"), START_CLASS_NOT_FOUND);
    assert_eq!(open("dev.hidden", OPEN), START_CLASS_NOT_FOUND);
    assert!(owner.neighbors.known.is_empty() && recorder.codes().is_empty());
}

#[test]
fn a_lost_screen_and_one_in_a_new_task_are_cancelled() {
    let recorder = Recorder::default();
    let mut owner = asker(&recorder);
    owner.open_other(intent("dev.other", OPEN), Some(3)).ok();
    arrive(&mut owner, OTHER_UID, ROOT);
    recorder.codes();
    // A session that was leaving did not open it, so the next one is asked.
    owner.died(ROOT.into());
    assert!(results(&recorder).is_empty());
    arrive(&mut owner, OTHER_UID, ROOT);
    carried(&recorder, SCREEN);
    let mut open = Writer::default();
    open.interface(LINK).i32(1);
    let open = Parcel::new(open.bytes, Vec::new());
    link(&mut owner, OTHER_UID, SCREEN_OPEN, &open);
    owner.died(ROOT.into());
    assert_eq!(results(&recorder), [(3, 0, false)]);
    // The result comes at once, and the screen is still asked for.
    let mut target = intent("dev.other", OPEN);
    target.flags = NEW_TASK;
    owner.open_other(target, Some(4)).ok();
    assert_eq!(results(&recorder), [(4, 0, false)]);
    arrive(&mut owner, OTHER_UID, ROOT);
    carried(&recorder, SCREEN);
    link(&mut owner, OTHER_UID, SCREEN_DONE, &answer(2, 42));
    assert!(results(&recorder).is_empty());
}

#[test]
fn the_app_that_has_the_screen_opens_it_and_tells_the_result() {
    let recorder = Recorder::default();
    let mut owner = holder(&recorder);
    let target = exported(&owner);
    for turn in 1..=2 {
        // The first time the app that asks is not known here.
        link(
            &mut owner,
            OTHER_UID,
            SCREEN,
            &request(turn, &target, true, 71),
        );
        assert_eq!(owner.state, State::Resumed);
        let sent = items(&recorder);
        let [Item::Launch(launch), Item::Resume { .. }, ..] = sent.as_slice() else {
            panic!("not opened: {sent:?}")
        };
        assert_eq!(
            launch.referrer.as_deref(),
            (turn == 2).then_some("dev.other")
        );
        let token = owner.handoff.node();
        assert_eq!(
            owner.screen_caller(token),
            Some(("dev.other", "dev.other.Main"))
        );
        assert!(!owner.is_root(token));
        assert_eq!(
            owner.leave_when_unused_at(
                Instant::now(),
                crate::platforms::memory_pressure::PressureLevel::Critical
            ),
            None
        );

        let (mut w, mut objects) = (Writer::default(), Vec::new());
        push_binder(&mut w, &mut objects, token);
        w.i32(42).i32(1);
        Intent {
            action: Some("answered".into()),
            content_user_hint: -2,
            ..Default::default()
        }
        .write(&mut w);
        w.i32(0);
        let call = Call {
            node: CONTROLLER_NODE,
            code: FINISH_ACTIVITY,
            uid: owner.start.uid,
            pid: owner.start.pid,
            security_context: b"",
            parcel: &w.bytes,
            objects: &objects,
        };
        let mut r = Reader::with_objects(&w.bytes, &objects);
        owner.finish_activity(&call, &mut r).ok().unwrap();
        assert_eq!(told(&recorder), [(turn, 42, Some("answered".into()))]);

        // It never drew, so there is no window to wait for, and the session
        // goes back to serving other apps.
        assert_eq!(owner.state, State::Pausing);
        owner.paused().ok().unwrap();
        assert_eq!(owner.state, State::Destroying);
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        push_binder(&mut w, &mut objects, token);
        let call = Call {
            parcel: &w.bytes,
            objects: &objects,
            ..call
        };
        let mut r = Reader::with_objects(&w.bytes, &objects);
        assert!(owner.destroyed(&call, &mut r));
        assert_eq!(owner.state, State::Attached);
        owner.show_screens();
        assert!(told(&recorder).is_empty(), "told once");
        assert!(recorder.watched.borrow().is_empty());
    }
}

#[test]
fn a_screen_for_nobody_else_is_refused_by_the_app_that_has_it() {
    let recorder = Recorder::default();
    let mut owner = holder(&recorder);
    let package = owner.start.bind.package_name.clone();
    let private = intent(&package, "org.fossify.commons.activities.AboutActivity");
    let absent = intent(&package, "org.fossify.math.activities.Absent");
    let elsewhere = intent("dev.third", OPEN);
    // The authenticator offered another screen, and this one to another app.
    owner.accounts.offer(OTHER_UID, &exported(&owner));
    owner.accounts.offer(OTHER_UID + 1, &private);
    for (target, wants) in [
        (&private, 1),
        // Whoever says that it is the system does not decide it.
        (&private, 2),
        (&absent, 2),
        (&elsewhere, 1),
    ] {
        link(
            &mut owner,
            OTHER_UID,
            SCREEN,
            &request(5, target, wants, 71),
        );
        assert_eq!(told(&recorder), [(5, 0, None)], "{target:?}");
        assert_eq!(owner.state, State::Attached);
        assert!(owner.neighbors.screens.is_empty() && recorder.watched.borrow().is_empty());
    }
    // It is open to all, but the app that asks lacks its permission.
    let target = exported(&owner);
    owner.start.others = Some(Box::new(World {
        refuses: true,
        ..Default::default()
    }));
    link(
        &mut owner,
        OTHER_UID,
        SCREEN,
        &request(5, &target, true, 71),
    );
    assert_eq!(told(&recorder), [(5, 0, None)]);
    assert_eq!(owner.state, State::Attached);
    owner.start.others = Some(Box::new(World::default()));
    // One UID that is no app here.
    link(
        &mut owner,
        OTHER_UID + 1,
        SCREEN,
        &request(6, &target, true, 71),
    );
    assert_eq!(owner.state, State::Attached);
}

#[test]
fn a_second_screen_waits_for_the_first_and_the_rest_are_limited() {
    let recorder = Recorder::default();
    let mut owner = holder(&recorder);
    owner.neighbors.ready = false;
    let mut target = exported(&owner);
    target.flags = NEW_TASK;
    for id in 0..9 {
        link(
            &mut owner,
            OTHER_UID,
            SCREEN,
            &request(id, &target, false, 71),
        );
    }
    assert_eq!(owner.state, State::Attached, "the process is not ready");
    assert_eq!(told(&recorder), [(8, 0, None)]);
    owner.admit_neighbors();
    let opened = |recorder: &Recorder| {
        (items(recorder).iter())
            .filter(|item| matches!(item, Item::Launch(_)))
            .count()
    };
    assert_eq!(opened(&recorder), 1);
    let token = owner.handoff.node();
    assert!(owner.is_root(token) && owner.screen_caller(token).is_none());
    owner.show_screens();
    assert_eq!(opened(&recorder), 0, "the first one did not draw yet");
    // The app that asked ends, and what waited goes with it.
    owner.died(71);
    assert!(owner.neighbors.screens.is_empty());
}

#[test]
fn a_private_screen_opens_for_the_app_that_the_authenticator_offered_it_to() {
    let recorder = Recorder::default();
    let mut owner = holder(&recorder);
    let package = owner.start.bind.package_name.clone();
    let private = intent(&package, "org.fossify.commons.activities.AboutActivity");
    owner.accounts.offer(OTHER_UID, &private);
    link(&mut owner, OTHER_UID, SCREEN, &request(5, &private, 2, 71));
    assert!(told(&recorder).is_empty(), "it is not refused");
    assert_ne!(owner.state, State::Attached);
    // Offered to the list of accounts, and not to the app itself.
    let recorder = Recorder::default();
    let mut owner = holder(&recorder);
    owner.accounts.offer(OTHER_UID, &private);
    link(&mut owner, OTHER_UID, SCREEN, &request(5, &private, 1, 71));
    assert_eq!(told(&recorder), [(5, 0, None)]);
}

/// The session that had the screen ends with its window, and the next one was
/// never asked. Android names the app that asks from its second screen on.
#[test]
fn an_app_that_was_opened_before_is_named_in_a_new_session() {
    let recorder = Recorder::default();
    let mut owner = asker(&recorder);
    let mut met = Vec::new();
    for turn in 1..=3 {
        owner.open_other(intent("dev.other", OPEN), Some(3)).ok();
        arrive(&mut owner, OTHER_UID, ROOT);
        let sent = carried(&recorder, SCREEN);
        let mut r = Reader::with_objects(&sent.bytes, &sent.offsets);
        r.interface(LINK).unwrap();
        r.i32().unwrap();
        r.nullable_local_binder().unwrap();
        r.string().unwrap();
        r.i32().unwrap();
        met.push(r.i32().unwrap());
        if turn > 1 {
            let mut open = Writer::default();
            open.interface(LINK).i32(turn);
            let open = Parcel::new(open.bytes, Vec::new());
            link(&mut owner, OTHER_UID, SCREEN_OPEN, &open);
        }
        link(&mut owner, OTHER_UID, SCREEN_DONE, &answer(turn, 0));
        assert!(owner.neighbors.known.is_empty());
    }
    assert_eq!(met, [0, 0, 1], "one that never opened does not count");

    let name = |met| {
        let recorder = Recorder::default();
        let mut owner = holder(&recorder);
        let target = exported(&owner);
        link(&mut owner, OTHER_UID, SCREEN, &request_again(1, &target, met));
        items(&recorder).into_iter().find_map(|item| match item {
            Item::Launch(launch) => Some(launch.referrer),
            _ => None,
        })
    };
    assert_eq!(name(1), Some(Some("dev.other".into())));
    assert_eq!(name(0), Some(None));
    assert_eq!(name(2), None, "no such word");
}

/// `holder` before its first process attached, and how often it was let go.
fn resting<'a>(
    recorder: &'a Recorder,
    apart: bool,
) -> (
    ActivityAuthority<'a, Recorder>,
    std::sync::Arc<std::sync::atomic::AtomicU32>,
) {
    let mut owner = holder(recorder);
    owner.thread = None;
    owner.state = State::Starting;
    owner.neighbors.ready = false;
    owner.start.bind.providers.clear();
    owner.start.spawn = Some(Box::new(|_| Err(io::ErrorKind::Unsupported.into())));
    let woken = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let count = woken.clone();
    owner.start.wake = Some(Box::new(move || {
        count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    }));
    // As an app that puts its first screen outside its default process. The
    // manifest of the fixture does not, so this lasts for the decision only.
    let declared = owner.start.bind.info.process_name.clone();
    if apart {
        owner.start.bind.info.process_name = Some("dev.app.rest".into());
    }
    owner.wake_or_rest().unwrap();
    owner.start.bind.info.process_name = declared;
    (owner, woken)
}

#[test]
fn the_process_of_the_screen_starts_with_the_first_thing_that_needs_it() {
    let recorder = Recorder::default();
    let (mut owner, woken) = resting(&recorder, true);
    let woken = || woken.load(std::sync::atomic::Ordering::Relaxed);
    let process = owner.start.bind.process_name.clone();
    assert!(owner.asleep() && owner.bound() && owner.neighbors.ready);
    assert_eq!(woken(), 0);
    // Another process of the app changes nothing.
    assert!(owner.ensure_process("dev.app:far").is_err());
    assert_eq!(woken(), 0);

    let mut target = exported(&owner);
    target.flags = NEW_TASK;
    link(&mut owner, OTHER_UID, SCREEN, &request(1, &target, false, 71));
    owner.ensure_process(&process).unwrap();
    assert_eq!((woken(), owner.asleep()), (1, false), "once");
    let parcel = || Parcel::new(vec![1], Vec::new());
    owner.send_in(&process, 900, parcel()).unwrap();
    owner.send_in(&process, 901, parcel()).unwrap();
    // It attached, and what waits still waits for the end of its start.
    owner.thread = Some(THREAD);
    owner.state = State::Attached;
    owner.show_screens();
    assert_eq!(recorder.codes(), []);
    assert!(owner.rested().unwrap() && !owner.rested().unwrap());
    owner.show_screens();
    let codes = recorder.codes();
    assert_eq!(codes[..2], [(THREAD, 900), (THREAD, 901)]);
    assert!(codes.len() > 2, "the screen opens after what came before it");
    assert_eq!(woken(), 1);
}

#[test]
fn a_process_that_holds_the_rest_of_the_app_does_not_wait() {
    let recorder = Recorder::default();
    let (owner, woken) = resting(&recorder, false);
    assert_eq!(woken.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert!(!owner.asleep() && !owner.bound() && !owner.neighbors.ready);
}

#[test]
fn a_session_ends_without_the_process_that_nobody_needed() {
    let recorder = Recorder::default();
    let (mut owner, woken) = resting(&recorder, true);
    let now = Instant::now();
    let normal = crate::platforms::memory_pressure::PressureLevel::Normal;
    assert!(owner.leave_when_unused_at(now, normal).unwrap() > now);
    owner.finish().unwrap();
    assert_eq!(owner.state, State::Destroyed);
    assert_eq!(woken.load(std::sync::atomic::Ordering::Relaxed), 0);
    assert!(recorder.codes().is_empty());
}
