//! Exercise concurrent process creation outside the descriptor lifetime
//! unit tests. A transient duplicate during spawn can defer peer EOF.
use aether::supervisor::{Termination, run};
use std::path::Path;
use std::time::Duration;

#[test]
fn concurrent_short_children_keep_independent_status_and_pipes() {
    std::thread::scope(|scope| {
        for code in 10..14 {
            scope.spawn(move || {
                for n in 0..16 {
                    let script = format!("printf {n}; printf {code} >&2; exit {code}");
                    let result = run(
                        Path::new("/bin/sh"),
                        &["-c".into(), script],
                        Duration::from_secs(2),
                    )
                    .unwrap();
                    assert_eq!(result.termination, Termination::Exited(code));
                    assert_eq!(result.stdout, n.to_string());
                    assert_eq!(result.stderr, code.to_string());
                }
            });
        }
    });
}
