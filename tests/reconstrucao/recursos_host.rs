#[test]
fn signal_labels_and_spawn_failure() {
    use aether::supervisor::{run, signal_name};
    use std::{io::ErrorKind, path::Path, time::Duration};

    assert_eq!(signal_name(libc::SIGTERM), "SIGTERM");
    assert_eq!(signal_name(libc::SIGKILL), "SIGKILL");
    assert_eq!(signal_name(i32::MAX), "sinal");
    // The binary is a regular file. It cannot contain an executable child.
    let path = Path::new(env!("CARGO_BIN_EXE_aether")).join("child");
    let error = run(&path, &[], Duration::from_secs(1)).unwrap_err();
    assert!(matches!(
        error.kind(),
        ErrorKind::NotADirectory | ErrorKind::NotFound
    ));
}
