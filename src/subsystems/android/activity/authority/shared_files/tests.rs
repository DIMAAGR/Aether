use super::*;
use crate::android::activity::authority::captured_start;
use std::cell::RefCell;

type Ask = Box<dyn Fn(&mut dyn FnMut(&Call<'_>) -> Option<Parcel>) -> io::Result<Parcel>>;

/// A provider of the app: what it asks and answers during `openFile`.
struct Provider {
    ask: Ask,
    calls: RefCell<Vec<(u32, u32, Vec<u8>)>>,
}

impl App for Provider {
    fn watch(&self, _handle: u32) -> io::Result<()> {
        Ok(())
    }
    fn forget(&self, _handle: u32, _died: bool) -> io::Result<()> {
        Ok(())
    }
    fn send(&self, _handle: u32, _code: u32, _parcel: Parcel) -> io::Result<()> {
        Ok(())
    }
    fn ask(
        &self,
        handle: u32,
        code: u32,
        parcel: &Parcel,
        expected: &mut dyn FnMut(&Call<'_>) -> Option<Parcel>,
    ) -> io::Result<Parcel> {
        (self.calls.borrow_mut()).push((handle, code, parcel.bytes.clone()));
        (self.ask)(expected)
    }
}

fn scratch() -> PathBuf {
    let mut id = [0; 16];
    crate::platforms::process::entropy(&mut id).unwrap();
    let path = std::env::temp_dir().join(format!("shared-files-{:032x}", u128::from_ne_bytes(id)));
    std::fs::create_dir(&path).unwrap();
    path
}

const URI: &str = "content://org.example.files/cache/20261222_conf%C3%A9.json";

fn question(uri: &str, mode: i32) -> Vec<u8> {
    let mut w = Writer::default();
    w.interface(ACTIVITY_MANAGER).i32(1).i32(1);
    w.string8(Some(uri));
    w.i32(1).i32(1000).i32(mode).i32(0);
    w.null_binder();
    w.bytes
}

/// The word that the authority answers to `question`, when it does.
fn verdict(
    expected: &mut dyn FnMut(&Call<'_>) -> Option<Parcel>,
    uid: u32,
    code: u32,
    parcel: &[u8],
) -> Option<i32> {
    let reply = expected(&Call {
        node: ACTIVITY_MANAGER_NODE,
        pid: 1,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
        code,
        uid,
        parcel,
        objects: &[],
    })?;
    let mut reply = Reader::new(&reply.bytes);
    assert_eq!(reply.i32().unwrap(), 0);
    Some(reply.i32().unwrap())
}

fn descriptor(file: File) -> Parcel {
    let mut w = Writer::default();
    w.i32(0).i32(1).i32(0);
    w.bytes.extend_from_slice(&[0; 24]);
    let mut parcel = Parcel::new(w.bytes, vec![12]);
    parcel.file = Some(Arc::new(file));
    parcel.provided = true;
    parcel
}

fn owner<'a>(app: &'a Provider, grants: bool) -> ActivityAuthority<'a, Provider> {
    let mut start = captured_start();
    let provider = ProviderInfo {
        authority: Some("org.example.more;org.example.files".into()),
        grant_uri_permissions: grants,
        ..Default::default()
    };
    start.bind.providers = vec![provider];
    let mut owner = ActivityAuthority::new(app, start);
    owner.providers = vec![(0, 41)];
    owner
}

#[test]
fn the_provider_of_the_app_opens_what_it_shares_after_asking_about_that_uri() {
    let home = scratch();
    let source = home.join("source");
    std::fs::write(&source, "{\"a\":1}").unwrap();
    for grants in [true, false] {
        let uid = captured_start().uid;
        let path = source.clone();
        let app = Provider {
            calls: Default::default(),
            ask: Box::new(move |expected| {
                let own = question(URI, 1);
                let allowed = if grants { 0 } else { -1 };
                assert_eq!(verdict(expected, uid, 53, &own), Some(allowed));
                assert_eq!(verdict(expected, uid + 1, 53, &own), Some(-1));
                for (code, other) in [
                    (52, own),
                    (53, question("content://org.example.files/other", 1)),
                    (53, question(URI, 2)),
                    (53, question(URI, 3)),
                    (53, Vec::new()),
                ] {
                    assert_eq!(verdict(expected, uid, code, &other), None);
                }
                if allowed != 0 {
                    let mut w = Writer::default();
                    w.i32(EX_SECURITY).string("Permission Denial").i32(0);
                    return Ok(Parcel::new(w.bytes, Vec::new()));
                }
                Ok(descriptor(File::open(&path)?))
            }),
        };
        let mut owner = owner(&app, grants);
        let folder = owner.receive_files_in(&[URI.into(), URI.into()], &home);
        assert_eq!(folder.is_ok(), grants);
        let calls = app.calls.borrow();
        assert_eq!(calls.len(), if grants { 2 } else { 1 });
        assert!(
            calls
                .iter()
                .all(|(handle, code, _)| (*handle, *code) == (41, 14))
        );
        let Ok(folder) = folder else { continue };
        let kept = folder.path().to_owned();
        for name in ["20261222_confé.json", "20261222_confé 2.json"] {
            assert_eq!(std::fs::read(kept.join(name)).unwrap(), b"{\"a\":1}");
        }
        folder.read_only().unwrap();
        let copy = OpenOptions::new()
            .write(true)
            .open(kept.join("20261222_confé.json"));
        assert_eq!(copy.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        drop(folder);
        assert!(!kept.exists());
    }
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn nothing_else_is_shared() {
    let home = scratch();
    let app = Provider {
        calls: Default::default(),
        // The app answers with a file that did not come marked by the broker.
        ask: Box::new(|_| {
            let mut parcel = descriptor(File::open("/dev/null")?);
            parcel.provided = false;
            Ok(parcel)
        }),
    };
    let mut owner = owner(&app, true);
    let many = vec![URI.to_owned(); MAX_FILES + 1];
    for uris in [
        vec!["file:///etc/passwd".to_owned()],
        vec!["content://settings/system/font".into()],
        vec!["content://aether.documents/document/0".into()],
        Vec::new(),
        many,
    ] {
        assert!(owner.receive_files_in(&uris, &home).is_err(), "{uris:?}");
    }
    assert!(app.calls.borrow().is_empty());
    assert!(owner.receive_files_in(&[URI.into()], &home).is_err());
    assert_eq!(app.calls.borrow().len(), 1);
    assert_eq!(std::fs::read_dir(&home).unwrap().count(), 0);
    let folder = Folder::create(&home).unwrap();
    let file = File::open(std::env::current_exe().unwrap()).unwrap();
    let error = folder.add("a.json", &file, 10).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::FileTooLarge);
    drop(folder);
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn a_shared_name_stays_inside_the_folder_and_visible() {
    for (uri, name) in [
        ("content://a/b/%2E%2E%2F..%2Fetc%2Fpasswd", "passwd"),
        ("content://a/b/..", "file"),
        ("content://a/b/.hidden", "hidden"),
        ("content://a/b/a%0Ab%3Ac.txt?x=/y#z/w", "abc.txt"),
        ("content://a/b/100%", "100%"),
        ("content://a/b/", "file"),
    ] {
        assert_eq!(visible(&last_segment(uri)), name, "{uri}");
    }
    let long = visible(&last_segment(&format!(
        "content://a/{}.json",
        "é".repeat(200)
    )));
    assert!(long.len() <= 120 && long.ends_with(".json"));
}

#[test]
fn add_apk_stages_valid_zip_as_package_apk_and_rejects_non_zip() {
    let home = scratch();
    let bad_path = home.join("bad");
    std::fs::write(&bad_path, b"not-an-apk").unwrap();
    let bad = File::open(&bad_path).unwrap();
    let folder = Folder::create(&home).unwrap();
    assert_eq!(
        folder.add_apk(&bad, 1024).unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);

    let ok_path = home.join("ok");
    std::fs::write(&ok_path, b"PK\x03\x04\x14\x00\x00\x00").unwrap();
    let ok = File::open(&ok_path).unwrap();
    assert_eq!(folder.add_apk(&ok, 1024).unwrap(), 8);
    assert!(folder.path().join("package.apk").is_file());
    drop(folder);
    std::fs::remove_dir_all(home).unwrap();
}
