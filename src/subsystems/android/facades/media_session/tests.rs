use super::*;
use crate::android::activity::authority::FIRST_SENDER_NODE;
use std::cell::RefCell;

const PACKAGE: &str = "org.example.player";
const PLAYER: u32 = 21;
const LISTENER: u32 = 22;

#[derive(Default)]
struct Recorder {
    forgotten: RefCell<Vec<(u32, bool)>>,
    sent: RefCell<Vec<(u32, u32, Parcel)>>,
}

impl App for Recorder {
    fn watch(&self, _handle: u32) -> io::Result<()> {
        Ok(())
    }
    fn forget(&self, handle: u32, died: bool) -> io::Result<()> {
        self.forgotten.borrow_mut().push((handle, died));
        Ok(())
    }
    fn send(&self, handle: u32, code: u32, parcel: Parcel) -> io::Result<()> {
        self.sent.borrow_mut().push((handle, code, parcel));
        Ok(())
    }
}

struct Player<'a> {
    facades: Facades<'a, Recorder>,
}

impl<'a> Player<'a> {
    fn new(app: &'a Recorder) -> Self {
        Self {
            facades: Facades::new(app, 420, Profile::default()),
        }
    }

    fn send(
        &mut self,
        node: u64,
        code: u32,
        write: impl FnOnce(&mut Writer, &mut Vec<u64>),
    ) -> Parcel {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        match descriptor(node) {
            Some("") => {}
            Some(name) => drop(w.interface(name)),
            None => drop(w.interface(DESCRIPTOR)),
        }
        write(&mut w, &mut objects);
        let call = Call {
            node,
            pid: 77,
            security_context: b"",
            code,
            uid: 10009,
            parcel: &w.bytes,
            objects: &objects,
        };
        self.facades.answer(PACKAGE, None, &call)
    }

    /// A new session and its controller.
    fn create(&mut self) -> (u64, u64) {
        let reply = self.send(MEDIA_SESSION_NODE, CREATE_SESSION, |w, objects| {
            w.string(PACKAGE);
            w.handle(objects, PLAYER);
            w.string("tag").i32(0).i32(0);
        });
        let session = node(&reply);
        let control = node(&self.send(session, GET_CONTROLLER, |_, _| {}));
        (session, control)
    }

    fn listen(&mut self, control: u64) -> Parcel {
        self.send(control, REGISTER_CALLBACK, |w, objects| {
            w.string(PACKAGE);
            w.handle(objects, LISTENER);
        })
    }
}

/// The binder of this service that a reply brings.
fn node(reply: &Parcel) -> u64 {
    assert_eq!(
        (reply.bytes[..4].to_vec(), &reply.offsets[..]),
        (vec![0; 4], &[4][..])
    );
    u64::from_le_bytes(reply.bytes[12..20].try_into().unwrap())
}

fn state(w: &mut Writer, state: i32, position: i64, updated: i64) {
    w.i32(1).i32(state).i64(position).i32(1f32.to_bits() as i32);
    w.i64(updated).i64(0).i64(0).i32(0).i64(-1);
    w.i32(1).i32(-1).i32(-1);
}

#[test]
fn a_controller_follows_the_player_and_asks_it() {
    let app = Recorder::default();
    let mut player = Player::new(&app);
    let (session, control) = player.create();
    assert_ne!(session, control);
    // The same binder every time, which is what makes two tokens equal.
    assert_eq!(
        node(&player.send(session, GET_CONTROLLER, |_, _| {})),
        control
    );
    let empty = player.send(control, GET_PLAYBACK_STATE, |_, _| {});
    assert_eq!(empty.bytes, [0; 8]);
    assert_eq!(player.listen(control).bytes, [0; 4]);
    let now = alarm::Now::read().unwrap().elapsed;
    player.send(session, SET_PLAYBACK_STATE, |w, _| {
        state(w, 3, 1_000, now - 500)
    });
    let (to, code, parcel) = app.sent.borrow_mut().pop().unwrap();
    assert_eq!((to, code), (LISTENER, ON_PLAYBACK_STATE_CHANGED));
    let mut told = Reader::new(&parcel.bytes);
    told.interface(CONTROLLER_CALLBACK).unwrap();
    assert_eq!((told.i32().unwrap(), told.i32().unwrap()), (1, 3));
    // A playing session moves on without a word from the player.
    let position = |player: &mut Player<'_>| {
        let reply = player.send(control, GET_PLAYBACK_STATE, |_, _| {});
        let mut read = Reader::new(&reply.bytes);
        assert_eq!((read.i32().unwrap(), read.i32().unwrap()), (0, 1));
        read.i32().unwrap();
        read.i64().unwrap()
    };
    assert!((1_500..60_000).contains(&position(&mut player)));
    player.send(session, SET_PLAYBACK_STATE, |w, _| {
        state(w, 2, 1_000, now - 500)
    });
    assert_eq!(position(&mut player), 1_000);
    app.sent.borrow_mut().clear();
    // seekTo reaches the player as onSeekTo, in the name of the caller.
    player.send(control, 28, |w, _| {
        w.string(PACKAGE).i64(42);
    });
    let (to, code, parcel) = app.sent.borrow_mut().pop().unwrap();
    assert_eq!((to, code), (PLAYER, 19));
    let mut asked = Reader::new(&parcel.bytes);
    asked.interface(SESSION_CALLBACK).unwrap();
    assert_eq!(asked.string().unwrap(), PACKAGE);
    assert_eq!((asked.i32().unwrap(), asked.i32().unwrap()), (77, 10009));
    assert_eq!(asked.i64().unwrap(), 42);
    // Another name is refused and reaches nobody.
    let refused = player.send(control, 17, |w, _| {
        w.string("org.example.other");
    });
    assert_eq!(refused.bytes[..4], EX_SECURITY.to_le_bytes());
    assert!(app.sent.borrow().is_empty());
}

