"""Only invented artifacts and fabricated terse listings, never Rust or Cargo."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from tools.architecture.rust_case import RustCases


NAME = "m::reconstrucao::one"
SECOND = "m::reconstrucao::two"
UNRELATED = "elsewhere::unused"
SNAPSHOT = "c" * 64
HEADER = "id\ttarget\tname\tfeatures\n"
FAKE = """import os, sys, time
from pathlib import Path
Path("args").write_bytes(b"\\0".join(a.encode() for a in sys.argv))
mode = Path("mode").read_text()
name = sys.argv[1]
if mode == "wait":
    assert os.getpid() == os.getsid(0)
    os.write(1,b"partial")
    time.sleep(15)
if mode == "empty": sys.exit(0)
if mode == "wrong": name = 'm::reconstrucao::other'
if mode == "mutate": Path("target/cli").write_bytes(b"changed")
if mode == "extra": print("test other ... ok")
if mode == "fatal": os.write(2,b'SIGABRT')
if mode == "oversize": print("x"*2000)
if mode == "bytes": os.write(2,b'\\xff')
print("running 1 test")
print(f"test {name} ... ok")
print("test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s")
if mode == "kill":
    sys.stdout.flush()
    os.kill(os.getpid(),9)
if mode == "exit": sys.exit(7)
"""


def info(root, path):
    return (path, sha256((root / path).read_bytes()).hexdigest())


class RustAdapter(unittest.TestCase):
    def setUp(self):
        private = tempfile.TemporaryDirectory()
        self.addCleanup(private.cleanup)
        self.root = Path(private.name).resolve()
        self.manifest = self.root / "tests/reconstrucao/cases.tsv"
        self.manifest.parent.mkdir(parents=True)
        self.binary = self.root / "target/standin"
        self.binary.parent.mkdir()
        self.binary.write_text(f"#!{sys.executable}\n" + FAKE)
        self.binary.chmod(0o700)
        self.cli = self.root / "target/cli"
        self.cli.write_bytes(b"placeholder")
        self.cli.chmod(0o700)
        self.args = self.root / "args"
        self.mode = self.root / "mode"
        self.mode.write_text("ok")
        self.make_catalog()

    def make_catalog(self, integration=False):
        self.manifest.write_text(HEADER + (
            f"X\ttest:reconstrucao\t{NAME}\t-\n" if integration else
            f"X\tlib\t{NAME}\ta,b\nY\tlib\t{SECOND}\tb,a\n"
            f"Other\tlib\t{NAME}\t-\nZ\tbin:aether\t{NAME}\ta,b\nP\tpython\tt.C.test_a\t-\n"))
        self.build = dict(returncode=0, profile="test", target="test:reconstrucao" if integration else "lib",
                          features="-" if integration else "a,b", snapshot_sha256=SNAPSHOT,
                          manifest_sha256=sha256(self.manifest.read_bytes()).hexdigest(),
                          artifact=info(self.root,"target/standin"),
                          cli=info(self.root,"target/cli") if integration else None)
        self.full = self.receipt([NAME] if integration else [NAME, SECOND, UNRELATED])
        self.ignored = self.receipt([] if integration else [UNRELATED], ignored=True)

    def receipt(self, names, ignored=False):
        options = ["--ignored"] if ignored else []
        command = [str(self.binary), *options, "--list", "--format", "terse"]
        return (self.build["artifact"][1], subprocess.CompletedProcess(
            command, 0, "".join(f"{n}: test\n" for n in names).encode(), b""))

    def bind(self, **changes):
        args = dict(snapshot_sha256=SNAPSHOT, profile="test", build=self.build,
                    listing=self.full, ignored=self.ignored)
        return RustCases(self.root, **(args | changes))

    def attempt(self, adapter, mode="ok", key="X"):
        self.mode.write_text(mode)
        return adapter.run(key, self.root / mode, timeout=1 if mode=="wait" else 10,
                           max_output_bytes=1024)

    def test_identity(self):
        runner = self.bind()
        for change in (dict(returncode=1), dict(profile="release"), dict(snapshot_sha256="a"*64),
                       dict(features="a"), dict(manifest_sha256="a"*64), dict(cli=("other","")),
                       dict(artifact=("target/standin","e"*64))):
            with self.assertRaises(ValueError):
                self.bind(build=self.build | change)
        alias = self.binary.with_name("alias")
        alias.symlink_to(self.binary)
        with self.assertRaises(ValueError):
            self.bind(build=self.build | {"artifact": info(self.root,"target/alias")})
        self.manifest.write_text(HEADER)
        with self.assertRaises(ValueError):
            self.attempt(runner)
        self.make_catalog(integration=True)
        with self.assertRaises(ValueError):
            self.bind(build=self.build | {"cli": None})
        runner = self.bind()
        self.assertEqual(self.attempt(runner,"mutate")["status"],"failed")
        with self.assertRaises(ValueError):
            self.attempt(runner)
        self.make_catalog()
        runner = self.bind()
        self.binary.write_bytes(self.binary.read_bytes()+b"\n")
        with self.assertRaises(ValueError):
            self.attempt(runner)

    def test_catalog(self):
        self.assertEqual(set(self.bind().names), {NAME,SECOND})
        for names in ([NAME], [NAME,SECOND,NAME], [NAME,SECOND+" "]):
            with self.assertRaises(ValueError):
                self.bind(listing=self.receipt(names))
        for names in ([SECOND], ["unknown"], [UNRELATED,UNRELATED]):
            with self.assertRaises(ValueError):
                self.bind(ignored=self.receipt(names,True))
        for field, value in (("returncode",1), ("stderr",b"SIGBUS"), ("stdout",b"malformed"),
                             ("args",[str(self.binary),"--list"])):
            listing = deepcopy(self.full)
            setattr(listing[1],field,value)
            with self.assertRaises(ValueError):
                self.bind(listing=listing)
        with self.assertRaises(ValueError):
            self.bind(ignored=("d"*64,self.ignored[1]))
        self.make_catalog(integration=True)
        with self.assertRaises(ValueError):
            self.bind(listing=self.receipt([NAME,UNRELATED]))
        self.assertFalse(self.args.exists())

    def test_selection(self):
        runner = self.bind()
        for invalid in ("missing","Other","Z","P",NAME,"--ignored"):
            with self.assertRaises(ValueError):
                self.attempt(runner,key=invalid)
        self.assertFalse(self.args.exists())
        result = self.attempt(runner,"bytes","Y")
        self.assertEqual(result["status"],"passed")
        self.assertEqual(self.args.read_bytes().split(b"\0"),
                         [str(self.binary).encode(),SECOND.encode(),b"--exact",b"--nocapture"])
        self.assertEqual((self.root / "bytes/stderr.log").read_bytes(),b"\xff")
        self.assertEqual(result["artifact_sha256"],self.build["artifact"][1])
        self.assertEqual(json.loads((self.root / "bytes/result.json").read_bytes()),result)
        with self.assertRaises(FileExistsError):
            self.attempt(runner,"bytes")

    def test_outcomes(self):
        runner = self.bind()
        self.assertEqual(self.attempt(runner)["status"],"passed")
        for mode in ("wrong","empty","fatal","exit","extra","oversize","kill","wait"):
            with self.subTest(mode=mode):
                result = self.attempt(runner,mode)
                self.assertEqual(result["status"],"timeout" if mode=="wait" else "failed")
                if mode in ("kill","wait"):
                    self.assertLess(result["returncode"],0)
                if mode == "exit":
                    self.assertEqual(result["returncode"],7)
                if mode == "oversize":
                    self.assertGreater((self.root / mode / "stdout.log").stat().st_size,1024)
                if mode == "wait":
                    self.assertEqual((self.root / mode / "stdout.log").read_bytes(),b"partial")
