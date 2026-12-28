use super::*;
use crate::android::activity::authority::captured_start;
use crate::android::package::parcel_info::ProviderInfo;
use std::{cell::RefCell, sync::Mutex};

mod accounts;
mod screens;
mod web;

const CLASS: &str = "dev.app.Clock";
const THREAD: u32 = 9;
const ROOT: u32 = 60;
const OTHER_UID: u32 = 10_100;
const BIND_CALL: u32 = 37;
const UNBIND_CALL: u32 = 39;
const PUBLISH: u32 = 40;
const AUTHORITY: &str = "dev.other.notes";
const GET_PROVIDER: u32 = 30;
const REF_PROVIDER: u32 = 32;

#[derive(Default)]
struct Recorder {
    watched: RefCell<Vec<u32>>,
    sent: RefCell<Vec<(u32, u32, Parcel)>>,
}

impl App for Recorder {
    fn watch(&self, handle: u32) -> io::Result<()> {
        // The broker takes one notice of death for each object.
        assert!(!self.watched.borrow().contains(&handle));
        self.watched.borrow_mut().push(handle);
        Ok(())
    }
    fn forget(&self, handle: u32, _died: bool) -> io::Result<()> {
        let mut watched = self.watched.borrow_mut();
        let at = watched.iter().position(|known| *known == handle).unwrap();
        watched.remove(at);
        Ok(())
    }
    fn send(&self, handle: u32, code: u32, parcel: Parcel) -> io::Result<()> {
        self.sent.borrow_mut().push((handle, code, parcel));
        Ok(())
    }
}

impl Recorder {
    fn codes(&self) -> Vec<(u32, u32)> {
        (self.sent.borrow_mut().drain(..))
            .map(|(handle, code, _)| (handle, code))
            .collect()
    }
}

/// One other app, `dev.other`, that this one sees.
#[derive(Default)]
struct World {
    reached: Arc<Mutex<Vec<String>>>,
    closed: bool,
    /// Every other app lacks the permission that is asked of it.
    refuses: bool,
    authenticators: Vec<Registered>,
    /// The device has a WebView.
    web: bool,
    /// The manifest names `dev.other`.
    sees: bool,
    /// What the next look at the installed apps finds.
    changes: Arc<Mutex<Vec<super::ChangedPackage>>>,
}

impl Others for World {
    fn authenticators(&mut self) -> io::Result<Arc<[Registered]>> {
        Ok(self.authenticators.clone().into())
    }
    fn uid(&mut self, package: &str) -> io::Result<Option<u32>> {
        Ok((package == "dev.other").then_some(OTHER_UID))
    }
    fn service(
        &mut self,
        intent: &Intent,
        holds: &dyn Fn(&str) -> bool,
    ) -> io::Result<Option<Result<String, String>>> {
        let class = &intent.component.as_ref().unwrap().1;
        Ok(match class.as_str() {
            CLASS => Some(Ok(class.clone())),
            "dev.app.Private" => Some(Err("not exported".into())),
            "dev.app.Guarded" if !holds("dev.other.USE") => Some(Err("permission".into())),
            _ => None,
        })
    }
    fn provider(
        &mut self,
        authority: &str,
        holds: &dyn Fn(&str) -> bool,
    ) -> io::Result<Option<OtherProvider>> {
        let closed = authority == "dev.other.closed" && !holds("dev.other.USE");
        Ok((closed || authority == AUTHORITY).then(|| OtherProvider {
            package: "dev.other".into(),
            uid: OTHER_UID,
            info: ProviderInfo {
                authority: Some(authority.into()),
                ..Default::default()
            },
            refusal: closed.then(|| "closed".into()),
        }))
    }
    fn installed(&mut self, package: &str) -> io::Result<Option<Other>> {
        let mut installed =
            (crate::android::package::authority::captured_packages().packages).remove(0);
        installed.manifest.package = package.into();
        installed.state.app_id = OTHER_UID as i32;
        Ok((package == "dev.other").then_some(Other {
            installed,
            requested: Vec::new(),
        }))
    }
    fn changed_packages(
        &mut self,
        folders: Option<&[std::path::PathBuf]>,
    ) -> io::Result<Vec<super::ChangedPackage>> {
        let mut changes = self.changes.lock().unwrap();
        Ok(folders.map_or(Vec::new(), |_| std::mem::take(&mut *changes)))
    }
    fn sees(&mut self, package: &str) -> bool {
        self.sees && package == "dev.other"
    }
    fn occupied(&mut self, package: &str) -> io::Result<Option<super::Occupied>> {
        let occupied = super::Occupied {
            code: 7,
            data: 5,
            cache: 3,
            external_cache: 1,
        };
        Ok((package != "dev.hidden").then_some(occupied))
    }
    fn web_provider(&mut self) -> io::Result<Option<Other>> {
        if self.web {
            return self.installed("dev.other");
        }
        Ok(None)
    }
    fn package(&self, uid: u32) -> Option<String> {
        (uid == OTHER_UID).then(|| "dev.other".into())
    }
    fn reach(&mut self, package: &str) -> io::Result<()> {
        self.reached.lock().unwrap().push(package.into());
        if self.closed {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(())
    }
    fn activity(
        &mut self,
        package: &str,
        class: &str,
        _holds: &dyn Fn(&str) -> bool,
    ) -> io::Result<Option<Result<(), String>>> {
        assert_eq!(package, "dev.other");
        Ok(match class {
            "Open" => Some(Ok(())),
            "Private" => Some(Err("not exported".into())),
            _ => None,
        })
    }
    fn ready(&mut self) {}
    fn admits(&mut self, uid: u32, permission: Option<&str>) -> bool {
        !self.refuses && uid == OTHER_UID && permission.is_none()
    }
}

fn session(recorder: &Recorder, world: World) -> ActivityAuthority<'_, Recorder> {
    let mut plan = captured_start();
    plan.others = Some(Box::new(world));
    let mut owner = ActivityAuthority::new(recorder, plan);
    owner.thread = Some(THREAD);
    owner.state = State::Resumed;
    owner.neighbors.ready = true;
    owner
}

