//! Exercise the real Darwin queue and waitpid owner without a Mach port or GUI.
use super::*;
use crate::platforms::process;

fn owned(program: &str, args: &[&str]) -> SpawnedProc {
    let child = process::sealed(program).args(args).spawn().unwrap();
    // Child does not reap on drop. Transfer collection exactly once and
    // never reconstruct ownership from a PID supplied outside this test.
    let pid = i32::try_from(child.id()).unwrap();
    drop(child);
    SpawnedProc { pid, status: None }
}

#[test]
fn wait_collects_once() {
    let limit = Duration::from_secs(5);
    for (program, args, ok) in [
        ("/usr/bin/true", &[][..], true),
        ("/usr/bin/false", &[][..], false),
        ("/bin/sleep", &["0.05"][..], true),
    ] {
        let mut child = owned(program, args);
        let result = process::wait_for_exit(&mut child, limit, [], |_, _| {}).unwrap();
        let status = result.expect("finite child exited");
        assert_eq!(status.success(), ok);
        assert_eq!(child.try_wait().unwrap(), Some(status));
        assert_eq!(child.wait().unwrap(), status);
        let cached = child.wait_success("helper", Duration::ZERO);
        assert_eq!(cached.is_ok(), ok);
        if let Err(error) = cached {
            assert_eq!(error.to_string(), format!("helper: {status}"));
        }
    }
    let child = owned("/bin/sleep", &["15"]);
    let pid = child.pid;
    let error = child.wait_success("helper", Duration::ZERO).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    let mut raw = 0;
    // SAFETY: valid local status slot, original child PID, no signal.
    // ECHILD confirms that the owner already reaped on timeout.
    let result = unsafe { libc::waitpid(pid, &mut raw, libc::WNOHANG) };
    let error = io::Error::last_os_error();
    assert_eq!(result, -1);
    assert_eq!(error.raw_os_error(), Some(libc::ECHILD));
}
