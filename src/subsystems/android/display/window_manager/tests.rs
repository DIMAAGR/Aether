use super::*;
use crate::subsystems::android::activity::tests::{CAPTURES, field, hex, masked};
use std::cell::RefCell;

const UID: u32 = 10009;
const PID: u32 = 4242;
const CALLBACK: u32 = 31;
const TYPE_BINDER: u32 = 0x7362_2a85;
const TYPE_HANDLE: u32 = 0x7368_2a85;

#[derive(Default)]
struct Recorder {
    watched: RefCell<Vec<u32>>,
    forgotten: RefCell<Vec<(u32, bool)>>,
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

    fn send(&self, _handle: u32, _code: u32, _parcel: Parcel) -> io::Result<()> {
        unreachable!("the window manager sends nothing yet")
    }
}

fn manager(app: &Recorder) -> WindowManager<'_, Recorder> {
    WindowManager::new(app, Box::new(|uid, pid| (uid, pid) == (UID, PID)), 1.0)
}

struct Captured {
    id: String,
    code: u32,
    bytes: Vec<u8>,
    objects: Vec<u64>,
    reply: (Vec<u8>, Vec<u64>),
}

fn objects(line: &str) -> Vec<u64> {
    match field(line, "objects").unwrap() {
        "-" => Vec::new(),
        list => list.split(',').map(|o| o.parse().unwrap()).collect(),
    }
}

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
                .map(|r| (hex(field(r, "hex").unwrap()), objects(r)))
                .unwrap();
            Captured {
                id: id.into(),
                code: field(line, "code").unwrap().parse().unwrap(),
                bytes: hex(field(line, "hex").unwrap()),
                objects: objects(line),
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

fn call<'a>(node: u64, code: u32, pid: u32, parcel: &'a [u8], objects: &'a [u64]) -> Call<'a> {
    Call {
        node,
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
    let mut manager = manager(&app);
    for captured in &conversation {
        let parcel = received(&captured.bytes, &captured.objects);
        let reply = manager.answer(&call(NODE, captured.code, PID, &parcel, &captured.objects));
        let (expected, expected_objects) = &captured.reply;
        assert_eq!(&reply.offsets, expected_objects, "reply to {}", captured.id);
        let shift: Vec<u64> = reply.offsets.iter().map(|o| o + 8).collect();
        assert_eq!(
            masked(&[&[0; 8][..], &reply.bytes].concat(), &shift),
            masked(&[&[0; 8][..], expected].concat(), &shift),
            "reply to {}",
            captured.id
        );
    }
    // The animator scale, the navigation bar and the session.
    assert_eq!(conversation.len(), 3);
    assert_eq!(*app.watched.borrow(), [CALLBACK]);
    assert_eq!(
        manager.sessions,
        [Session {
            node: FIRST_SESSION,
            uid: UID,
            pid: PID,
            callback: CALLBACK
        }]
    );
}

#[test]
fn sessions_belong_to_started_processes_until_they_go() {
    let conversation = conversation();
    let open = conversation
        .iter()
        .find(|c| c.code == OPEN_SESSION)
        .unwrap();
    let parcel = received(&open.bytes, &open.objects);
    let app = Recorder::default();
    let mut manager = manager(&app);

    // A process the composition did not start.
    let reply = manager.answer(&call(NODE, OPEN_SESSION, PID + 1, &parcel, &open.objects));
    assert_eq!(exception(&reply), EX_ILLEGAL_STATE);
    assert!(app.watched.borrow().is_empty() && manager.sessions.is_empty());

    // Each session is a new node, answering only ping and interface.
    for _ in 0..2 {
        let reply = manager.answer(&call(NODE, OPEN_SESSION, PID, &parcel, &open.objects));
        assert_eq!(exception(&reply), 0);
    }
    let nodes: Vec<u64> = manager.sessions.iter().map(|s| s.node).collect();
    assert_eq!(nodes, [FIRST_SESSION, FIRST_SESSION + 1]);
    assert_eq!(manager.reply_flags(FIRST_SESSION, PING), 0);
    assert_eq!(manager.reply_flags(FIRST_SESSION, 2), STATUS_CODE);
    let reply = manager.answer(&call(FIRST_SESSION, INTERFACE, PID, &[], &[]));
    let mut reader = Reader::new(&reply.bytes);
    assert_eq!(reader.string().unwrap(), SESSION);

    // Released, the node is gone; when the process dies, all of its sessions.
    assert_eq!(*app.watched.borrow(), [CALLBACK]);
    manager.released(FIRST_SESSION);
    assert!(app.forgotten.borrow().is_empty());
    assert_eq!(manager.reply_flags(FIRST_SESSION, PING), STATUS_CODE);
    manager.died(u64::from(CALLBACK));
    assert!(manager.sessions.is_empty());
    manager.died(u64::from(CALLBACK));
    assert_eq!(*app.forgotten.borrow(), [(CALLBACK, true)]);
    // Nodes are not reused.
    let reply = manager.answer(&call(NODE, OPEN_SESSION, PID, &parcel, &open.objects));
    assert_eq!(exception(&reply), 0);
    assert_eq!(manager.sessions[0].node, FIRST_SESSION + 2);

    manager.released(FIRST_SESSION + 2);
    manager.released(FIRST_SESSION + 2);
    assert_eq!(
        *app.forgotten.borrow(),
        [(CALLBACK, true), (CALLBACK, false)]
    );

    // Codes outside the facade are unknown transactions.
    let reply = manager.answer(&call(NODE, 5, PID, &parcel, &[]));
    assert_eq!(exception(&reply), UNKNOWN_TRANSACTION);
}
