"""AET-248 and AET-251. Locks, signal masks and parents across real processes.

Every process belongs to the probe and ends by itself: an alarm for each role,
and a holder that leaves as soon as its input closes. No guest and no session.
"""
import unittest

from .host_primitives import path, production
from .rights_cost import probe
from .selecao import function


ROLES = r"""
    use std::{io::BufRead, process::{Child, Command, Stdio}, time::{Duration, Instant}};
    // SAFETY: a hard limit for this disposable process, whatever it waits for.
    unsafe { libc::alarm(20) };
    let words: Vec<String> = std::env::args().skip(1).collect();
    let role = words.first().map_or("", String::as_str);
    fn command(words: &[&str]) -> Command {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(words);
        command
    }
"""


class HostOwnership(unittest.TestCase):
    def test_lock_crosses_spawn(self):
        source = production("memory/file.rs")
        locks = source[source.index("use std::{fs::File, io};"):source.index("pub(crate) fn unlock(")]
        locks += function(source, "unlock")
        self.assertIn("LOCK_UN", locks)
        probe("mod file { use std::os::fd::{AsFd, AsRawFd, BorrowedFd};\n" + locks + "\n}" + ROLES + r"""
    use file::{WriterLease, lock_exclusive};
    const BUSY: Option<i32> = Some(libc::EAGAIN);
    if role == "hold" {
        println!("ready");
        io::stdin().read_to_end(&mut Vec::new())?;
        return Ok(());
    }
    if role == "try" {
        let file = File::options().read(true).open(&words[2])?;
        let taken = match words[1].as_str() {
            "volume" => WriterLease::acquire(&file),
            _ => WriterLease::inode(File::options().read(true).write(true).open(&words[2])?, 7),
        };
        let code = match taken { Ok(_lease) => 0, Err(error) => error.raw_os_error().unwrap() };
        std::process::exit(code);
    }
    // Another process with its own open description, which never waits.
    let place = std::env::temp_dir().join(format!("aether-lock-{}", std::process::id()));
    File::create_new(&place)?;
    let attempt = |kind: &str| command(&["try", kind, place.to_str().unwrap()]).status().unwrap().code();
    // A child that was born with a copy of the description of the owner.
    let holder = |file: &File| -> io::Result<Child> {
        // SAFETY: a new number for a live description, closed below.
        let copy = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_DUPFD, 20) };
        assert!(copy >= 20);
        let mut child = command(&["hold"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        // SAFETY: only this scope knows the number.
        assert_eq!(unsafe { libc::close(copy) }, 0);
        let mut line = String::new();
        io::BufReader::new(child.stdout.as_mut().unwrap()).read_line(&mut line)?;
        assert_eq!(line, "ready\n");
        Ok(child)
    };
    let leave = |mut child: Child| { drop(child.stdin.take()); assert!(child.wait().unwrap().success()); };
    let open = || File::options().read(true).write(true).open(&place);

    // Closing is not a release while the copy lives. This is what the
    // explicit unlock of the lease exists for.
    let plain = open()?;
    lock_exclusive(plain.as_fd())?;
    let child = holder(&plain)?;
    drop(plain);
    assert_eq!(attempt("volume"), BUSY);
    leave(child);
    assert_eq!(attempt("volume"), Some(0));

    for kind in ["volume", "inode"] {
        let file = open()?;
        let copied = file.try_clone()?;
        let lease = if kind == "volume" { WriterLease::acquire(&file)? } else { WriterLease::inode(file, 7)? };
        let child = holder(&copied)?;
        assert_eq!(attempt(kind), BUSY, "{kind} held");
        drop(lease);
        assert_eq!(attempt(kind), Some(0), "{kind} released while the copy lives");
        // The next owner is not disturbed by the end of the old copy.
        let next = open()?;
        let owner = if kind == "volume" { WriterLease::acquire(&next)? } else { WriterLease::inode(next, 7)? };
        leave(child);
        drop(copied);
        assert_eq!(attempt(kind), BUSY, "{kind} of the next owner");
        drop(owner);
        assert_eq!(attempt(kind), Some(0));
    }
    std::fs::remove_file(&place)?;
""")

    def test_thread_mask(self):
        private = production("private_files/directory.rs").replace("pub(super) fn component(", "fn component(")
        names = "\n".join(function(private, n) for n in ("validate_component", "component", "open", "open_with", "remove"))
        probe(r"""
    mod host {
        pub(crate) use crate::fd_events;
        pub mod private_files {
            use std::{ffi::{CStr, CString}, fs::File, io::{self, ErrorKind}, os::fd::{AsRawFd, FromRawFd}};
""" + names + "\n}\n#[path=" + path("session_control.rs") + r"""] pub mod session_control;
    }
    use host::session_control::{Request, SessionControl};
    use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
    // SAFETY: a hard limit for this disposable process.
    unsafe { libc::alarm(20) };
    static INSIDE: AtomicU32 = AtomicU32::new(0);
    const fn bit(signal: i32) -> u32 { 1 << (signal - 1) }
    fn mask(new: Option<u32>) -> u32 {
        let mut before = 0;
        // SAFETY: only this thread changes, and both masks live for the call.
        let status = unsafe {
            libc::pthread_sigmask(libc::SIG_SETMASK, new.as_ref().map_or(std::ptr::null(), |m| m), &mut before)
        };
        assert_eq!(status, 0);
        before
    }
    extern "C" fn earlier(_: i32, _: *mut libc::siginfo_t, _: *mut libc::c_void) {
        INSIDE.store(mask(None), SeqCst);
    }
    let disposition = |signal: i32| {
        let mut now = std::mem::MaybeUninit::<libc::sigaction>::uninit();
        // SAFETY: a query with one output, filled on success.
        let now = unsafe {
            assert_eq!(libc::sigaction(signal, std::ptr::null(), now.as_mut_ptr()), 0);
            now.assume_init()
        };
        (now.sa_sigaction, now.sa_mask, now.sa_flags)
    };
    const ENDING: [i32; 3] = [libc::SIGINT, libc::SIGHUP, libc::SIGTERM];
    let own = libc::sigaction {
        sa_sigaction: earlier as extern "C" fn(i32, *mut libc::siginfo_t, *mut libc::c_void) as usize,
        sa_mask: bit(libc::SIGUSR2),
        sa_flags: libc::SA_SIGINFO | libc::SA_RESTART,
    };
    // SAFETY: a static handler that only reads its mask and stores it.
    assert_eq!(unsafe { libc::sigaction(libc::SIGTERM, &own, std::ptr::null_mut()) }, 0);
    let before = ENDING.map(disposition);
    let folder = std::env::temp_dir().join(format!("aether-mask-{}", std::process::id()));
    std::fs::create_dir(&folder)?;
    let directory = File::open(&folder)?;
    let first = bit(libc::SIGUSR1);
    mask(Some(first));
    // The second session does not own the signals, and its end restores none.
    let mut session = SessionControl::open(&directory)?;
    let held = ENDING.map(disposition);
    assert!(held.iter().zip(&before).all(|(now, old)| now.0 != old.0));
    drop(SessionControl::open_background(&directory)?);
    assert_eq!((ENDING.map(disposition), mask(None)), (held, first));
    // As a supervisor sends it, to the process. A queue does not hear raise.
    // SAFETY: the handler of the session does nothing. The queue tells.
    assert_eq!(unsafe { libc::kill(libc::getpid(), libc::SIGTERM) }, 0);
    let start = std::time::Instant::now();
    let asked = loop {
        if let Some(asked) = session.request()? { break asked; }
        assert!(start.elapsed().as_secs() < 5, "nobody told the session");
        std::thread::yield_now();
    };
    assert_eq!(asked, Request::Close);
    assert_eq!((mask(None), INSIDE.load(SeqCst)), (first, 0));
    drop(session);
    assert_eq!((ENDING.map(disposition), mask(None)), (before, first));
    // The mask of the handler counts only inside it, on top of the thread's.
    // SAFETY: the handler installed above.
    assert_eq!(unsafe { libc::raise(libc::SIGTERM) }, 0);
    assert_eq!(INSIDE.load(SeqCst), first | bit(libc::SIGUSR2) | bit(libc::SIGTERM));
    assert_eq!(mask(None), first);
    // A session of another thread leaves both masks as they were.
    let other = bit(libc::SIGWINCH);
    std::thread::scope(|scope| scope.spawn(|| -> io::Result<()> {
        assert_eq!(mask(Some(other)), first);
        drop(SessionControl::open(&directory)?);
        assert_eq!(mask(None), other);
        Ok(())
    }).join().unwrap())?;
    assert_eq!((ENDING.map(disposition), mask(None)), (before, first));
    std::fs::remove_dir(&folder)?;
""")

    def test_parent_watch(self):
        probe("mod outer { pub(crate) use crate::fd_events; pub mod process { #[path=" + path("process/watch.rs")
              + "] pub mod watch; } }" + ROLES + r"""
    use outer::process::watch::{follow_parent, wait_for_exit};
    if role == "last" {
        follow_parent()?;
        println!("ready");
        std::thread::sleep(Duration::from_secs(15));
        return Ok(());
    }
    if role == "middle" {
        let mut last = command(&["last"]).spawn()?;
        last.wait()?;
        return Ok(());
    }
    let mut middle = command(&["middle"]).stdout(Stdio::piped()).spawn()?;
    let mut output = io::BufReader::new(middle.stdout.take().unwrap());
    let mut line = String::new();
    output.read_line(&mut line)?;
    assert_eq!(line, "ready\n");
    let start = Instant::now();
    middle.kill()?;
    let status = wait_for_exit(&mut middle, Duration::from_secs(5), [], |_, _| {})?;
    assert_eq!(std::os::unix::process::ExitStatusExt::signal(&status.unwrap()), Some(libc::SIGKILL));
    // Only the last process still has the other end of this pipe.
    output.read_to_end(&mut Vec::new())?;
    assert!(start.elapsed() < Duration::from_secs(5), "it outlived its parent");
""")
