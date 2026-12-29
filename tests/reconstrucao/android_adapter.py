"""Focused E58 controls. Load only the hosted entry, never the Lab driver."""
from contextlib import ExitStack, contextmanager, redirect_stderr
from io import StringIO
import os
from pathlib import Path
import runpy
import shutil
import socket
import sys
import tempfile
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[2]
ADAPTER = Path("tools/android_session")


def hosted(root=ROOT):
    return runpy.run_path(str(root / ADAPTER / "session.py"),
                          init_globals={"HOSTED": ("worker", "presenter")})


class Endpoint:
    def __init__(self, channel):
        self.channel = channel
        self.reads = self.closes = 0

    def fileno(self):
        self.reads += 1
        return self.channel.fileno()

    def close(self):
        self.closes += 1
        self.channel.close()


class AndroidAdapter(unittest.TestCase):
    def peer(self, method, role, marker, *flags):
        start = hosted()[method]
        logs = Path("not-opened")
        token = object()

        class Registered(Exception):
            pass

        for refusal in (False, True):
            with self.subTest(refusal=refusal), ExitStack() as cleanup:
                parent, remote = map(cleanup.enter_context, socket.socketpair())
                remote.settimeout(1)
                endpoint = Endpoint(parent)
                controls = []

                @contextmanager
                def worker(control, directory, name):
                    self.assertEqual((directory, name), (logs, role))
                    self.assertNotEqual(parent.fileno(), control.fileno())
                    self.assertGreaterEqual(parent.fileno(), 0)
                    self.assertEqual(remote.recv(1), marker)
                    controls.append(control)
                    if refusal:
                        raise OSError("entry refused")
                    yield token

                def registered(child, path, line):
                    self.assertIs(child, token)
                    self.assertEqual(path, logs / (role + ".stdout"))
                    self.assertEqual(parent.fileno(), -1)
                    controls[0].sendall(b"!")
                    self.assertEqual(remote.recv(1), b"!")
                    raise Registered

                with patch.dict(start.__globals__, hosted_worker=worker, await_line=registered):
                    with ExitStack() as stack:
                        with self.assertRaises(OSError if refusal else Registered) as outcome:
                            start("worker", logs, stack, [endpoint], *flags)
                        if refusal:
                            self.assertEqual(str(outcome.exception), "entry refused")
                        self.assertEqual((endpoint.reads, endpoint.closes), (1, 1))
                        self.assertEqual(parent.fileno(), -1)
                self.assertEqual(controls[0].fileno(), -1)
                self.assertEqual(remote.recv(1), b"")

    def test_audio(self):
        self.peer("start_audio_policy", "audio", b"A", True, False, False, False)

    def test_netd(self):
        self.peer("start_netd", "netd", b"N", True)

    def test_health(self):
        self.peer("start_health", "health", b"H")

    def test_selection(self):
        session = hosted()
        classify = session["_classify_activity"]

        class Request(list):
            reads = 0

            def __len__(self):
                self.reads += 1
                return super().__len__()

        class Catalog(set):
            lookups = 0

            def __contains__(self, key):
                self.lookups += 1
                return super().__contains__(key)

        digest = next(iter(session["VISUAL_FILES"]))
        for size in range(5):
            for mode in ("direct", "hosted"):
                for bits in range(32):
                    lab, setup, reopen, known, component = (bool(bits & (1 << i)) for i in range(5))
                    request = Request(["dir", digest if known else "unknown", "cert", "extra"][:size])
                    catalog = Catalog([digest])
                    launched = size == 3
                    visible = launched and not setup and known
                    provision = (not lab and setup and launched and mode == "direct"
                                 and reopen and known and component)
                    install = not lab and mode == "hosted" and not reopen and size == 2 and known
                    result = classify(request, mode, reopen, lab, setup, component, catalog)
                    self.assertEqual(result, (launched, visible, provision, install))
                    self.assertLessEqual(request.reads, 1)
                    self.assertLessEqual(catalog.lookups, 1)
                    self.assertEqual(session["hosted_visual_install"](request, mode, reopen, lab), install)
        self.assertEqual(classify(None, "hosted", False, False, False, None, {}),
                         (False, False, False, False))

    def test_profile(self):
        session = hosted()
        parse = session["parse_profile"]
        argv = ["adapter", "--logs", "tmp", "--scheduler"]
        with patch.object(sys, "argv", argv):
            parser, args = parse()
        self.assertEqual(parser.description, session["__doc__"])
        self.assertEqual((args.logs, args.scheduler), (Path("tmp"), True))
        for options, expected in [
            (["--parcels"], "--parcels"),
            (["--system-providers", "--installd-death"], "--installd-death requires --aosp-profile"),
            (["--audio-parameters"], "--audio-parameters requires --audio-policy"),
            (["--core-admission"], "Core admission requires a direct launch"),
        ]:
            with patch.object(sys, "argv", argv + options), redirect_stderr(StringIO()) as errors:
                with self.assertRaises(SystemExit) as result:
                    parse()
            self.assertEqual(result.exception.code, 2)
            self.assertIn(expected, errors.getvalue().splitlines()[-1])
        self.assertEqual(Path(session["_profile_arguments"].__code__.co_filename).name, "profiles.py")

    def test_bundle(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            locks = Path("tests/fixtures/visual-probes")
            for directory, files in [
                (locks, ["signed.lock", "verified.lock"]),
                (Path("src/subsystems/android"), ["admitted-apps.lock"]),
                (ADAPTER, ["hosted.py", "session.py", "transport.py", "profiles.py", "readiness.py"]),
            ]:
                (root / directory).mkdir(parents=True)
                for name in files:
                    shutil.copyfile(ROOT / directory / name, root / directory / name)
            for name in ("profiles.py", "transport.py", "readiness.py"):
                (root / name).write_text("raise AssertionError('shadow module')")
            before = list(sys.path)
            original = Path.cwd()
            try:
                os.chdir(root)
                session = hosted(root)
                (root / "src/subsystems/android/admitted-apps.lock").unlink()
                with self.assertRaises(FileNotFoundError) as missing:
                    hosted(root)
                self.assertEqual(Path(missing.exception.filename).name, "admitted-apps.lock")
            finally:
                os.chdir(original)
            self.assertEqual(sys.path, before)
            self.assertEqual(session["ROOT"], root)
            for function in ("_profile_arguments", "_classify_activity", "_launch_peer"):
                self.assertEqual(Path(session[function].__code__.co_filename).parent, root / ADAPTER)

    # Table reads are counted at the filesystem boundary, including module startup.
    def test_tables(self):
        reads = []
        original = Path.read_text

        def read(path, *args, **kwargs):
            if path.suffix == ".lock":
                reads.append(path.name)
            return original(path, *args, **kwargs)

        with patch.object(Path, "read_text", read):
            session = hosted()
            self.assertCountEqual(reads, ["verified.lock", "signed.lock", "admitted-apps.lock"])
            self.assertEqual(session["admitted_rows"](), session["VISUAL_ROWS"])
            self.assertEqual(len(reads), 6)
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            registry = root / "admitted-apps.lock"
            registry.write_text("z external.apk signer org.example 3 Activity 36\n")
            (root / "signed.lock").write_text("a test.apk\n")
            verified = root / "verified.lock"
            pin = "a test.apk signer example 1 Activity\n"
            loader = session["admitted_rows"]
            with patch.dict(loader.__globals__, ADMITTED=registry, VISUAL_ROOT=root):
                verified.write_text(pin)
                rows = loader()
                self.assertEqual(list(rows), ["a", "z"])
                self.assertEqual((rows["a"][-1], rows["z"][-1]), ("35", "36"))
                for bad in (pin * 2, pin.replace("test.apk", "missing.apk")):
                    verified.write_text(bad)
                    with self.assertRaises(ValueError):
                        loader()

    def test_short_circuit(self):
        select = hosted()["hosted_visual_install"]
        for mode, reopen, lab in (("direct", False, False), ("hosted", True, False),
                                  ("hosted", False, True)):
            self.assertFalse(select(object(), mode, reopen, lab))