fn intent(package: &str, class: &str) -> Intent {
    Intent {
        component: Some((package.into(), class.into())),
        content_user_hint: -2,
        ..Default::default()
    }
}

/// The word the app gets from `IActivityManager`.
fn ask(
    owner: &mut ActivityAuthority<'_, Recorder>,
    code: u32,
    body: impl FnOnce(&mut Writer, &mut Vec<u64>),
) -> i32 {
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface(ACTIVITY_MANAGER);
    body(&mut w, &mut objects);
    let reply = owner.answer(&Call {
        node: ACTIVITY_MANAGER_NODE,
        code,
        uid: owner.start.uid,
        pid: owner.start.pid,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &w.bytes,
        objects: &objects,
    });
    let mut reply = Reader::new(&reply.bytes);
    assert_eq!(reply.i32().unwrap(), 0);
    reply.i32().unwrap_or_default()
}

fn bind(owner: &mut ActivityAuthority<'_, Recorder>, target: Intent, connection: u32) -> i32 {
    let package = owner.start.bind.package_name.clone();
    ask(owner, BIND_CALL, |w, objects| {
        w.handle(objects, THREAD);
        w.null_binder();
        put_intent(w, &target);
        w.i32(-1).handle(objects, connection);
        w.i64(1).i32(-1).string(&package).i32(0);
    })
}

fn link(owner: &mut ActivityAuthority<'_, Recorder>, uid: u32, code: u32, parcel: &Parcel) {
    owner.oneway(&Call {
        node: ACTIVITY_MANAGER_NODE,
        code,
        uid,
        pid: 0,
        security_context: b"",
        parcel: &parcel.bytes,
        objects: &parcel.offsets,
    });
}

fn arrive(owner: &mut ActivityAuthority<'_, Recorder>, uid: u32, root: u32) {
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface(LINK).handle(&mut objects, root);
    link(owner, uid, ARRIVED, &Parcel::new(w.bytes, objects));
}

#[test]
fn a_receiver_of_the_package_scheme_hears_what_was_installed() {
    use super::{Change, ChangedPackage};
    let recorder = Recorder::default();
    let world = World::default();
    let changes = world.changes.clone();
    let mut owner = session(&recorder, world);
    let own = owner.start.bind.package_name.clone();
    let changed = |change| {
        *changes.lock().unwrap() = vec![ChangedPackage {
            package: "dev.other".into(),
            uid: OTHER_UID,
            change,
        }];
    };
    let actions = [
        "android.intent.action.PACKAGE_ADDED",
        "android.intent.action.PACKAGE_REPLACED",
        "android.intent.action.PACKAGE_REMOVED",
        "android.intent.action.PACKAGE_FULLY_REMOVED",
    ];
    // Nobody asks, so nobody looks.
    changed(Change::Added);
    owner.attend_packages();
    assert_eq!(changes.lock().unwrap().len(), 1);
    // Without a scheme a filter takes no Intent with data.
    for (receiver, scheme) in [(71, Some("package")), (72, None), (73, Some("file"))] {
        ask(&mut owner, 19, |w, objects| {
            w.handle(objects, THREAD);
            w.string(&own).i32(-1).i32(-1);
            w.handle(objects, receiver);
            w.i32(1).i32(actions.len() as i32);
            for action in actions {
                w.string(action);
            }
            w.i32(0);
            match scheme {
                Some(scheme) => w.i32(1).i32(1).string(scheme),
                None => w.i32(0),
            };
            for _ in 0..14 {
                w.i32(0);
            }
            w.i32(-1).i32(0).i32(4);
        });
    }
    for (change, expected) in [
        (Change::Added, &[0][..]),
        (Change::Updated, &[2, 0, 1]),
        (Change::Removed, &[2, 3]),
    ] {
        changed(change);
        owner.attend_packages();
        let sent: Vec<String> = (recorder.sent.borrow_mut().drain(..))
            .map(|(_, _, parcel)| {
                let mut r = Reader::with_objects(&parcel.bytes, &parcel.offsets);
                r.interface(crate::android::activity::bind::DESCRIPTOR).unwrap();
                assert_eq!((r.handle().unwrap(), r.i32().unwrap()), (71, 1));
                let intent = Intent::read_activity(&mut r).unwrap();
                assert_eq!(intent.uri.unwrap().1, "package:dev.other");
                let extras = intent.extras.unwrap();
                let uid = (extras.entries().unwrap().into_iter())
                    .find(|(key, _)| key == "android.intent.extra.UID");
                assert!(matches!(
                    uid.unwrap().1,
                    crate::android::binder::bundle::Extra::Integer(value) if value == OTHER_UID as i32
                ));
                intent.action.unwrap()
            })
            .collect();
        assert_eq!(sent, expected.iter().map(|at| actions[*at]).collect::<Vec<_>>());
    }
}

