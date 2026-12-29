//! Check the published boundary as an external consumer, without importing
//! any test-only helper into the library.
#[test]
fn sibling_executable() {
    let path = std::path::Path::new(env!("CARGO_BIN_EXE_aether"));
    assert!(path.is_absolute() && path.is_file());
    assert_ne!(std::env::current_exe().unwrap(), path);
    assert_eq!(path.file_name().unwrap(), "aether");
}