#[test]
fn a_queue_comes_in_parts_and_is_read_at_once() {
    let app = Recorder::default();
    let mut player = Player::new(&app);
    let (session, control) = player.create();
    let binder = node(&player.send(session, GET_BINDER_FOR_SET_QUEUE, |_, _| {}));
    let item = |w: &mut Writer, id: i64| {
        w.i32(1).string(QUEUE_ITEM).i64(id);
    };
    player.send(binder, SEND_LIST, |w, _| {
        w.i32(3);
        item(w, 1);
        item(w, 2);
        w.i32(0);
    });
    assert_eq!(player.send(control, GET_QUEUE, |_, _| {}).bytes, [0; 8]);
    player.send(binder, SEND_LIST, |w, _| item(w, 3));
    let reply = player.send(control, GET_QUEUE, |_, _| {});
    let mut read = Reader::new(&reply.bytes);
    for word in [0, 1, 3] {
        assert_eq!(read.i32().unwrap(), word);
    }
    assert_eq!(read.string().unwrap(), QUEUE_ITEM);
    for id in 1..=3 {
        assert_eq!((read.i32().unwrap(), read.i64().unwrap()), (1, id));
    }
    assert!(read.is_empty());
}

#[test]
fn metadata_loses_only_its_pictures() {
    let app = Recorder::default();
    let mut player = Player::new(&app);
    let (session, control) = player.create();
    let title = |w: &mut Writer| {
        w.string("title").i32(10).i32(1).string8(Some("Clip"));
    };
    let bundle = |entries: i32, body: &Writer| {
        let mut w = Writer::default();
        w.i32(1).i32(body.bytes.len() as i32 + 4).i32(0x4c44_4e42);
        w.i32(entries).bytes.extend_from_slice(&body.bytes);
        w.i32(320);
        w.bytes
    };
    let mut art = Writer::default();
    art.string("android.graphics.Bitmap").i64(0).i64(0);
    let mut both = Writer::default();
    both.string("art").i32(4).i32(art.bytes.len() as i32);
    both.bytes.extend(art.bytes);
    title(&mut both);
    player.send(session, SET_METADATA, |w, _| {
        w.bytes.extend(bundle(2, &both));
        w.i64(5_000).i32(-1);
    });
    let mut only = Writer::default();
    title(&mut only);
    let reply = player.send(control, GET_METADATA, |_, _| {});
    assert_eq!(reply.bytes[4..], bundle(1, &only));
}

#[test]
fn an_ended_session_says_so_and_lets_everyone_go() {
    let app = Recorder::default();
    let mut player = Player::new(&app);
    let (session, control) = player.create();
    player.listen(control);
    player.send(session, DESTROY_SESSION, |_, _| {});
    let (to, code, _) = app.sent.borrow_mut().pop().unwrap();
    assert_eq!((to, code), (LISTENER, ON_SESSION_DESTROYED));
    assert_eq!(
        *app.forgotten.borrow(),
        [(PLAYER, false), (LISTENER, false)]
    );
    // play() asks nobody, and what comes late is not an error.
    let late = player.send(control, 17, |w, _| {
        w.string(PACKAGE);
    });
    assert_eq!(late.bytes, [0; 4]);
    assert!(app.sent.borrow().is_empty());
    // A player that dies ends its session too.
    player.create();
    player.facades.died(PLAYER.into());
    assert_eq!(app.forgotten.borrow().last(), Some(&(PLAYER, true)));
    assert!(player.facades.release().is_ok());
    assert_eq!(app.forgotten.borrow().len(), 3);
}

#[test]
fn an_app_sees_only_its_own_sessions() {
    let app = Recorder::default();
    let mut player = Player::new(&app);
    let others = player.send(MEDIA_SESSION_NODE, GET_SESSIONS, |w, _| {
        w.i32(0).i32(0);
    });
    assert_eq!(others.bytes[..4], EX_SECURITY.to_le_bytes());
    // No such session yet, and a sender is not one.
    for node in [FIRST_NODE, FIRST_SENDER_NODE] {
        let reply = player.send(node, GET_CONTROLLER, |_, _| {});
        assert_eq!(reply.bytes, UNKNOWN_TRANSACTION.to_le_bytes());
    }
}