/// The parcels of r1: `StorageStats`, and the cause that its client throws.
#[test]
fn an_app_learns_the_size_of_itself_alone() {
    let recorder = Recorder::default();
    let world = World {
        sees: true,
        ..Default::default()
    };
    let mut owner = session(&recorder, world);
    let own = owner.start.bind.package_name.clone();
    let mut size = |code, package: Option<&str>, number: i32| {
        let mut w = Writer::default();
        w.interface(storage_stats::DESCRIPTOR).i32(-1);
        if let Some(package) = package {
            w.string(package);
        }
        w.i32(number).string(&own);
        let reply = owner.answer(&Call {
            node: STORAGE_STATS_NODE,
            code,
            uid: owner.start.uid,
            pid: owner.start.pid,
            security_context: b"",
            parcel: &w.bytes,
            objects: &[],
        });
        let mut reply = Reader::new(&reply.bytes);
        let status = reply.i32().unwrap();
        let left = reply.remaining();
        let rest = reply.take(left).unwrap().to_vec();
        (status, rest)
    };
    let expected: Vec<u8> = [1_i32.to_le_bytes().to_vec()]
        .into_iter()
        .chain([7_i64, 5, 3, 0, 0, 0, 0, 0, 0, 1].map(|n| n.to_le_bytes().to_vec()))
        .flatten()
        .collect();
    let name = own.clone();
    assert_eq!(size(7, Some(&name), 0), (0, expected.clone()));
    let uid = captured_start().uid as i32;
    assert_eq!(size(8, None, uid), (0, expected));
    // Another one that it sees, by name and by UID, and another user.
    assert_eq!(size(7, Some("dev.other"), 0).0, EX_SECURITY);
    assert_eq!(size(8, None, OTHER_UID as i32).0, EX_SECURITY);
    assert_eq!(size(8, None, OTHER_UID as i32 + 1).0, EX_SECURITY);
    assert_eq!(size(7, Some(&name), 10).0, EX_SECURITY);
    let (status, cause) = size(7, Some("dev.hidden"), 0);
    let mut cause = Reader::new(&cause);
    assert_eq!((status, cause.string().unwrap().as_str()), (-9, "dev.hidden"));
    assert_eq!(cause.i32().unwrap(), 0);
    let left = cause.remaining() as i32;
    assert_eq!(cause.i32().unwrap(), left);
    assert_eq!(cause.string().unwrap(), "android.os.ParcelableException");
    let class = "android.content.pm.PackageManager$NameNotFoundException";
    assert_eq!(cause.string().unwrap(), class);
    // The whole device is for who holds PACKAGE_USAGE_STATS.
    assert_eq!(size(9, None, 0).0, EX_SECURITY);
}

#[test]
fn another_app_is_asked_once_it_arrives_and_left_after_the_last_connection() {
    let recorder = Recorder::default();
    let world = World::default();
    let reached = world.reached.clone();
    let mut owner = session(&recorder, world);
    // Not visible, not there, not exported and without the permission.
    assert_eq!(bind(&mut owner, intent("dev.hidden", CLASS), 80), 0);
    assert_eq!(bind(&mut owner, intent("dev.other", "dev.app.Gone"), 80), 0);
    for class in ["dev.app.Private", "dev.app.Guarded"] {
        assert_eq!(bind(&mut owner, intent("dev.other", class), 80), -1);
    }
    assert!(reached.lock().unwrap().is_empty() && recorder.watched.borrow().is_empty());

    // Two connections and the same one twice bring the app in once.
    for connection in [81, 82, 81] {
        assert_eq!(bind(&mut owner, intent("dev.other", CLASS), connection), 1);
    }
    assert_eq!(*reached.lock().unwrap(), ["dev.other"]);
    assert!(recorder.codes().is_empty());
    // Only the app it waits for, and only once.
    arrive(&mut owner, OTHER_UID + 1, 61);
    assert!(recorder.codes().is_empty());
    arrive(&mut owner, OTHER_UID, ROOT);
    arrive(&mut owner, OTHER_UID, 62);
    let asked = [VISIT, BIND, BIND, BIND].map(|code| (ROOT, code));
    assert_eq!(recorder.codes(), asked);
    assert_eq!(*recorder.watched.borrow(), [81, 82, ROOT]);

    let unbind = |owner: &mut _, connection| {
        ask(owner, UNBIND_CALL, |w, objects| {
            w.handle(objects, connection)
        })
    };
    assert_eq!(unbind(&mut owner, 83), 0);
    assert_eq!(unbind(&mut owner, 81), 1);
    assert_eq!(recorder.codes(), [(ROOT, UNBIND)]);
    assert_eq!(*recorder.watched.borrow(), [82, ROOT]);
    // The holder of the last one died. Its bridge ends with the root.
    owner.died(82);
    assert!(recorder.codes().is_empty() && recorder.watched.borrow().is_empty());
    assert!(owner.neighbors.known.is_empty());
    assert_eq!(owner.attend_neighbors(), None);
}

