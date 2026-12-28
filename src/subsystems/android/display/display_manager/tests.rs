use super::*;
use crate::subsystems::android::activity::tests::{CAPTURES, field, hex};
use std::cell::RefCell;

const UID: u32 = 10009;
const PID: u32 = 4242;
const CALLBACK: u32 = 30;
const TYPE_BINDER: u32 = 0x7362_2a85;
const TYPE_HANDLE: u32 = 0x7368_2a85;

#[derive(Default)]
struct Recorder {
    forgotten: RefCell<Vec<(u32, bool)>>,
    watched: RefCell<Vec<u32>>,
    sent: RefCell<Vec<(u32, u32, Parcel)>>,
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
        self.sent.borrow_mut().push((handle, code, parcel));
        Ok(())
    }
}

struct Captured {
    id: String,
    code: u32,
    bytes: Vec<u8>,
    objects: Vec<u64>,
    reply: Vec<u8>,
}

/// The captured calls to `display`, in order, with their replies.
fn conversation() -> Vec<Captured> {
    let lines: Vec<&str> = CAPTURES.lines().filter(|l| !l.starts_with('#')).collect();
    lines
        .iter()
        .filter(|line| {
            field(line, "dir") == Some("request") && field(line, "interface") == Some(DESCRIPTOR)
        })
        .map(|line| {
            let id = field(line, "id").unwrap();
            let reply = lines
                .iter()
                .find(|r| field(r, "dir") == Some("reply") && field(r, "id") == Some(id))
                .map(|r| hex(field(r, "hex").unwrap()))
                .unwrap();
            let objects = match field(line, "objects").unwrap() {
                "-" => Vec::new(),
                list => list.split(',').map(|o| o.parse().unwrap()).collect(),
            };
            Captured {
                id: id.into(),
                code: field(line, "code").unwrap().parse().unwrap(),
                bytes: hex(field(line, "hex").unwrap()),
                objects,
                reply,
            }
        })
        .collect()
}

/// The app's callback binder as the broker hands it over.
fn received(bytes: &[u8], objects: &[u64]) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    for &offset in objects {
        let at = offset as usize;
        assert_eq!(
            u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()),
            TYPE_BINDER
        );
        let mut object = Writer::default();
        object
            .i32(TYPE_HANDLE as i32)
            .i32(0)
            .i32(CALLBACK as i32)
            .i32(0)
            .i64(0);
        bytes[at..at + 24].copy_from_slice(&object.bytes);
    }
    bytes
}

fn call<'a>(code: u32, pid: u32, parcel: &'a [u8], objects: &'a [u64]) -> Call<'a> {
    Call {
        node: NODE,
        pid,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        code,
        uid: UID,
        parcel,
        objects,
    }
}

fn exception(reply: &Parcel) -> i32 {
    i32::from_le_bytes(reply.bytes[..4].try_into().unwrap())
}

#[test]
fn the_captured_answers_are_reproduced() {
    let conversation = conversation();
    let app = Recorder::default();
    let config = DisplayConfiguration::new(1080, 2400, 420).unwrap();
    let mut display = DisplayManager::new(&app, config);
    for captured in &conversation {
        let parcel = received(&captured.bytes, &captured.objects);
        let reply = display.answer(&call(captured.code, PID, &parcel, &captured.objects));
        assert!(reply.offsets.is_empty(), "reply to {}", captured.id);
        assert_eq!(reply.bytes, captured.reply, "reply to {}", captured.id);
    }
    // 13 display infos, two registrations of the same callback, the color
    // space and the overlay support.
    assert_eq!(conversation.len(), 17);
    assert_eq!(*app.watched.borrow(), [CALLBACK]);
    // The second registration only changed the mask.
    assert_eq!(
        display.callbacks,
        [Callback {
            pid: PID,
            handle: CALLBACK,
            events: 0
        }]
    );
    assert!(app.sent.borrow().is_empty());
    display.release().unwrap();
    display.release().unwrap();
    assert_eq!(*app.forgotten.borrow(), [(CALLBACK, false)]);
}

