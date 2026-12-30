"""AET-248. Inject observation and signal failures without racing the PID allocator."""
import unittest

from .selecao import ROOT, pilot


def poll_impl(status="std::process::ExitStatus"):
    """Exercise the same retry loop with each pilot's child and exit type."""
    source = (ROOT / "src/core/services/supervision.rs").read_text()
    start = source.index("fn try_wait(")
    method = source[start:source.index("\n    }", start) + 6]
    return "impl Running {\n" + method.replace("std::process::ExitStatus", status) + "\n}\n"


def exercise(body):
    source = (ROOT / "src/core/services/supervision.rs").read_text()
    source = source.replace("use std::{io, process::Child};", "use std::io;")
    source = source.replace("pub(in crate::core)", "")
    pilot(source + r"""
use std::{cell::RefCell, collections::VecDeque, rc::Rc};
type Log = Rc<RefCell<String>>;
struct Child {
    observations: VecDeque<char>,
    refuse: bool,
    log: Log,
}

fn child(events: &str, refuse: bool) -> (Running, Log) {
    let log = Log::default();
    (Running(Child { observations: events.chars().collect(), refuse, log: log.clone() }), log)
}

impl Child {
    fn try_wait(&mut self) -> io::Result<Option<std::process::ExitStatus>> {
        use std::os::unix::process::ExitStatusExt;
        self.log.borrow_mut().push('?');
        match self.observations.pop_front().unwrap_or('x') {
            'i' => Err(io::ErrorKind::Interrupted.into()),
            'x' => Err(io::Error::from_raw_os_error(10)), // ECHILD on Darwin
            'l' => Ok(None),
            'd' => Ok(Some(std::process::ExitStatus::from_raw(17 << 8))),
            _ => panic!("invalid injection"),
        }
    }
    fn kill(&mut self) -> io::Result<()> {
        self.log.borrow_mut().push('k');
        if self.refuse { Err(io::ErrorKind::PermissionDenied.into()) } else { Ok(()) }
    }
    fn wait(&mut self) -> io::Result<()> {
        self.log.borrow_mut().push('w');
        Ok(())
    }
}
fn main() {
""" + body + "\n}")


class Cancel(unittest.TestCase):
    def test_poll_preserves_exit_and_ownership_errors(self):
        exercise(r"""
    let (mut owner, log) = child("iilidd", false);
    assert_eq!(owner.try_wait().unwrap(), None);
    assert_eq!(owner.try_wait().unwrap().unwrap().code(), Some(17));
    drop(owner);
    assert_eq!(log.borrow().as_str(), "??????");
    let (mut owner, log) = child("ixx", false);
    assert_eq!(owner.try_wait().unwrap_err().raw_os_error(), Some(10));
    drop(owner);
    assert_eq!(log.borrow().as_str(), "???");
""")

    def test_lost_ownership(self):
        exercise(r"""
    let (owner, log) = child("ix", false);
    drop(owner);
    assert_eq!(log.borrow().as_str(), "??");
    let (mut owner, log) = child("xx", false);
    let result = owner.cancel_and_wait();
    drop(owner);
    assert_eq!(result.unwrap_err().raw_os_error(), Some(10));
    assert_eq!(log.borrow().as_str(), "??");
""")

    def test_collected_or_live(self):
        exercise(r"""
    let (mut owner, log) = child("dd", false);
    owner.cancel_and_wait().unwrap();
    drop(owner);
    assert_eq!(log.borrow().as_str(), "??");
    let (mut owner, log) = child("ild", false);
    owner.cancel_and_wait().unwrap();
    drop(owner);
    assert_eq!(log.borrow().as_str(), "??kw?");
""")

    def test_refused_with_pipes(self):
        exercise(r"""
    for (states, expected) in [("ll", "?k|?kw"), ("ld", "?k|?"), ("lx", "?k|?")] {
        let (mut owner, log) = child(states, true);
        let result = owner.cancel_and_wait();
        log.borrow_mut().push('|'); // run releases the two pipe readers on error
        drop(owner);
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(log.borrow().as_str(), expected);
    }
""")
