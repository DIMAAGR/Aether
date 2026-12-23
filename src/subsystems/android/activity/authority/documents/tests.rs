use super::*;
use std::{
    fs,
    io::{Read as _, Write as _},
    os::fd::AsFd,
    sync::Mutex,
};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let mut id = [0; 16];
        crate::platforms::process::entropy(&mut id).unwrap();
        let path = std::env::temp_dir().join(format!("documents-{:032x}", u128::from_ne_bytes(id)));
        fs::create_dir(&path).unwrap();
        Self(fs::canonicalize(path).unwrap())
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

type Saved = Arc<Mutex<Vec<u8>>>;

fn documents(records: &[u8]) -> (Documents, Saved) {
    let saved = Saved::default();
    let copy = Arc::clone(&saved);
    let save: SaveGrants = Box::new(move |bytes| {
        *copy.lock().unwrap() = bytes.to_vec();
        Ok(())
    });
    (Documents::new(records, save), saved)
}

fn call<'a>(node: u64, code: u32, parcel: &'a [u8]) -> Call<'a> {
    Call {
        node,
        code,
        parcel,
        objects: &[],
        uid: 10009,
        pid: 1,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
    }
}

fn provider(uri: &str) -> Writer {
    let mut request = Writer::default();
    request.interface(PROVIDER).i32(8).i32(0).i32(1);
    request.string8(Some(uri));
    request
}

fn ask(documents: &mut Documents, code: u32, request: &Writer) -> (i32, Parcel) {
    let reply = documents.answer(&call(PROVIDER_NODE, code, &request.bytes));
    let status = Reader::new(&reply.bytes).i32().unwrap();
    (status, reply)
}

#[test]
fn only_the_chosen_file_opens_and_only_with_the_granted_access() {
    let folder = Folder::new();
    let (mut documents, _) = documents(b"");
    let read = documents
        .grant(&folder.file("a.txt", "olá"), READ, false)
        .unwrap();
    let both = documents
        .grant(&folder.file("b.json", "{}"), READ | WRITE, true)
        .unwrap();
    assert!(!read.contains("a.txt") && read != both);
    let open = |documents: &mut Documents, uri: &str, mode: &str| {
        let mut request = provider(uri);
        request.string(mode).null_binder();
        ask(documents, OPEN_FILE, &request)
    };
    let (status, reply) = open(&mut documents, &read, "r");
    assert_eq!((status, reply.document), (0, true));
    assert_eq!(reply.offsets, [12]);
    let mut text = String::new();
    (&**reply.file.as_ref().unwrap())
        .read_to_string(&mut text)
        .unwrap();
    assert_eq!(text, "olá");
    assert!((&**reply.file.as_ref().unwrap()).write(b"x").is_err());
    // Write on a read grant, an URI nobody issued and an unknown mode.
    let stranger = format!("{PREFIX}{:032x}", 7);
    for (uri, mode, expected) in [
        (read.as_str(), "w", EX_SECURITY),
        (&read, "rw", EX_SECURITY),
        (&stranger, "r", EX_SECURITY),
        ("content://settings/system", "r", EX_SECURITY),
        (&both, "x", 2),
    ] {
        let (status, reply) = open(&mut documents, uri, mode);
        assert_eq!(status, expected, "{mode}");
        assert!(reply.file.is_none());
    }
    // "wt" replaces the content and "wa" adds to its end.
    for (mode, expected) in [("wt", "new"), ("wa", "newnew"), ("rw", "newnew")] {
        let (status, reply) = open(&mut documents, &both, mode);
        assert_eq!(status, 0);
        assert_eq!(reply.write_only, mode != "rw", "{mode}");
        let file = &**reply.file.as_ref().unwrap();
        let flags = crate::platforms::fd_events::status_flags(file.as_fd()).unwrap();
        assert_eq!(flags.access, 2, "{mode}");
        { file }.write_all(b"new").unwrap();
        assert_eq!(
            fs::read_to_string(folder.0.join("b.json")).unwrap(),
            expected
        );
    }
    // The name now leads elsewhere.
    fs::remove_file(folder.0.join("a.txt")).unwrap();
    std::os::unix::fs::symlink(folder.0.join("b.json"), folder.0.join("a.txt")).unwrap();
    let (status, reply) = open(&mut documents, &read, "r");
    assert_eq!(status, DB_FILE_NOT_FOUND);
    assert!(reply.file.is_none());
    assert!(documents.grant(&folder.0, READ, false).is_err());
}