#[test]
fn an_app_that_ends_returns_while_somebody_is_connected() {
    let recorder = Recorder::default();
    let world = World::default();
    let reached = world.reached.clone();
    let mut owner = session(&recorder, world);
    assert_eq!(bind(&mut owner, intent("dev.other", CLASS), 81), 1);
    arrive(&mut owner, OTHER_UID, ROOT);
    recorder.codes();
    owner.died(u64::from(ROOT));
    assert_eq!(owner.state, State::Resumed);
    assert_eq!(*recorder.watched.borrow(), [81]);
    let due = owner.attend_neighbors().unwrap();
    assert_eq!(reached.lock().unwrap().len(), 1);
    std::thread::sleep(due.saturating_duration_since(Instant::now()));
    owner.attend_neighbors();
    assert_eq!(reached.lock().unwrap().len(), 2);
    arrive(&mut owner, OTHER_UID, 63);
    assert_eq!(recorder.codes(), [(63, VISIT), (63, BIND)]);

    // One that never opens is given up after some tries.
    let recorder = Recorder::default();
    let world = World {
        closed: true,
        ..Default::default()
    };
    let reached = world.reached.clone();
    let mut owner = session(&recorder, world);
    assert_eq!(bind(&mut owner, intent("dev.other", CLASS), 81), 1);
    for _ in 0..MAX_RETRIES + 2 {
        for neighbor in &mut owner.neighbors.known {
            neighbor.due = neighbor.due.map(|_| Instant::now());
        }
        owner.attend_neighbors();
    }
    assert_eq!(reached.lock().unwrap().len(), MAX_RETRIES as usize + 1);
    assert_eq!(owner.attend_neighbors(), None);
}

/// `offered` is `None` for a service that is not exported.
fn provider<'a>(
    recorder: &'a Recorder,
    offered: Option<Option<&str>>,
) -> ActivityAuthority<'a, Recorder> {
    use crate::android::package::permission_decl::{test_exported, test_service};
    let mut owner = session(recorder, World::default());
    let packages = owner.start.packages.as_mut().unwrap();
    let manifest = &mut packages.packages[0].manifest;
    test_service(manifest, CLASS, "tick");
    test_exported(manifest, offered.is_some(), offered.flatten());
    owner.start.background = true;
    owner.state = State::Attached;
    owner.neighbors.ready = false;
    owner
}

fn request(owner: &ActivityAuthority<'_, Recorder>, connection: u32) -> Parcel {
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface(LINK);
    put_intent(&mut w, &intent(&owner.start.bind.package_name, CLASS));
    w.handle(&mut objects, connection);
    w.i64(1);
    Parcel::new(w.bytes, objects)
}

#[test]
fn a_session_without_a_window_serves_other_apps_and_ends_after_the_last() {
    let recorder = Recorder::default();
    let mut owner = provider(&recorder, Some(None));
    let wanted = request(&owner, 70);
    // An app of this session cannot speak for another, nor a stranger.
    let own = owner.start.uid;
    link(&mut owner, own, BIND, &wanted);
    link(&mut owner, OTHER_UID + 1, BIND, &wanted);
    assert!(recorder.codes().is_empty() && recorder.watched.borrow().is_empty());

    // What arrives before the process is ready waits for it.
    link(&mut owner, OTHER_UID, BIND, &wanted);
    assert!(recorder.codes().is_empty());
    owner.admit_neighbors();
    assert_eq!(recorder.codes(), [(THREAD, 3), (THREAD, 11)]);
    let target = intent(&owner.start.bind.package_name, CLASS);
    ask(&mut owner, PUBLISH, |w, objects| {
        push_binder(w, objects, services::FIRST_SERVICE_NODE);
        put_intent(w, &target);
        w.handle(objects, 90);
    });
    assert_eq!(recorder.codes(), [(70, 1)]);
    // The next one gets the same binder.
    let second = request(&owner, 71);
    link(&mut owner, OTHER_UID, BIND, &second);
    assert_eq!(recorder.codes(), [(71, 1)]);
    assert_eq!(owner.attend_neighbors(), None);

    // One app dies and the other goes on. The last one ends the service.
    owner.died(70);
    assert!(recorder.codes().is_empty());
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface(LINK).handle(&mut objects, 71);
    link(
        &mut owner,
        OTHER_UID,
        UNBIND,
        &Parcel::new(w.bytes, objects),
    );
    assert_eq!(recorder.codes(), [(THREAD, 12), (THREAD, 4)]);
    assert!(recorder.watched.borrow().is_empty());
    let due = owner
        .leave_when_unused_at(Instant::now(), crate::platforms::memory_pressure::PressureLevel::Normal)
        .unwrap();
    assert!(due <= Instant::now() + LINGER && owner.state == State::Attached);
    owner.neighbors.unused = Some(Instant::now());
    // The wait ends at once, so that the session sees its own end.
    assert!(
        owner
            .leave_when_unused_at(
                Instant::now(),
                crate::platforms::memory_pressure::PressureLevel::Normal
            )
            .unwrap()
            <= Instant::now()
    );
    assert_eq!(owner.state, State::Destroyed);
}

