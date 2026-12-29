"""AET-248 VIEW4. Count formatting of original errors after both joins."""
import unittest

from .volume_roots import SOURCE, extract, run_harness


PILOT = r"""
use std::{
    fmt, fs::{self, File}, io::{self, ErrorKind, Write}, os::unix::fs::OpenOptionsExt,
    path::Path, sync::{Arc, atomic::{AtomicUsize, Ordering}},
};

#[derive(Debug)]
struct Counted(&'static str, Arc<AtomicUsize>);
impl std::error::Error for Counted {}
impl fmt::Display for Counted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.1.fetch_add(1, Ordering::Relaxed);
        f.write_str(self.0)
    }
}

fn observed(text: Option<&'static str>, kind: ErrorKind, count: &Arc<AtomicUsize>) -> io::Result<()> {
    match text {
        None => Ok(()),
        Some(text) => Err(io::Error::new(kind, Counted(text, count.clone()))),
    }
}

#[test]
fn supervision_formats_once() -> io::Result<()> {
    use diagnostics::End::*;
    use app_worker::{ENDED, KILLED};
    let logs = Path::new(".");
    let file = logs.join("supervision.stderr");
    let uncaught = diagnostics::GuestLog::UNCAUGHT;
    let mut excess = Vec::new();
    let mut check = |d: Option<&'static str>, w: Option<&'static str>,
                     expected: Result<diagnostics::End, (ErrorKind, String)>,
                     evidence: Option<String>| -> io::Result<()> {
        let counts = [Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0))];
        let result = supervision_result(logs, observed(d, ErrorKind::ResourceBusy, &counts[0]),
                                       observed(w, ErrorKind::TimedOut, &counts[1]));
        assert_eq!(result.map_err(|e| (e.kind(), e.to_string())), expected);
        match evidence {
            None => assert!(!file.exists()),
            Some(text) => {
                assert_eq!(fs::read_to_string(&file)?, format!("{text}\n"));
                fs::remove_file(&file)?;
            }
        }
        let calls = counts.map(|c| c.load(Ordering::Relaxed));
        if calls != [usize::from(d.is_some()), usize::from(w.is_some())] {
            excess.push((d, w, calls));
        }
        Ok(())
    };
    check(None, None, Ok(Drained), None)?;
    check(Some(ENDED), Some(GONE), Ok(Departed), None)?;
    check(Some(CHANGED), Some("withdrawn"), Ok(Changed), None)?;
    check(Some(CHANGED), None, Ok(Changed), None)?;
    let both = "domínio: transfer; apresentador: withdrawn";
    check(Some("transfer"), Some("withdrawn"), Err((ErrorKind::ResourceBusy, both.into())),
          Some(both.into()))?;
    check(Some(ENDED), None, Err((ErrorKind::ResourceBusy, format!("domínio: {ENDED}"))),
          Some(format!("domínio: {ENDED}")))?;
    for domain in [ENDED, CHANGED, KILLED] {
        check(Some(domain), Some(uncaught),
              Err((ErrorKind::Other, format!("o app encerrou · {uncaught}"))),
              Some(format!("domínio: {domain}; apresentador: {uncaught}")))?;
    }
    check(Some(KILLED), Some(GONE), Err((ErrorKind::Other, format!("o app encerrou · {KILLED}"))),
          Some(format!("domínio: {KILLED}; apresentador: {GONE}")))?;
    fs::write(&file, "first\n")?;
    check(None, Some("late"), Err((ErrorKind::TimedOut, "apresentador: late".into())),
          Some("first".into()))?;
    eprintln!("excess formatting (domain, window, counts): {excess:?}");
    assert!(excess.is_empty());
    Ok(())
}
"""


def harness():
    src = SOURCE.parents[3]
    activity = src / "core/app/activity"
    worker = (activity / "app_worker.rs").read_text()
    authority = (src / "subsystems/android/activity/authority/mod.rs").read_text()
    diagnostics = activity / "diagnostics"
    guest = (diagnostics / "guest.rs").read_text()
    receipt = (diagnostics / "receipt.rs").read_text()
    return (
        PILOT
        + extract(authority, "pub(crate) const CHANGED", "\n\n")
        + "\nmod app_worker {\n"
        + extract(worker, "pub(super) const KILLED", "\n")
        + extract(worker, "pub(super) const ENDED", "\n")
        + "\n}\nmod diagnostics { mod guest { pub struct GuestLog; impl GuestLog {\n"
        + extract(guest, "pub(in super::super) const UNCAUGHT", "\n")
        + "\n} }\npub use guest::GuestLog;\nmod receipt {\n"
        + extract(receipt, "#[derive(Clone, Copy, Debug, PartialEq)]", "\n#[cfg(test)]")
        + "\n} pub(super) use receipt::End;\n}\nmod domain { use super::*;\n"
        + extract((activity / "binder_domain/mod.rs").read_text(), "pub(super) fn log(", "\nfn log_reader")
        + "\n}\nuse domain::log;\n"
        + extract((activity / "binder_domain/direct/presenter/mod.rs").read_text(), "const GONE:", "\n#[cfg(test)]")
    )


class SupervisionText(unittest.TestCase):
    def test_supervision_formats_once(self):
        self.assertEqual(run_harness("supervision_formats_once", harness()), 0)
