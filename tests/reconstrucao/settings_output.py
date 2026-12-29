"""Settings replies keep their Android detail without mirroring it to stderr."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from .settings_table import provider_source


SEND = r"""
fn send(method:&str,key:&str,expected:Writer){
    let mut w=Writer::default();
    w.interface(DESCRIPTOR).i32(4).string("settings").string(method).string(key);
    bundle::write(&mut w,vec![]);
    let call=Call{uid:10101,node:NODE,code:CALL,parcel:&w.bytes,objects:&[]};
    let reply=owner().answer(&call);
    assert_eq!(reply.bytes,expected.bytes);
    assert!(reply.offsets.is_empty() && reply.file.is_none() && reply.region.is_none());
}
"""


class SettingsOutput(unittest.TestCase):
    def check_output(self, case, *, audit=False, generation_probe=""):
        source = provider_source(case, dispatch=True, generation_probe=generation_probe)
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "pilot.rs").write_text("#![allow(dead_code, unused_imports)]\n" + source)
            args = ["rustc", "--edition", "2024", "pilot.rs"]
            if audit:
                args.extend(["--cfg", 'feature="counter-audit"'])
            subprocess.run(args, cwd=tmp, check=True)
            proc = subprocess.run(["./pilot"], cwd=tmp, capture_output=True)
        sys.stdout.buffer.write(proc.stdout)
        sys.stderr.buffer.write(proc.stderr)
        proc.check_returncode()
        self.assertEqual(proc.stdout, b"")
        self.assertNotIn(b"PRIVATE_FIXTURE", proc.stderr)
        return proc.stderr.decode().splitlines()

    def test_unknown(self):
        lines = self.check_output(SEND + r"""
pub(crate) fn run(){
    let mut expected=Writer::default();
    expected.i32(3).string("method PRIVATE_FIXTURE\nuntrusted");
    send("PRIVATE_FIXTURE\nuntrusted","key",expected);
    let mut ping=owner();
    let ok=ping.answer(&Call{uid:10101,node:NODE,code:PING,parcel:&[],objects:&[]});
    assert!(ok.bytes.is_empty());
    let status=ping.answer(&Call{uid:10101,node:7,code:CALL,parcel:&[],objects:&[]});
    assert_eq!(status.bytes,(-74i32).to_le_bytes());
}
""")
        self.assertEqual(lines, [
            "settings-authority: unanswered code=21 uid=10101 database=3",
            "settings-authority: unknown code=21 uid=10101",
        ])

    def test_write(self):
        lines = self.check_output(SEND + r"""
pub(crate) fn run(){
    for method in ["PUT_global","PUT_secure"]{
        let mut expected=Writer::default();
        expected.i32(-1).string("Permission denial, must have one of: [android.permission.WRITE_SECURE_SETTINGS]").i32(0);
        send(method,"PRIVATE_FIXTURE",expected);
    }
}
""", audit=True)
        self.assertEqual(lines, ["settings-authority: refused code=21 uid=10101 exception=-1"] * 2)

    def test_generation(self):
        lines = self.check_output("pub(crate) fn run(){Generations::default().probe_failure();}", generation_probe=r"""
impl Generations {
    // The injected function must live inside generation, next to track_with.
    pub(super) fn probe_failure(&mut self) {
        let result=self.track_with("PRIVATE_FIXTURE",||Err(io::Error::other("PRIVATE_FIXTURE")));
        assert!(result.is_none() && self.backing.is_none() && self.indices.is_empty());
        assert_eq!(self.track("key").unwrap().0,0);
    }
}
""")
        self.assertEqual(lines, ["settings-authority: generation tracker unavailable kind=Other"])