#[test]
fn a_query_describes_the_file_in_an_inline_window() {
    let folder = Folder::new();
    let (mut documents, _) = documents(b"");
    let uri = documents
        .grant(&folder.file("nota ç.md", "12345"), READ | WRITE, true)
        .unwrap();
    let mut request = provider(&uri);
    request.i32(3).string("_display_name");
    request.string("_size").string("_data").i32(-1);
    request.null_binder();
    request.null_binder();
    let (status, reply) = ask(&mut documents, QUERY, &request);
    assert_eq!(status, 0);
    assert_eq!(reply.offsets, [8]);
    let mut r = Reader::new(&reply.bytes[36..]);
    let columns: Vec<_> = (0..r.i32().unwrap()).map(|_| r.string().unwrap()).collect();
    assert_eq!(columns, ["_display_name", "_size", "_data"]);
    // wantsAllOnMoveCalls, count, a window that starts at row 0.
    assert_eq!([(); 4].map(|()| r.i32().unwrap()), [0, 1, 1, 0]);
    r.string8().unwrap();
    assert_eq!([(); 2].map(|()| r.i32().unwrap()), [1, 3]);
    let size = r.i32().unwrap() as usize;
    assert_eq!(r.i32().unwrap(), 0); // not ashmem
    let window = r.take(size).unwrap();
    assert!(r.is_empty());
    let slot = |column: usize| {
        let at = size - 16 * (column + 1);
        let kind = i32::from_le_bytes(window[at..at + 4].try_into().unwrap());
        (
            kind,
            u64::from_le_bytes(window[at + 4..at + 12].try_into().unwrap()),
        )
    };
    let (kind, buffer) = slot(0);
    let (at, length) = (buffer as u32 as usize, (buffer >> 32) as usize);
    assert_eq!(kind, 3);
    assert_eq!(&window[at..at + length], "nota ç.md\0".as_bytes());
    assert_eq!(slot(1), (1, 5));
    assert_eq!(slot(2).0, 0); // null: the path stays on the host
    let mut close = Writer::default();
    close.interface("android.content.IBulkCursor");
    let reply = Cursors::default().answer(&call(cursor::CURSOR_NODE, 7, &close.bytes));
    assert_eq!(reply.bytes, [0; 4]);
}

#[test]
fn a_persisted_grant_survives_the_session_and_can_be_released() {
    const PACKAGE: &str = "app";
    let folder = Folder::new();
    let (mut documents, saved) = documents(b"");
    let kept = documents
        .grant(&folder.file("k.txt", ""), READ | WRITE, true)
        .unwrap();
    let once = documents
        .grant(&folder.file("o.txt", ""), READ, false)
        .unwrap();
    let change = |documents: &mut Documents, code: u32, uri: &str, modes: i32| {
        let mut request = Writer::default();
        request.interface(GRANTS).i32(1).i32(1);
        request.string8(Some(uri)).i32(modes).i32(-1).i32(0);
        let reply = documents.answer_grants(&call(0, code, &request.bytes), PACKAGE);
        Reader::new(&reply.bytes).i32().unwrap()
    };
    assert_eq!(
        change(&mut documents, TAKE_PERSISTABLE, &once, READ),
        EX_SECURITY
    );
    assert_eq!(
        change(&mut documents, TAKE_PERSISTABLE, &kept, 0x40),
        EX_ILLEGAL_ARGUMENT
    );
    assert_eq!(
        change(&mut documents, RELEASE_PERSISTABLE, &kept, READ),
        EX_SECURITY
    );
    assert_eq!(change(&mut documents, TAKE_PERSISTABLE, &kept, READ), 0);

    let records = saved.lock().unwrap().clone();
    let (mut next, saved) = super::tests::documents(&records);
    assert_eq!(next.entries.len(), 1);
    // Only what was persisted: the write access ended with the session.
    assert!(next.open(&kept, "r").is_ok());
    assert!(next.open(&kept, "w").is_err());
    assert!(next.open(&once, "r").is_err());
    let list = |documents: &mut Documents, package: &str| {
        let mut request = Writer::default();
        request.interface(GRANTS).string(package).i32(1).i32(1);
        documents.answer_grants(&call(0, GET_PERMISSIONS, &request.bytes), PACKAGE)
    };
    let reply = list(&mut next, PACKAGE);
    let mut r = Reader::new(&reply.bytes);
    assert_eq!([(); 3].map(|()| r.i32().unwrap()), [0, 1, 1]);
    assert_eq!(r.string().unwrap(), "android.content.UriPermission");
    assert_eq!(r.i32().unwrap(), 1);
    assert_eq!(r.string().unwrap(), "android.net.Uri$StringUri");
    assert_eq!(r.i32().unwrap(), 1);
    assert_eq!(r.string8().unwrap().unwrap(), kept);
    assert_eq!(r.i32().unwrap(), READ);
    assert!(r.i64().unwrap() > 0 && r.is_empty());
    let other = list(&mut next, "other");
    assert_eq!(Reader::new(&other.bytes).i32().unwrap(), EX_SECURITY);
    assert_eq!(change(&mut next, RELEASE_PERSISTABLE, &kept, READ), 0);
    assert!(saved.lock().unwrap().is_empty());
    // A damaged record grants nothing.
    for bad in ["x\t1\t0\t/etc/hosts\n", "\t\t\t\n", "0\n"] {
        assert!(super::tests::documents(bad.as_bytes()).0.entries.is_empty());
    }
}