#[test]
fn display_info_is_lazy_private_and_released_with_its_owner() {
    let app = Recorder::default();
    let config = DisplayConfiguration::new(1440, 900, 240).unwrap();
    let mut display = DisplayManager::new(&app, config);
    let mut request = Writer::default();
    request.interface(DESCRIPTOR).i32(DEFAULT_DISPLAY);
    let query = |offsets| call(GET_DISPLAY_INFO, PID, &request.bytes, offsets);
    assert_eq!(exception(&display.answer(&query(&[0]))), EX_BAD_PARCELABLE);
    let mut bad = request.bytes.clone();
    bad.extend(0i32.to_le_bytes());
    assert_eq!(
        exception(&display.answer(&call(GET_DISPLAY_INFO, PID, &bad, &[]))),
        EX_BAD_PARCELABLE
    );
    assert!(display.info.is_none());
    let mut reply = display.answer(&query(&[]));
    let ptr = display.info.as_ref().unwrap().as_ptr();
    reply.bytes.fill(0xff);
    assert_eq!(exception(&display.answer(&query(&[0]))), EX_BAD_PARCELABLE);
    let second = display.answer(&query(&[]));
    assert_eq!(exception(&second), 0);
    assert_eq!(display.info.as_deref(), Some(second.bytes.as_slice()));
    assert_eq!(display.info.as_ref().unwrap().as_ptr(), ptr);
    display.release().unwrap();
    assert!(display.info.is_none());
}

#[test]
fn the_display_info_follows_the_configuration() {
    let app = Recorder::default();
    let config = DisplayConfiguration::new(1440, 900, 240).unwrap();
    let mut display = DisplayManager::new(&app, config);
    let mut request = Writer::default();
    request.interface(DESCRIPTOR).i32(DEFAULT_DISPLAY);
    let reply = display.answer(&call(GET_DISPLAY_INFO, PID, &request.bytes, &[]));
    let mut reader = Reader::new(&reply.bytes);
    let words: Vec<i32> = std::iter::from_fn(|| reader.i32().ok()).collect();
    // After the status, presence, five integers, the address and the
    // absent product info and the name: app, smallest, largest, logical.
    let at = 2 + 5 + 20 + 2 + 1 + 5;
    assert_eq!(
        words[at..at + 8],
        [1440, 900, 900, 900, 1440, 1440, 1440, 900]
    );
    let text = String::from_utf8_lossy(&reply.bytes);
    assert!(text.contains("M0,0 L1440,0 L1440,900 L0,900 Z"));
    assert!(words.contains(&240));
}

#[test]
fn the_stable_size_is_the_natural_one_of_the_display() {
    let recorder = Recorder::default();
    let config = DisplayConfiguration::new(1440, 900, 240).unwrap();
    let mut manager = DisplayManager::new(&recorder, config);
    let mut request = Writer::default();
    request.interface(DESCRIPTOR);
    let reply = manager.answer(&call(GET_STABLE_DISPLAY_SIZE, PID, &request.bytes, &[]));
    let mut reply = Reader::new(&reply.bytes);
    let values = [0; 4].map(|_: i32| reply.i32().unwrap());
    assert_eq!(values, [0, 1, config.width as i32, config.height as i32]);
    // One extra word is not this call.
    request.i32(0);
    let refused = manager.answer(&call(GET_STABLE_DISPLAY_SIZE, PID, &request.bytes, &[]));
    assert_eq!(exception(&refused), EX_BAD_PARCELABLE);
}

