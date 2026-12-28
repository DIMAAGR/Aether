//! AET-248 standalone control. Test a real finite child with an injected
//! observer, without starting the guest or relying on a host event race.
#![allow(dead_code, unused_imports)]
extern crate self as libc;
pub type Pid = i32;
#[allow(non_camel_case_types)]
pub type pid_t = Pid;
pub const WNOHANG: i32 = 1;
pub const ECHILD: i32 = 10;
unsafe extern "C" {
    pub fn waitpid(pid: Pid, status: *mut i32, options: i32) -> Pid;
}

#[path = "../../src/core"]
mod core {
    pub mod services;
    pub mod constants {
        pub mod units;
    }
    pub mod contracts {
        pub mod supervision;
    }
    pub mod app {
        pub mod supervisor;
    }
}

mod platforms {
    pub mod process {
        use std::{
            cell::Cell,
            io,
            os::{fd::BorrowedFd, unix::process::ExitStatusExt},
            path::Path,
            process::{Child, Command, ExitStatus},
            time::Duration,
        };

        thread_local! {
            pub static PID: Cell<u32> = const { Cell::new(0) };
            pub static EVENT: Cell<&'static str> = const { Cell::new("failure") };
        }
        pub fn sealed(path: &Path) -> Command {
            Command::new(path)
        }
        pub fn signal_name(_: i32) -> &'static str {
            "signal"
        }
        pub fn signal_exit(status: &ExitStatus) -> Option<(i32, bool)> {
            status.signal().map(|s| (s, status.core_dumped()))
        }
        pub fn wait_for_exit(
            child: &mut Child,
            _: Duration,
            _: [BorrowedFd<'_>; 2],
            mut output: impl FnMut(usize, &[u8]),
        ) -> io::Result<Option<ExitStatus>> {
            PID.set(child.id());
            match EVENT.get() {
                "unwind" => std::panic::resume_unwind(Box::new("injected observer unwinding")),
                "timeout" => Ok(None),
                "exit" => {
                    for _ in 0..18 {
                        output(0, &[b'a'; 65536]);
                        output(1, &[b'b'; 65536]);
                    }
                    child.wait().map(Some)
                }
                _ => Err(io::Error::new(io::ErrorKind::BrokenPipe, "observer")),
            }
        }
    }
}

use core::app::supervisor::{OUTPUT_LIMIT, Termination, run};
use platforms::process::{EVENT, PID};
use std::{io, path::Path, time::Duration};

fn assert_reaped() {
    let pid = Pid::try_from(PID.get()).unwrap();
    assert!(pid > 0);
    // SAFETY: exact PID from the injected observer. Null discards status.
    let result = unsafe { waitpid(pid, std::ptr::null_mut(), WNOHANG) };
    let error = io::Error::last_os_error();
    if result == 0 {
        // SAFETY: on a failing implementation the fixture still owns this
        // finite child. Reap it before making the failed assertion visible.
        unsafe { waitpid(pid, std::ptr::null_mut(), 0) };
    }
    assert_eq!((result, error.raw_os_error()), (-1, Some(ECHILD)));
}

#[test]
fn unwind_after_spawn_reaps_the_owned_child() {
    EVENT.set("unwind");
    let result = std::panic::catch_unwind(|| {
        run(
            Path::new("/bin/sleep"),
            &["1".into()],
            Duration::from_secs(1),
        )
    });
    assert!(result.is_err());
    assert_reaped();
}

#[test]
fn timeout_and_failure_share_cleanup_without_losing_status() {
    let deadline = Duration::from_millis(1);
    for event in ["timeout", "failure", "exit"] {
        EVENT.set(event);
        let (program, args) = if event == "exit" {
            ("/bin/sh", vec!["-c".into(), "exit 17".into()])
        } else {
            ("/bin/sleep", vec!["1".into()])
        };
        let outcome = run(Path::new(program), &args, deadline);
        assert_reaped();
        match event {
            "timeout" => assert_eq!(
                outcome.unwrap().termination,
                Termination::TimedOut(deadline)
            ),
            "exit" => {
                let output = outcome.unwrap();
                assert_eq!(output.termination, Termination::Exited(17));
                assert_eq!(output.stdout, "a".repeat(OUTPUT_LIMIT as usize));
                assert_eq!(output.stderr, "b".repeat(OUTPUT_LIMIT as usize));
            }
            _ => {
                let error = outcome.unwrap_err();
                assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
                assert_eq!(error.to_string(), "observer");
            }
        }
    }
    let supervisor = include_str!("../../src/core/app/supervisor.rs");
    let policy = include_str!("../../src/core/app/activity/binder_policy.rs");
    for source in [supervisor, policy] {
        assert!(source.contains("services::supervision::Running"));
    }
    assert!(!supervisor.contains("child.kill()"));
}

#[test]
fn broker_monitor_is_fallible_and_scoped() {
    let src = include_str!("../../src/core/app/activity/binder_policy.rs");
    assert!(src.contains("spawn_scoped("));
    let position = |text: &str| src.find(text).expect(text);
    assert!(position("phase[0] != self.phase") < position("start_policy(self.command"));
    assert!(position("readiness::serve") < position(".join()"));
    assert!(position(".join()") < position("child.finish("));
    assert_eq!(src.matches(".stderr(binder_domain::log(").count(), 1);
}
