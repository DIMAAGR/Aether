use super::*;
use std::cell::RefCell;

const PACKAGE: &str = "org.example.player";
const TOKEN: u32 = 31;
const FOCUS: u32 = 32;

#[derive(Default)]
struct Recorder {
    watched: RefCell<Vec<u32>>,
    forgotten: RefCell<Vec<(u32, bool)>>,
    changes: RefCell<Vec<(i32, String)>>,
}

impl App for Recorder {
    fn watch(&self, handle: u32) -> io::Result<()> {
        self.watched.borrow_mut().push(handle);
        Ok(())
    }
    fn forget(&self, handle: u32, died: bool) -> io::Result<()> {
        self.forgotten.borrow_mut().push((handle, died));
        Ok(())
    }
    fn send(&self, handle: u32, code: u32, parcel: Parcel) -> io::Result<()> {
        assert_eq!((handle, code), (FOCUS, DISPATCH_FOCUS_CHANGE));
        let mut read = Reader::new(&parcel.bytes);
        read.interface(DISPATCHER)?;
        let change = (read.i32()?, read.string()?);
        self.changes.borrow_mut().push(change);
        Ok(())
    }
}

fn send<'a>(
    facades: &mut Facades<'a, Recorder>,
    code: u32,
    write: impl FnOnce(&mut Writer, &mut Vec<u64>),
) -> Vec<i32> {
    let (mut w, mut objects) = (Writer::default(), Vec::new());
    w.interface(DESCRIPTOR);
    write(&mut w, &mut objects);
    let call = Call {
        node: AUDIO_NODE,
        pid: 77,
        security_context: b"",
        code,
        uid: 10009,
        parcel: &w.bytes,
        objects: &objects,
    };
    assert_eq!(facades.reply_flags(AUDIO_NODE, code), 0);
    (facades.answer(PACKAGE, None, &call).bytes)
        .chunks_exact(4)
        .map(|word| i32::from_le_bytes([word[0], word[1], word[2], word[3]]))
        .collect()
}

fn focus(facades: &mut Facades<'_, Recorder>, client: &str, gain: i32) -> Vec<i32> {
    send(facades, REQUEST_FOCUS, |w, objects| {
        w.i32(1).i32(1).i32(3).i32(-1).i32(0).i32(0).i32(0);
        w.i32(NULL_BUNDLE).i32(gain);
        w.handle(objects, TOKEN);
        w.handle(objects, FOCUS);
        w.string(client).string(PACKAGE).i32(-1).i32(0);
        w.null_binder();
        w.i32(35);
    })
}

#[test]
fn a_volume_is_kept_and_stays_in_the_range_of_its_stream() {
    let app = Recorder::default();
    let mut facades = Facades::new(&app, 420, Profile::default());
    let mut get = |code, stream: i32| {
        send(&mut facades, code, |w, _| {
            w.i32(stream);
        })
    };
    assert_eq!(get(GET_VOLUME, 3), [0, 5]);
    assert_eq!(get(GET_MAX_VOLUME, 3), [0, 15]);
    assert_eq!(get(GET_MIN_VOLUME, 4), [0, 1]);
    assert_eq!(get(GET_VOLUME, 12)[0], EX_ILLEGAL_ARGUMENT);
    let mut change = |code, stream: i32, value: i32| {
        send(&mut facades, code, |w, _| {
            w.i32(stream).i32(value).i32(0).string(PACKAGE).i32(-1);
        });
        send(&mut facades, GET_VOLUME, |w, _| {
            w.i32(stream);
        })[1]
    };
    assert_eq!(change(SET_VOLUME_WITH_ATTRIBUTION, 3, 40), 15);
    assert_eq!(change(ADJUST_VOLUME_WITH_ATTRIBUTION, 3, -1), 14);
    assert_eq!(change(ADJUST_VOLUME_WITH_ATTRIBUTION, 3, -100), 0);
    assert_eq!(change(ADJUST_VOLUME_WITH_ATTRIBUTION, 3, 100), 14);
    // The assistant follows the music, and an alarm is never silent.
    assert_eq!(change(ADJUST_VOLUME_WITH_ATTRIBUTION, 11, 0), 14);
    assert_eq!(change(SET_VOLUME_WITH_ATTRIBUTION, 4, 0), 1);
}

#[test]
fn a_volume_of_another_package_is_refused() {
    let app = Recorder::default();
    let mut facades = Facades::new(&app, 420, Profile::default());
    let reply = send(&mut facades, SET_VOLUME, |w, _| {
        w.i32(3).i32(1).i32(0).string("org.example.other");
    });
    assert_eq!(reply[0], EX_SECURITY);
}

#[test]
fn a_short_sound_borrows_the_focus_and_gives_it_back() {
    let app = Recorder::default();
    let mut facades = Facades::new(&app, 420, Profile::default());
    assert_eq!(focus(&mut facades, "movie", GAIN), [0, 1]);
    assert_eq!(focus(&mut facades, "movie", GAIN), [0, 1]);
    assert_eq!(focus(&mut facades, "beep", 2), [0, 1]);
    assert_eq!(send(&mut facades, GET_CURRENT_FOCUS, |_, _| {}), [0, 2]);
    let abandoned = send(&mut facades, ABANDON_FOCUS, |w, objects| {
        w.handle(objects, FOCUS);
        w.string("beep").i32(0).string(PACKAGE);
    });
    assert_eq!(abandoned, [0, 1]);
    // A player that takes the focus for good ends the one before it.
    assert_eq!(focus(&mut facades, "music", GAIN), [0, 1]);
    let changes = [
        (LOSS_TRANSIENT, "movie".into()),
        (GAIN, "movie".into()),
        (LOSS, "movie".into()),
    ];
    assert_eq!(*app.changes.borrow(), changes);
    assert_eq!(*app.watched.borrow(), [TOKEN, FOCUS]);
    assert!(app.forgotten.borrow().is_empty());
    facades.died(u64::from(TOKEN));
    assert_eq!(*app.forgotten.borrow(), [(TOKEN, true), (FOCUS, false)]);
    assert_eq!(send(&mut facades, GET_CURRENT_FOCUS, |_, _| {}), [0, 0]);
}