#[test]
fn a_service_behind_a_permission_or_not_exported_is_refused_here_too() {
    for offered in [None, Some(Some("dev.app.USE"))] {
        let recorder = Recorder::default();
        let mut owner = provider(&recorder, offered);
        owner.admit_neighbors();
        let wanted = request(&owner, 70);
        link(&mut owner, OTHER_UID, BIND, &wanted);
        assert!(
            recorder.codes().is_empty() && recorder.watched.borrow().is_empty(),
            "{offered:?}"
        );
    }
}

/// The whole answer of `IActivityManager`.
fn raw(
    owner: &mut ActivityAuthority<'_, Recorder>,
    code: u32,
    body: impl FnOnce(&mut Writer, &mut Vec<u64>),
) -> Parcel {
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface(ACTIVITY_MANAGER);
    body(&mut w, &mut objects);
    owner.answer(&Call {
        node: ACTIVITY_MANAGER_NODE,
        code,
        uid: owner.start.uid,
        pid: owner.start.pid,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &w.bytes,
        objects: &objects,
    })
}

fn get(owner: &mut ActivityAuthority<'_, Recorder>, authority: &str) -> (i32, i32) {
    let package = owner.start.bind.package_name.clone();
    let reply = raw(owner, GET_PROVIDER, |w, objects| {
        w.handle(objects, THREAD);
        w.string(&package).string(authority).i32(0).i32(1);
    });
    let mut reply = Reader::new(&reply.bytes);
    let exception = reply.i32().unwrap();
    (
        exception,
        if exception == 0 {
            reply.i32().unwrap()
        } else {
            0
        },
    )
}

/// The connection that the last notice carried, and whether it had a provider.
fn notice(recorder: &Recorder) -> (u64, bool) {
    let (handle, code, parcel) = recorder.sent.borrow_mut().pop().unwrap();
    assert_eq!((handle, code), (THREAD, 58));
    let live = parcel.offsets.len() == 2;
    let at = *parcel.offsets.last().unwrap() as usize;
    let node = u64::from_le_bytes(parcel.bytes[at + 8..at + 16].try_into().unwrap());
    (node, live)
}

fn answer_provider(owner: &mut ActivityAuthority<'_, Recorder>, id: i32, handle: Option<u32>) {
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface(LINK).i32(id);
    match handle {
        Some(handle) => w.handle(&mut objects, handle),
        None => w.null_binder(),
    }
    link(owner, OTHER_UID, PROVIDED, &Parcel::new(w.bytes, objects));
}

