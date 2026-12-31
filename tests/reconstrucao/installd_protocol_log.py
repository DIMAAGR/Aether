"""Keep the installd boot failure signal without echoing the Binder exception."""
import ast
import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from . import installd
from .constant_modules import CORE
from .selecao import ROOT


CASES = r"""
fn refused(code:u32,uid:u32,parcel:&Writer,exception:i32,message:&str,status:Option<i32>){
    let mut expected=Writer::default();
    expected.i32(exception).string(message).i32(0);
    if let Some(errno)=status { expected.i32(errno); }
    assert_eq!(invoke(code,uid,parcel,&[]),expected.bytes);
    assert_eq!(EFFECTS.load(Relaxed),0);
}
fn main(){
    let unknown=u32::MAX;
    refused(unknown,98765,&Writer::default(),EX_SECURITY,"unexpected interface token",None);
    refused(unknown,98765,&request(),EX_UNSUPPORTED_OPERATION,"unknown transaction 4294967295",None);
    let code=transaction("createAppData");
    refused(code,98765,&request(),EX_SECURITY,"UID 98765 is not expected UID 1000",None);
    refused(code,AID_SYSTEM,&request(),EX_BAD_PARCELABLE,"malformed createAppData",None);
    let mut bad=args("dev.private"); bad.user=-91;
    let mut body=request(); item(&mut body,&bad,false);
    refused(code,AID_ROOT,&body,EX_SERVICE_SPECIFIC,"userId invalid: -91",Some(22));
    refused(transaction("dexopt"),AID_SYSTEM,&request(),EX_SERVICE_SPECIFIC,"dexopt is not ported",Some(38));
    assert_eq!(invoke(transaction("invalidateMounts"),AID_ROOT,&request(),&[]),[0;4]);
    assert_eq!(EFFECTS.load(Relaxed),0);
}
"""


def boot_guard():
    """Read only the independent failure predicate, without running session.py."""
    source = (ROOT / "tools/android_session/session.py").read_text()
    owner = next(node for node in ast.parse(source).body
                 if isinstance(node, ast.FunctionDef) and node.name == "check_installd_boot")
    branch, = [node for node in owner.body if isinstance(node, ast.If)
               and "InstallerException" in ast.unparse(node.test)]
    assert isinstance(branch.body[0], ast.Raise)
    assert isinstance(branch.test, ast.BoolOp) and isinstance(branch.test.op, ast.Or)
    needles = []
    for comparison in branch.test.values:
        assert isinstance(comparison, ast.Compare) and len(comparison.ops) == 1
        assert isinstance(comparison.ops[0], ast.In)
        name, = comparison.comparators
        needles.append((ast.literal_eval(comparison.left), name.id))

    def rejects(service, transcript=""):
        fields = {"service": service, "transcript": transcript}
        return any(needle in fields[name] for needle, name in needles)

    return rejects


class InstalldProtocolLog(unittest.TestCase):
    def run_protocol(self, broken=False):
        with patch.object(installd, "pilot") as collect:
            installd.protocol(CASES)
        collect.assert_called_once()
        with tempfile.TemporaryDirectory() as directory:
            source, = collect.call_args.args
            Path(directory, "main.rs").write_text("#![allow(dead_code,unused_imports)]\n" + CORE + source)
            subprocess.run(["rustc", "--edition", "2024", "main.rs"], cwd=directory, check=True)
            if broken:
                read, write = os.pipe()
                os.close(read)
                with os.fdopen(write, "wb") as pipe:
                    child = subprocess.run(["./main"], cwd=directory, stdout=subprocess.PIPE, stderr=pipe)
            else:
                child = subprocess.run(["./main"], cwd=directory, capture_output=True)
            self.assertEqual(child.returncode, 0)
            self.assertEqual(child.stdout, b"")
            return child.stderr

    def test_refusal(self):
        output = self.run_protocol()
        self.assertEqual(output, b"level=WARN event=installd.failed method=unknown exception=-1 status=0\n"
                         b"level=WARN event=installd.failed method=unknown exception=-7 status=0\n"
                         b"level=WARN event=installd.failed method=createAppData exception=-1 status=0\n"
                         b"level=WARN event=installd.failed method=createAppData exception=-2 status=0\n"
                         b"level=WARN event=installd.failed method=createAppData exception=-8 status=22\n"
                         b"level=WARN event=installd.failed method=dexopt exception=-8 status=38\n")
        rejects = boot_guard()
        for line in output.decode().splitlines():
            self.assertTrue(rejects(line))

    def test_broken_pipe(self):
        self.run_protocol(broken=True)

    def test_boot_marker(self):
        rejects = boot_guard()
        self.assertFalse(rejects("level=WARN event=installd.io operation=sdk-sandbox kind=PermissionDenied"))
        self.assertTrue(rejects("status: Err("))
        self.assertTrue(rejects("", "InstallerException"))
        marker = re.search(r'"level=WARN event=(installd\.\w+) method=', installd.PROTOCOL)
        self.assertIsNotNone(marker)
        self.assertTrue(rejects(marker[1]))
        self.assertFalse(rejects("installd.refused"))
