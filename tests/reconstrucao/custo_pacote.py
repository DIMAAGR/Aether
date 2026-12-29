"""AET-247 focused cost and revocation controls. No APK or worker is launched."""
from pathlib import Path
import re

from .selecao import ROOT, function, pilot
import unittest


ACTIVITY = ROOT / "src/core/app/activity"
CACHE_DIR = ACTIVITY / "package_cache"
CACHE = ((CACHE_DIR / "product.rs").read_text().replace("pub(super) fn ", "fn ")
         + (CACHE_DIR / "mod.rs").read_text() + (CACHE_DIR / "recovery.rs").read_text())
PROCESSES = ACTIVITY / "processes"
WORKER = ((PROCESSES / "profile.rs").read_text().replace("pub(in super::super) fn profile(", "fn profile(")
          .replace("pub(super) fn command<T>", "fn command<T>") + (PROCESSES / "direct.rs").read_text())


class Cost(unittest.TestCase):
    def test_manifest_reports_the_observation_that_failed(self):
        # Each metadata call returns the next observation. A third probe can
        # mask the cause of a change that the second probe already proved.
        pilot(r"""
use std::{cell::Cell, io};
const INVALID: io::ErrorKind = io::ErrorKind::InvalidData;
mod fs { pub type Metadata = u8; }
struct File { probes: Cell<usize>, versions: Vec<u8>, text: Vec<u8> }
impl File {
    fn metadata(&self) -> io::Result<u8> {
        let n = self.probes.get();
        self.probes.set(n + 1);
        self.versions.get(n).copied().ok_or(io::ErrorKind::BrokenPipe.into())
    }
}
fn read_limited(file:&File) -> io::Result<Vec<u8>> { Ok(file.text.clone()) }
fn same_version(a:&u8,b:&u8) -> io::Result<()> {
    if a==b {Ok(())} else {Err(INVALID.into())}
}
fn same_identity(a:&u8,b:&u8) -> bool { a/10==b/10 }
fn check_version(_: &str, a:&u8, b:&u8) -> io::Result<()> {same_version(a,b)}
""" + function(CACHE, "check_manifest") + r"""
fn main() {
    for (versions,text,valid) in [(vec![10],"ok",true), (vec![20],"ok",false),
        (vec![11,11],"ok",true), (vec![11,11],"bad",false), (vec![11,12],"ok",false)] {
        let file=File {probes:Cell::new(0), versions, text:text.into()};
        let result=check_manifest("manifest",&10,b"ok",&file);
        assert_eq!(result.err().map(|e|e.kind()), (!valid).then_some(INVALID));
        assert_eq!(file.probes.get(),file.versions.len());
    }
}
""")

    def test_boundaries_and_source_metadata(self):
        bind = CACHE.split("    fn bind(")[1].split("    fn check(")[0]
        publish = CACHE.split("    fn publish(")[1].split("fn optional")[0]
        self.assertRegex(bind, r"(?s)original.metadata.*read_limited.*original.metadata.*unchanged")
        self.assertRegex(publish, r"(?s)p.dest.metadata.*clone_file.*verify\(.*set_times.*p.dest.metadata")
        self.assertRegex(publish, r"(?s)verify_copies\(\)\?.*private_files::publish.*verify_copies\(\)\?")
        self.assertEqual(function(CACHE, "apk").count("file.metadata()?"), 1)
        self.assertNotIn("source.metadata()?", bind)
        self.assertNotIn("file.metadata()?", function(CACHE, "framework_status"))

    def test_command_reuses_only_stable_inputs(self):
        start = WORKER.split("let witness = receipt.register")[1].split("Ok(RunningActivity")[0]
        self.assertRegex(start, r"(?s)host.check.*app_snapshot::create.*host.check.*endpoints\(\).*host.check.*spawn_observed")
        self.assertEqual(start.count("windows.configuration()?"), 4)
        self.assertEqual(start.count("launch.lease.binding.checked(store)?"), 3)
        command = WORKER.split("    fn command<T>(")[1].split("PreparedWorker {")[0]
        self.assertEqual(command.count("app.package()"), 1)
        self.assertEqual(command.count("app.splits()"), 1)
        profile = function(WORKER, "profile")
        self.assertLess(profile.index("profile.deny("),profile.index("profile.write(",profile.index("profile.deny(")))
        self.assertNotIn("android.join(name).join(package)",profile)

    def test_channel_revocation_after_an_accepted_check(self):
        source = (ROOT / "src/subsystems/android/vold/session.rs").read_text()
        storage = source.split("impl InternalStorage {",1)[1]
        check = re.search(r"    pub\(crate\) fn check\(&self\).*?\n    }", storage, re.S).group()
        pilot(r"""
use std::{io::{self, Read, Write}, os::unix::net::UnixStream};
struct InternalStorage(UnixStream);
impl InternalStorage {
""" + check + r"""
}
fn main() {
    for marker in [false,true] {
        let (client,mut owner) = UnixStream::pair().unwrap();
        client.set_nonblocking(true).unwrap();
        let storage = InternalStorage(client);
        storage.check().unwrap();
        if marker {
            owner.write_all(b"V").unwrap();
            assert_eq!(storage.check().unwrap_err().kind(), io::ErrorKind::InvalidData);
        } else {
            drop(owner);
            assert_eq!(storage.check().unwrap_err().kind(), io::ErrorKind::NotConnected);
        }
    }
}
""")