#[test]
fn a_provider_of_another_app_is_announced_when_it_opens_and_given_back() {
    let recorder = Recorder::default();
    let world = World::default();
    let reached = world.reached.clone();
    let mut owner = session(&recorder, world);
    assert_eq!(get(&mut owner, "dev.nobody"), (0, 0));
    assert_eq!(get(&mut owner, "dev.other.closed").0, EX_SECURITY);
    assert!(reached.lock().unwrap().is_empty());

    // The holder comes at once and the provider later, by a notice.
    assert_eq!(get(&mut owner, AUTHORITY), (0, 1));
    assert_eq!(*reached.lock().unwrap(), ["dev.other"]);
    assert!(recorder.codes().is_empty());
    arrive(&mut owner, OTHER_UID, ROOT);
    assert_eq!(recorder.codes(), [(ROOT, VISIT), (ROOT, PROVIDE)]);
    answer_provider(&mut owner, 1, Some(90));
    let (node, live) = notice(&recorder);
    assert!(live && providers::is_link(node));
    assert_eq!(*recorder.watched.borrow(), [ROOT, 90]);

    // Asked again, it is the same connection with one more use.
    assert_eq!(get(&mut owner, AUTHORITY), (0, 1));
    let give = |owner: &mut _, stable: i32| {
        ask(owner, REF_PROVIDER, |w, objects| {
            push_binder(w, objects, node);
            w.i32(stable).i32(0);
        })
    };
    assert_eq!(give(&mut owner, -1), 1);
    assert!(recorder.codes().is_empty());
    assert_eq!(give(&mut owner, -1), 1);
    assert_eq!(recorder.codes(), [(ROOT, UNPROVIDE)]);
    assert!(recorder.watched.borrow().is_empty() && owner.neighbors.known.is_empty());
    assert_eq!(give(&mut owner, -1), 0);

    // One the other app refuses, and one whose app ends.
    assert_eq!(get(&mut owner, AUTHORITY), (0, 1));
    arrive(&mut owner, OTHER_UID, 62);
    recorder.codes();
    answer_provider(&mut owner, 2, None);
    assert!(!notice(&recorder).1 && owner.neighbors.known.is_empty());
    assert_eq!(get(&mut owner, AUTHORITY), (0, 1));
    arrive(&mut owner, OTHER_UID, 63);
    recorder.codes();
    owner.died(63);
    // It waits while the other app is brought back, and only once.
    assert!(recorder.codes().is_empty() && recorder.watched.borrow().is_empty());
    owner.neighbors.known[0].due = Some(Instant::now());
    owner.attend_neighbors();
    arrive(&mut owner, OTHER_UID, 64);
    assert_eq!(recorder.codes(), [(64, VISIT), (64, PROVIDE)]);
    owner.died(64);
    assert!(!notice(&recorder).1 && recorder.watched.borrow().is_empty());
    assert!(owner.neighbors.known.is_empty());

    // A provider that died before its app is never given again, whether the
    // notice or the app that used it says so first.
    for noticed in [true, false] {
        assert_eq!(get(&mut owner, AUTHORITY), (0, 1));
        if owner.neighbors.known[0].root.is_none() {
            arrive(&mut owner, OTHER_UID, 65);
        }
        let id = owner.neighbors.providers.issued as i32;
        answer_provider(&mut owner, id, Some(93));
        let (node, live) = notice(&recorder);
        assert!(live);
        if noticed {
            owner.died(93);
        } else {
            ask(&mut owner, 137, |w, objects| push_binder(w, objects, node));
        }
        recorder.codes();
        assert_eq!(get(&mut owner, AUTHORITY), (0, 1));
        assert!(owner.neighbors.known[0].wanted[0].provider.is_none());
        let id = owner.neighbors.providers.issued as i32;
        if owner.neighbors.known[0].root.is_none() {
            arrive(&mut owner, OTHER_UID, 66);
        }
        answer_provider(&mut owner, id, None);
        assert!(!notice(&recorder).1 && owner.neighbors.known.is_empty());
        recorder.codes();
    }

    // One that could not open is known at once.
    assert_eq!(get(&mut owner, AUTHORITY), (0, 1));
    let mut w = Writer::default();
    w.interface(LINK);
    let failed = Parcel::new(w.bytes, Vec::new());
    link(&mut owner, OTHER_UID + 1, FAILED, &failed);
    assert!(recorder.codes().is_empty());
    link(&mut owner, OTHER_UID, FAILED, &failed);
    assert!(!notice(&recorder).1 && owner.neighbors.known.is_empty());
}

/// The manifest declares it and the main process published it.
fn offers(
    owner: &mut ActivityAuthority<'_, Recorder>,
    class: &str,
    authority: &str,
    exported: bool,
    handle: u32,
) {
    let packages = owner.start.packages.as_mut().unwrap();
    let manifest = &mut packages.packages[0].manifest;
    crate::android::package::permission_decl::test_provider(
        manifest, class, authority, exported, None,
    );
    owner.start.bind.providers.push(ProviderInfo {
        authority: Some(authority.into()),
        ..Default::default()
    });
    let place = owner.start.bind.providers.len() - 1;
    owner.providers.push((place, handle));
}

fn asks_provider(owner: &mut ActivityAuthority<'_, Recorder>, id: i32, authority: &str) {
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface(LINK).i32(id).string(authority);
    w.handle(&mut objects, 70);
    link(owner, OTHER_UID, PROVIDE, &Parcel::new(w.bytes, objects));
}

