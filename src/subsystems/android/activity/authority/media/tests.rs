use super::*;
use std::path::PathBuf;

const ALL: Access = Access {
    all: true,
    images: false,
    video: false,
    audio: false,
};

struct Folder(PathBuf, File);

impl Folder {
    fn new() -> Self {
        let mut id = [0; 16];
        crate::platforms::process::entropy(&mut id).unwrap();
        let path = std::env::temp_dir().join(format!("aether-media-{:x}", u128::from_ne_bytes(id)));
        std::fs::create_dir(&path).unwrap();
        let root = File::open(&path).unwrap();
        Self(path, root)
    }

    fn with(files: &[&str]) -> Self {
        let folder = Self::new();
        for file in files {
            let path = folder.0.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, file).unwrap();
        }
        folder
    }

    fn media(&self, access: Access) -> Media {
        Media {
            root: Some(self.1.try_clone().unwrap()),
            access,
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn names(media: &Media, uri: &str, selection: &Selection) -> Vec<String> {
    let target = target(uri).unwrap();
    let (_, rows) = media
        .select(&target, &["_display_name".into()], selection)
        .unwrap();
    rows.into_iter()
        .map(|mut row| match row.remove(0) {
            Value::Text(name) => name,
            other => panic!("{other:?}"),
        })
        .collect()
}

fn id(media: &Media, name: &str) -> i64 {
    let files = target("content://media/external/file").unwrap();
    let items = media.items(&files).unwrap();
    items.iter().find(|item| item.name() == name).unwrap().id
}

fn chosen(clause: &str, arguments: &[&str]) -> Selection {
    Selection {
        clause: Some(clause.into()),
        arguments: (arguments.iter())
            .map(|text| Value::Text((*text).into()))
            .collect(),
        ..Default::default()
    }
}

fn code(refusal: Refusal) -> i32 {
    let Refusal::Exception(code, _) = refusal;
    code
}

const FILES: &str = "content://media/external/file";
const IMAGES: &str = "content://media/external/images/media";
const SAMPLE: [&str; 9] = [
    "DCIM/Camera/a.jpg",
    "DCIM/Camera/v.mp4",
    "Download/d.png",
    "Documents/n.txt",
    "Music/m.mp3",
    "Pictures/.cache/h.jpg",
    "Pictures/skip/.nomedia",
    "Pictures/skip/s.jpg",
    "Android/data/org.other/x.jpg",
];

#[test]
fn each_collection_holds_its_own_type() {
    let folder = Folder::with(&SAMPLE);
    let media = folder.media(ALL);
    let every = Selection::default();
    assert_eq!(names(&media, IMAGES, &every), ["a.jpg", "d.png"]);
    let primary = "content://media/external_primary/video/media";
    assert_eq!(names(&media, primary, &every), ["v.mp4"]);
    let audio = "content://media/external/audio/media";
    assert_eq!(names(&media, audio, &every), ["m.mp3"]);
    let downloads = "content://media/external/downloads";
    assert_eq!(names(&media, downloads, &every), ["d.png"]);
    let internal = "content://media/internal/images/media";
    assert!(names(&media, internal, &every).is_empty());
    // Hidden files are rows without a type. Those of another app are not rows.
    let files = names(&media, FILES, &every);
    for name in ["DCIM", "Camera", "h.jpg", "s.jpg", "n.txt"] {
        assert!(files.iter().any(|file| file == name), "{name}");
    }
    assert!(!files.iter().any(|file| file == "x.jpg" || file == "data"));
}

#[test]
fn a_row_has_the_values_of_the_reference() {
    // `content query` on Android 15 r1, 2026-12-23.
    let folder = Folder::with(&SAMPLE);
    let media = folder.media(ALL);
    let ask = |uri: &str, columns: &[&str]| {
        let columns: Vec<String> = columns.iter().map(|name| (*name).into()).collect();
        let selection = chosen("_display_name IN (?, ?, ?)", &["a.jpg", "n.txt", "Camera"]);
        media
            .select(&target(uri).unwrap(), &columns, &selection)
            .unwrap()
            .1
    };
    let text = |text: &str| Value::Text(text.into());
    let columns = [
        "bucket_id",
        "bucket_display_name",
        "relative_path",
        "title",
        "media_type",
        "mime_type",
        "format",
        "_data",
    ];
    assert_eq!(
        ask(FILES, &columns),
        [
            vec![
                Value::Null,
                Value::Null,
                text("DCIM/"),
                Value::Null,
                Value::Null,
                Value::Null,
                Value::Integer(12289),
                text("/storage/emulated/0/DCIM/Camera"),
            ],
            vec![
                Value::Integer(-1_739_773_001),
                text("Camera"),
                text("DCIM/Camera/"),
                text("a"),
                Value::Integer(1),
                text("image/jpeg"),
                Value::Integer(14336),
                text("/storage/emulated/0/DCIM/Camera/a.jpg"),
            ],
            vec![
                Value::Integer(-792_647_906),
                text("Documents"),
                text("Documents/"),
                text("n"),
                Value::Integer(6),
                text("text/plain"),
                Value::Integer(12288),
                text("/storage/emulated/0/Documents/n.txt"),
            ],
        ]
    );
    assert_eq!(ask(IMAGES, &["COUNT(*)"]), [[Value::Integer(1)]]);
    let nope = media.select(
        &target(IMAGES).unwrap(),
        &["nope".into()],
        &Selection::default(),
    );
    assert_eq!(code(nope.unwrap_err()), DB_ILLEGAL_ARGUMENT);
}

#[test]
fn without_the_access_only_the_allowed_types_exist() {
    let folder = Folder::with(&SAMPLE);
    let none = folder.media(Access::default());
    let every = Selection::default();
    assert!(names(&none, FILES, &every).is_empty());
    let images = folder.media(Access {
        images: true,
        ..Default::default()
    });
    assert_eq!(names(&images, FILES, &every), ["a.jpg", "d.png"]);
    // A clause that closes the parenthesis finds nothing more.
    let open = chosen("_id = 0) OR (1 = 1", &[]);
    assert_eq!(names(&images, FILES, &open), ["a.jpg", "d.png"]);
    let every_file = folder.media(ALL);
    let (photo, note) = (id(&every_file, "a.jpg"), id(&every_file, "n.txt"));
    assert!(images.open(&format!("{IMAGES}/{photo}"), "r").is_ok());
    let write = images.open(&format!("{IMAGES}/{photo}"), "w");
    assert_eq!(code(write.unwrap_err()), EX_SECURITY);
    let other = images.open(&format!("{FILES}/{note}"), "r");
    assert_eq!(code(other.unwrap_err()), DB_FILE_NOT_FOUND);
    let delete = images.delete(&format!("{IMAGES}/{photo}"), &every);
    assert_eq!(code(delete.unwrap_err()), EX_SECURITY);
    assert_eq!(images.scanned("/sdcard/Documents/n.txt").unwrap(), None);
}

#[test]
fn a_file_is_opened_changed_and_deleted_through_its_row() {
    use std::io::{Read, Write};
    let folder = Folder::with(&SAMPLE);
    let media = folder.media(ALL);
    let uri = (media.scanned("/storage/emulated/0/DCIM/Camera/a.jpg"))
        .unwrap()
        .unwrap();
    let photo = id(&media, "a.jpg");
    assert_eq!(
        uri,
        format!("content://media/external_primary/images/media/{photo}")
    );
    assert_eq!(media.kind(&uri), Some("image/jpeg"));
    assert!(media.name(&uri).is_some_and(|name| name.ends_with(".jpg")));
    assert_eq!(media.name("content://org.example.files/1"), None);
    let mut text = String::new();
    media
        .open(&uri, "r")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    assert_eq!(text, "DCIM/Camera/a.jpg");
    media.open(&uri, "wt").unwrap().write_all(b"new").unwrap();
    let path = folder.0.join("DCIM/Camera/a.jpg");
    assert_eq!(std::fs::read(&path).unwrap(), b"new");
    // The row follows a file that the app or the Finder renamed.
    std::fs::rename(&path, folder.0.join("DCIM/b.jpg")).unwrap();
    assert_eq!(id(&media, "b.jpg"), photo);
    let old = chosen("_data = ?", &["/storage/emulated/0/DCIM/Camera/a.jpg"]);
    let columns = ["_data".into(), "date_modified".into()];
    assert_eq!(media.update(FILES, &columns, &old).unwrap(), 0);
    assert_eq!(media.delete(FILES, &old).unwrap(), 0);
    let new = chosen("_data = ?", &["/storage/emulated/0/DCIM/b.jpg"]);
    assert_eq!(media.update(FILES, &columns, &new).unwrap(), 1);
    // The scanner owns the dates.
    assert_eq!(
        media
            .update(FILES, &["date_modified".into()], &new)
            .unwrap(),
        0
    );
    let moved = media.update(&uri, &["_display_name".into()], &Selection::default());
    assert_eq!(code(moved.unwrap_err()), DB_UNSUPPORTED);
    assert_eq!(media.delete(FILES, &new).unwrap(), 1);
    assert!(!folder.0.join("DCIM/b.jpg").exists());
    assert_eq!(code(media.open(&uri, "r").unwrap_err()), DB_FILE_NOT_FOUND);
    assert!(folder.0.join("DCIM/Camera/v.mp4").exists());
}

#[test]
fn a_link_is_never_followed() {
    let outside = Folder::with(&["secret.jpg"]);
    let folder = Folder::with(&["DCIM/a.jpg"]);
    std::os::unix::fs::symlink(&outside.0, folder.0.join("DCIM/out")).unwrap();
    std::os::unix::fs::symlink(outside.0.join("secret.jpg"), folder.0.join("DCIM/s.jpg")).unwrap();
    let media = folder.media(ALL);
    assert_eq!(
        names(&media, FILES, &Selection::default()),
        ["DCIM", "a.jpg"]
    );
}

#[test]
fn urls_outside_the_contract_are_refused() {
    for uri in [
        "content://media/other/file",
        "content://media/external",
        "content://media/external/images/thumbnails",
        "content://media/external/file/x",
        "content://media/external/file/1/2",
        "content://settings/system",
    ] {
        assert_eq!(
            code(target(uri).err().unwrap()),
            DB_ILLEGAL_ARGUMENT,
            "{uri}"
        );
    }
}

fn call(node: u64, code: u32, parcel: &[u8]) -> Call<'_> {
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

fn text(reader: &mut Reader<'_>) -> String {
    reader.string().unwrap()
}

/// The start, the rows and the last column of the first row of a window.
fn window(r: &mut Reader<'_>) -> (i32, i32, i64) {
    let start = r.i32().unwrap();
    r.string8().unwrap();
    let (rows, columns, size) = (r.i32().unwrap(), r.i32().unwrap(), r.i32().unwrap());
    assert_eq!(r.i32().unwrap(), 0);
    let data = r.take(size as usize).unwrap();
    let slot = &data[data.len() - 16 * columns as usize..][..16];
    let mut value = [0; 8];
    value.copy_from_slice(&slot[4..12]);
    (start, rows, i64::from_le_bytes(value))
}

#[test]
fn a_long_answer_arrives_in_windows() {
    let files: Vec<_> = (0..900).map(|i| format!("DCIM/foto-{i:04}.jpg")).collect();
    let folder = Folder::with(&files.iter().map(String::as_str).collect::<Vec<_>>());
    let media = folder.media(ALL);
    let mut cursors = Cursors::default();
    let mut request = Writer::default();
    request.interface(PROVIDER).i32(8).i32(0).i32(1);
    request.string8(Some(IMAGES));
    request.i32(2).string("_data").string("_id");
    // Bundle of the sort order, observer and cancellation.
    let mut order = Writer::default();
    order.i32(1).string("android:query-arg-sql-sort-order");
    order.i32(0).string("_data DESC");
    request.i32(order.bytes.len() as i32).i32(0x4C44_4E42);
    request.bytes.extend_from_slice(&order.bytes);
    request.null_binder();
    request.null_binder();
    let reply = media.answer(&call(PROVIDER_NODE, QUERY, &request.bytes), &mut cursors);
    assert!(reply.bytes.len() < 28 * 1024);
    let mut r = Reader::new(&reply.bytes);
    assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (0, 1));
    r.take(24 + 4).unwrap();
    assert_eq!(r.i32().unwrap(), 2);
    assert_eq!((text(&mut r), text(&mut r)), ("_data".into(), "_id".into()));
    assert_eq!(
        (r.i32().unwrap(), r.i32().unwrap(), r.i32().unwrap()),
        (0, 900, 1)
    );
    let (start, mut seen, last) = window(&mut r);
    assert_eq!((start, last), (0, id(&media, "foto-0899.jpg")));
    let node = cursor::FIRST_OPEN_NODE;
    while seen < 900 {
        let mut ask = Writer::default();
        ask.interface("android.content.IBulkCursor").i32(seen);
        let reply = cursors.answer(&call(node, 1, &ask.bytes));
        let mut r = Reader::new(&reply.bytes);
        assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (0, 1));
        let (start, rows, last) = window(&mut r);
        let name = format!("foto-{:04}.jpg", 899 - seen);
        assert_eq!((start, last), (seen, id(&media, &name)));
        assert!(rows > 0);
        seen += rows;
    }
    assert_eq!(seen, 900);
    let mut close = Writer::default();
    close.interface("android.content.IBulkCursor").i32(0);
    let first = |parcel: Parcel| Reader::new(&parcel.bytes).i32().unwrap();
    assert_eq!(first(cursors.answer(&call(node, 7, &close.bytes))), 0);
    assert_eq!(
        first(cursors.answer(&call(node, 1, &close.bytes))),
        EX_SECURITY
    );
}

/// `cargo test --release -- --ignored --nocapture a_large_folder`
#[test]
#[ignore = "measurement"]
fn a_large_folder_is_queried_quickly() {
    let files: Vec<_> = (0..10_000)
        .map(|i| format!("DCIM/{}/foto-{i:05}.jpg", i / 100))
        .collect();
    let folder = Folder::with(&files.iter().map(String::as_str).collect::<Vec<_>>());
    let media = folder.media(ALL);
    let like = chosen("_data LIKE ? OR _data LIKE ?", &["%.png", "%.jpg"]);
    for _ in 0..5 {
        let start = std::time::Instant::now();
        media
            .items(&target(IMAGES).unwrap_or_else(|_| panic!()))
            .unwrap_or_else(|_| panic!());
        let walked = start.elapsed();
        assert_eq!(names(&media, IMAGES, &like).len(), 10_000);
        println!(
            "walk {walked:?} walk and query {:?}",
            start.elapsed() - walked
        );
    }
}