#[test]
fn what_the_display_manager_cannot_answer_is_refused() {
    let conversation = conversation();
    let register = conversation
        .iter()
        .find(|c| c.code == REGISTER_CALLBACK_WITH_EVENT_MASK)
        .unwrap();
    let app = Recorder::default();
    let config = DisplayConfiguration::new(1080, 2400, 420).unwrap();
    let mut display = DisplayManager::new(&app, config);

    // Another display does not exist.
    let mut request = Writer::default();
    request.interface(DESCRIPTOR).i32(2);
    let reply = display.answer(&call(GET_DISPLAY_INFO, PID, &request.bytes, &[]));
    assert_eq!(reply.bytes, [0, 0, 0, 0, 0, 0, 0, 0]);

    assert!(display.info.is_none());
    // Connection events need MANAGE_DISPLAYS.
    let mut parcel = received(&register.bytes, &register.objects);
    let len = parcel.len();
    parcel[len - 8..].copy_from_slice(&(1i64 << 5).to_le_bytes());
    let reply = display.answer(&call(
        REGISTER_CALLBACK_WITH_EVENT_MASK,
        PID,
        &parcel,
        &register.objects,
    ));
    assert_eq!(exception(&reply), EX_UNSUPPORTED_OPERATION);
    // A null callback.
    let mut request = Writer::default();
    request.interface(DESCRIPTOR);
    request.i32(TYPE_BINDER as i32).i32(0).i64(0).i64(0).i32(0);
    request.i64(1);
    let reply = display.answer(&call(
        REGISTER_CALLBACK_WITH_EVENT_MASK,
        PID,
        &request.bytes,
        &[],
    ));
    assert_eq!(exception(&reply), EX_ILLEGAL_ARGUMENT);
    assert!(app.watched.borrow().is_empty());

    // A callback is kept until its process dies.
    let parcel = received(&register.bytes, &register.objects);
    let reply = display.answer(&call(
        REGISTER_CALLBACK_WITH_EVENT_MASK,
        PID,
        &parcel,
        &register.objects,
    ));
    assert_eq!(exception(&reply), 0);
    display.died(u64::from(CALLBACK));
    assert!(display.callbacks.is_empty());
    display.release().unwrap();
    assert_eq!(*app.forgotten.borrow(), [(CALLBACK, true)]);

    // Codes outside the facade are unknown transactions.
    let reply = display.answer(&call(3, PID, &request.bytes, &[]));
    assert_eq!(exception(&reply), UNKNOWN_TRANSACTION);
    // The one display, without reading past the only argument.
    let mut ids = Writer::default();
    ids.interface(DESCRIPTOR).i32(0);
    let reply = display.answer(&call(GET_DISPLAY_IDS, PID, &ids.bytes, &[]));
    assert_eq!(reply.bytes, [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
    ids.i32(0);
    let reply = display.answer(&call(GET_DISPLAY_IDS, PID, &ids.bytes, &[]));
    assert_eq!(exception(&reply), EX_BAD_PARCELABLE);
    assert_eq!(display.reply_flags(2, GET_DISPLAY_INFO), STATUS_CODE);
}

#[test]
fn apps_have_the_window_and_hear_when_its_size_changes() {
    let conversation = conversation();
    let register = (conversation.iter())
        .find(|c| c.code == REGISTER_CALLBACK_WITH_EVENT_MASK)
        .unwrap();
    let app = Recorder::default();
    let config = DisplayConfiguration::desktop(Some([1920, 1080]), 100, [300, 667]).unwrap();
    let mut display = DisplayManager::new(&app, config);
    let mut request = Writer::default();
    request.interface(DESCRIPTOR).i32(DEFAULT_DISPLAY);
    let sizes = |display: &mut DisplayManager<'_, Recorder>| {
        let reply = display.answer(&call(GET_DISPLAY_INFO, PID, &request.bytes, &[]));
        let mut reader = Reader::new(&reply.bytes);
        let words: Vec<i32> = std::iter::from_fn(|| reader.i32().ok()).collect();
        // App and logical size.
        (words[35..37].to_vec(), words[41..43].to_vec())
    };
    assert_eq!(sizes(&mut display), (vec![600, 1334], vec![4096, 4096]));
    // One listener wants no changes, the other does.
    for (pid, mask) in [(PID, 0i64), (PID + 1, EVENT_FLAG_DISPLAY_CHANGED)] {
        let mut parcel = received(&register.bytes, &register.objects);
        let len = parcel.len();
        parcel[len - 8..].copy_from_slice(&mask.to_le_bytes());
        let code = REGISTER_CALLBACK_WITH_EVENT_MASK;
        let reply = display.answer(&call(code, pid, &parcel, &register.objects));
        assert_eq!(exception(&reply), 0);
    }
    display.resize([600, 1334]);
    assert!(app.sent.borrow().is_empty());
    display.resize([1200, 800]);
    assert_eq!(sizes(&mut display), (vec![1200, 800], vec![4096, 4096]));
    let sent = app.sent.borrow();
    assert_eq!(sent.len(), 1);
    let mut event = Reader::new(&sent[0].2.bytes);
    event.interface(CALLBACK_DESCRIPTOR).unwrap();
    assert_eq!([event.i32().unwrap(), event.i32().unwrap()], [0, EVENT_DISPLAY_CHANGED]);
    assert_eq!(sent[0].1, ON_DISPLAY_EVENT);
}