#[test]
fn another_app_waits_for_the_process_that_declares_the_provider() {
    let recorder = Recorder::default();
    let mut owner = session(&recorder, World::default());
    let packages = owner.start.packages.as_mut().unwrap();
    let manifest = &mut packages.packages[0].manifest;
    for (class, authority, exported) in [
        (".Far", "own.far", true),
        (".Closed", "own.closed", false),
    ] {
        crate::android::package::permission_decl::test_provider(
            manifest, class, authority, exported, Some(":far"),
        );
    }
    let spawned = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let count = spawned.clone();
    owner.start.spawn = Some(Box::new(move |_| {
        let made = count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(companions::StartedProcess {
            pid: 700 + made,
            elapsed_millis: 5,
            uptime_millis: 4,
        })
    }));
    let started = || spawned.load(std::sync::atomic::Ordering::Relaxed);
    let refused = || {
        let (handle, code, parcel) = recorder.sent.borrow_mut().pop().unwrap();
        assert_eq!((handle, code), (70, PROVIDED));
        parcel.offsets.is_empty()
    };
    // Neither one that is not for others nor one that is not there starts it.
    asks_provider(&mut owner, 1, "own.closed");
    assert!(refused());
    asks_provider(&mut owner, 2, "own.absent");
    assert!(refused());
    assert_eq!(started(), 0);

    // Two requests start it once, and neither has an answer until it publishes.
    asks_provider(&mut owner, 3, "own.far");
    asks_provider(&mut owner, 4, "own.far");
    assert_eq!(started(), 1);
    assert!(recorder.sent.borrow().is_empty() && owner.others_wait());
    // One gives up. The process ends before it publishes: the other one learns.
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface(LINK).i32(4).handle(&mut objects, 70);
    link(&mut owner, OTHER_UID, UNPROVIDE, &Parcel::new(w.bytes, objects));
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface(ACTIVITY_MANAGER).handle(&mut objects, 81);
    w.i64(12);
    let attached = owner.answer(&Call {
        node: ACTIVITY_MANAGER_NODE,
        code: crate::android::activity::authority::ATTACH_APPLICATION,
        uid: owner.start.uid,
        pid: 700,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        parcel: &w.bytes,
        objects: &objects,
    });
    assert_eq!(attached.bytes[..4], [0; 4]);
    recorder.sent.borrow_mut().retain(|(handle, _, _)| *handle == 70);
    owner.companion_died(81);
    assert!(refused());
    assert!(recorder.sent.borrow().is_empty());
    assert!(!owner.others_wait() && owner.neighbors.providers.leases.is_empty());
}

#[test]
fn a_provider_here_opens_to_whom_the_manifest_or_a_grant_lets_in() {
    let recorder = Recorder::default();
    let mut owner = session(&recorder, World::default());
    offers(&mut owner, ".Open", "own.open;own.alias", true, 91);
    offers(&mut owner, ".Shared", "own.shared", false, 92);
    owner.start.background = true;
    owner.state = State::Attached;
    owner.neighbors.ready = false;
    let provide = |owner: &mut _, authority: &str| {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(LINK).i32(4).string(authority);
        w.handle(&mut objects, 70);
        link(owner, OTHER_UID, PROVIDE, &Parcel::new(w.bytes, objects));
    };
    let given = || {
        let (handle, code, parcel) = recorder.sent.borrow_mut().pop().unwrap();
        assert_eq!((handle, code), (70, PROVIDED));
        !parcel.offsets.is_empty()
    };
    provide(&mut owner, "own.alias");
    assert!(recorder.sent.borrow().is_empty());
    owner.admit_neighbors();
    assert!(given());
    assert_eq!(owner.attend_neighbors(), None);
    provide(&mut owner, "own.shared");
    assert!(!given());

    let uri = |w: &mut Writer, path: &str| {
        w.i32(1).i32(1).string8(Some(path));
    };
    let grant = |owner: &mut _, code: u32, path: &str, modes: i32| {
        raw(owner, code, |w, objects| {
            w.handle(objects, THREAD);
            w.string("dev.other");
            uri(w, path);
            w.i32(modes).i32(0);
        })
        .bytes[..4]
            == [0; 4]
    };
    let check = |owner: &mut _, path: &str, modes: i32| {
        ask(owner, 53, |w, _| {
            uri(w, path);
            w.i32(-1).i32(OTHER_UID as i32).i32(modes).i32(0);
            w.null_binder();
        }) == 0
    };
    let note = "content://own.shared/notes/1";
    // Only what a provider of this app offers. The other app needs no simple
    // grant for what is open to all, and that provider has no other to give.
    assert!(grant(&mut owner, 56, "content://own.open/1", 1));
    assert!(!check(&mut owner, "content://own.open/1", 1), "nothing is kept");
    assert!(!grant(&mut owner, 56, "content://own.open/1", 0x41));
    // Nobody has this name.
    assert!(grant(&mut owner, 56, "content://dev.nobody/1", 1));
    assert!(!grant(&mut owner, 56, "content://dev.other.notes/1", 1));
    assert!(grant(&mut owner, 56, note, 1));
    assert!(check(&mut owner, note, 1) && !check(&mut owner, note, 2));
    assert!(!check(&mut owner, "content://own.shared/notes/1/text", 1));
    provide(&mut owner, "own.shared");
    assert!(given());
    assert!(grant(&mut owner, 56, "content://own.shared/notes", 0x81));
    assert!(check(&mut owner, "content://own.shared/notes/1/text", 1));
    assert!(!check(&mut owner, "content://own.shared/notes2", 1));
    // Taken back with all that is below it.
    assert!(grant(&mut owner, 57, "content://own.shared/notes", 1));
    assert!(!check(&mut owner, note, 1));
    // An app that is not installed gets nothing, and this one hears nothing.
    let absent = raw(&mut owner, 56, |w, objects| {
        w.handle(objects, THREAD);
        w.string("dev.absent");
        uri(w, "content://own.open/1");
        w.i32(0x41).i32(0);
    });
    assert_eq!(absent.bytes[..4], [0; 4]);
    owner.died(70);
    assert!(owner.attend_neighbors().is_some() && recorder.watched.borrow().is_empty());
}

