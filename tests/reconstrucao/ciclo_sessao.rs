#[test]
fn supervise_offline_cli() {
    use aether::supervisor::{Termination, run};
    use std::{path::Path, time::Duration};

    // Both operations end in the CLI parser, with no setup, store or guest.
    let binary = Path::new(env!("CARGO_BIN_EXE_aether"));
    let timeout = Duration::from_secs(10);
    let good = run(binary, &["help".into()], timeout).unwrap();
    assert_eq!(good.termination, Termination::Exited(0));
    assert!(good.stdout.contains("aether"));
    let bad = run(binary, &["explain".into(), "profile-next".into()], timeout).unwrap();
    assert_eq!(bad.termination, Termination::Exited(2));
    assert!(bad.stdout.is_empty());
    assert!(bad.stderr.contains("no command preview"));
}
