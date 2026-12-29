#[test]
fn distinguish_archive_from_missing_manifest() {
    use aether::android::package::{ErrorKind, inspect};

    // A complete empty ZIP has an end record and no entries. Truncating the
    // record must change the reported stage before any manifest is opened.
    let mut zip = [0; 22];
    zip[..4].copy_from_slice(b"PK\x05\x06");
    assert_eq!(inspect(&zip[..21]).err().unwrap().kind, ErrorKind::Archive);
    assert_eq!(inspect(&zip).err().unwrap().kind, ErrorKind::Manifest);
}