#[test]
fn a_provider_learns_whose_call_it_is_and_what_the_caller_may_do() {
    use crate::android::facades::{APP_OPS_NODE, PERMISSION_CHECKER_NODE};
    let recorder = Recorder::default();
    let mut owner = session(&recorder, World::default());
    let own = owner.start.uid;
    fn source(w: &mut Writer, objects: &mut Vec<u64>, uids: &[u32]) {
        let (at, first) = (w.bytes.len(), uids[0]);
        w.i32(0).i32(-1).i32(first as i32).i32(0).string("pkg");
        w.i32(-1).handle(objects, 90);
        w.i32(-1).i32(i32::from(uids.len() > 1));
        if uids.len() > 1 {
            w.i32(1);
            source(w, objects, &uids[1..]);
        }
        let size = (w.bytes.len() - at) as i32;
        w.bytes[at..at + 4].copy_from_slice(&size.to_le_bytes());
    }
    let ask = |owner: &mut ActivityAuthority<'_, Recorder>, node, code, w: &Writer, o: &[u64]| {
        let call = Call {
            node,
            code,
            uid: owner.start.uid,
            pid: owner.start.pid,
            security_context: b"",
            parcel: &w.bytes,
            objects: o,
        };
        let reply = owner.identity_call(&call)?;
        Some(i32::from_le_bytes(reply.bytes[4..8].try_into().unwrap()))
    };
    let check = |owner: &mut _, permission: &str, uids: &[u32], from_source: i32| {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface("android.permission.IPermissionChecker");
        w.string(permission).i32(1);
        source(&mut w, &mut objects, uids);
        w.i32(-1).i32(1).i32(0).i32(from_source).i32(-1);
        ask(owner, PERMISSION_CHECKER_NODE, 1, &w, &objects)
    };
    // The world lets nobody in with a permission, and a source is not asked.
    let undefined = "dev.other.NOBODY";
    assert_eq!(check(&mut owner, undefined, &[own, OTHER_UID], 1), Some(2));
    assert_eq!(check(&mut owner, undefined, &[own], 0), Some(2));
    assert_eq!(check(&mut owner, undefined, &[own], 1), Some(0));

    let package = |owner: &mut _, uid: u32, name: &str| {
        let mut w = Writer::default();
        w.interface("com.android.internal.app.IAppOpsService");
        w.i32(uid as i32).string(name);
        ask(owner, APP_OPS_NODE, 15, &w, &[])
    };
    assert_eq!(package(&mut owner, OTHER_UID, "dev.other"), Some(0));
    assert_eq!(package(&mut owner, OTHER_UID, "dev.forged"), None);
    assert_eq!(package(&mut owner, own, "dev.other"), None);
}

#[test]
fn idle_background_neighbor_exits_immediately_under_memory_pressure() {
    use crate::platforms::memory_pressure::PressureLevel;
    let recorder = Recorder::default();
    let mut owner = session(&recorder, World::default());
    owner.start.background = true;
    owner.state = State::Attached;
    owner.neighbors.attended = true;
    let now = Instant::now();

    // Under Normal pressure, idle attended background session lingers for warm reuse.
    let due = owner.leave_when_unused_at(now, PressureLevel::Normal).unwrap();
    assert_eq!(due, now + LINGER);
    assert_eq!(owner.state, State::Attached);

    // Under Warning pressure, an idle attended background session exits immediately.
    let due = owner.leave_when_unused_at(now, PressureLevel::Warning).unwrap();
    assert_eq!(due, now);
    assert_eq!(owner.state, State::Destroyed);

    // Under Critical pressure, exits immediately too.
    owner.state = State::Attached;
    owner.neighbors.unused = Some(now + LINGER);
    let due = owner.leave_when_unused_at(now, PressureLevel::Critical).unwrap();
    assert_eq!(due, now);
    assert_eq!(owner.state, State::Destroyed);

    // Active provider lease keeps the session alive even under Critical pressure.
    let mut active = session(&recorder, World::default());
    offers(&mut active, ".Open", "own.open", true, 91);
    active.start.background = true;
    active.state = State::Attached;
    active.neighbors.ready = true;
    active.neighbors.attended = true;
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface(LINK).i32(4).string("own.open");
    w.handle(&mut objects, 70);
    link(&mut active, OTHER_UID, PROVIDE, &Parcel::new(w.bytes, objects));
    assert!(!active.neighbors.providers.leases.is_empty());
    assert_eq!(
        active.leave_when_unused_at(now, PressureLevel::Critical),
        None
    );
    assert_eq!(active.state, State::Attached);
}
