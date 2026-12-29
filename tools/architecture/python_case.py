"""One exact campaign unittest per isolated interpreter. No suite entry point."""
from hashlib import sha256
import importlib.util
from inspect import unwrap
import json
import math
import os
from pathlib import Path
import signal
import subprocess
import sys
import time
import unittest

if __package__:
    from . import focused, reconstruction_catalog


class _Result(unittest.TextTestResult):
    """unittest treats some skipped and expected failures as successful."""
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        self.started = []
        self.stopped = []
        self.successes = []

    def startTest(self, test):
        self.started.append(test.id())
        super().startTest(test)

    def stopTest(self, test):
        self.stopped.append(test.id())
        super().stopTest(test)

    def addSuccess(self, test):
        self.successes.append(test.id())
        super().addSuccess(test)


def _worker():
    """Internal launch from PythonCases only. Execute the exact verified bytes."""
    name, digest, receipt = sys.argv[1:]
    module, cls, method = name.rsplit(".", 2)
    root = Path.cwd()
    source = root.joinpath(*module.split(".")).with_suffix(".py")
    if source.resolve() != source or not source.is_file():
        raise ValueError("unexpected module origin")
    data = source.read_bytes()
    if sha256(data).hexdigest() != digest:
        raise ValueError("stale module")
    # These are namespace packages. An installed 'tests' package must not
    # substitute its own helpers or run a package initializer during selection.
    for package in ("tests", "tools"):
        spec = importlib.util.spec_from_loader(package, loader=None, is_package=True)
        local = importlib.util.module_from_spec(spec)
        local.__path__ = [str(root / package)]
        sys.modules[package] = local
    spec = importlib.util.spec_from_file_location(module, source)
    loaded = importlib.util.module_from_spec(spec)
    sys.modules[module] = loaded
    sys.argv[:] = [str(source)]
    exec(compile(data, str(source), "exec"), loaded.__dict__)
    case_type = vars(loaded)[cls]
    if (not issubclass(case_type, unittest.TestCase) or case_type.__module__ != module
            or case_type.__qualname__ != cls or method not in vars(case_type)):
        raise ValueError("unexpected case class")
    case = case_type(method)
    # TestCase.id() alone still reports the requested name if the class
    # assigned a different method after definition. Unwrap skip decorators.
    actual = unwrap(getattr(case, method))
    if (case.id() != name or actual.__module__ != module or actual.__qualname__ != f"{cls}.{method}"
            or actual.__code__.co_name != method or actual.__code__.co_filename != str(source)):
        raise ValueError("unexpected case identity")
    result = unittest.TextTestRunner(resultclass=_Result).run(unittest.TestSuite([case]))
    outcome = dict(name=name, module_sha256=digest, pid=os.getpid(), count=result.testsRun,
                   started=result.started, stopped=result.stopped, successes=result.successes,
                   skipped=len(result.skipped), failures=len(result.failures), errors=len(result.errors),
                   expected=len(result.expectedFailures), unexpected=len(result.unexpectedSuccesses))
    with Path(receipt).open("x", encoding="utf-8") as file:
        json.dump(outcome, file)
    return int(not result.wasSuccessful())


def _contract(rule):
    stream, literal, count = rule
    if (stream not in ("stdout", "stderr") or not isinstance(literal, bytes)
            or b"\n" in literal or b"\r" in literal or type(count) is not int or count < 1
            or len(list(focused.FATAL.finditer(literal))) != 1):
        raise ValueError("invalid negative control")
    return stream, literal, count


def _diagnostics(directory, expected):
    """Inspect both raw streams, matching an approved negative by exact line."""
    seen = 0
    for stream in ("stdout", "stderr"):
        with (directory / (stream + ".log")).open("rb") as file:
            for line in file:
                if focused.FATAL.search(line):
                    if not expected or stream != expected[0] or line.removesuffix(b"\n") != expected[1]:
                        return False
                    seen += 1
    return seen == (expected[2] if expected else 0)


def _status(receipt, name, pid, digest):
    try:
        data = json.loads(receipt.read_bytes())
        if (data["name"] != name or data["pid"] != pid or data["module_sha256"] != digest
                or any(data[k] for k in ("expected", "unexpected", "errors", "failures"))):
            return "failed"
        if data["skipped"]:
            return "skipped"
        if data["count"] == 1 and all(data[k] == [name] for k in ("started", "stopped", "successes")):
            return "passed"
    except (OSError, ValueError, TypeError, KeyError):
        pass
    return "failed"


def _wait(child, timeout):
    """Reap the worker even on interruption. Return whether its deadline elapsed."""
    try:
        child.wait(timeout=timeout)
        return False
    except subprocess.TimeoutExpired:
        return True
    finally:
        if child.returncode is None:
            # The child is the unreaped leader of this new session.
            # Do not signal a process group inherited from the parent.
            try:
                os.killpg(child.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            child.wait()


class PythonCases:
    """Preflight once per stable tree. Each call must reserve a fresh evidence directory."""
    def __init__(self, root, *, expected=None):
        self.root = root.resolve()
        self._report = reconstruction_catalog.inspect(self.root)
        self._expected = {key: _contract(rule) for key, rule in (expected or {}).items()}
        if self._expected.keys() - self._report["python"].keys():
            raise ValueError("unregistered negative control")

    def _verify(self, entry):
        for file, digest in [
                ("tests/reconstrucao/cases.tsv", self._report["manifest_sha256"]),
                ("tools/architecture/diagnostic_methods.tsv", self._report["diagnostics_sha256"]),
                (entry["source"], entry["module_sha256"])]:
            path = self.root / file
            if path.resolve() != path or not path.is_file() or sha256(path.read_bytes()).hexdigest() != digest:
                raise ValueError("campaign changed after preflight")

    def run(self, case_id, directory, *, timeout):
        entry = self._report["python"].get(case_id)
        if not entry or not math.isfinite(timeout) or timeout <= 0:
            raise ValueError("expected one registered Python case and a finite positive timeout")
        self._verify(entry)
        directory = directory.absolute()
        directory.mkdir(mode=0o700)
        name, digest = entry["name"], entry["module_sha256"]
        receipt = directory / "unittest.json"
        command = [sys.executable, "-I", "-B", "-c",
                   "import runpy,sys; sys.exit(runpy.run_path(sys.argv.pop(1))['_worker']())",
                   str(Path(__file__).resolve()), name, digest, str(receipt)]
        start = time.monotonic_ns()
        with (directory / "stdout.log").open("xb") as out, (directory / "stderr.log").open("xb") as err:
            child = subprocess.Popen(command, stdout=out, stderr=err, cwd=self.root,
                                     stdin=subprocess.DEVNULL, start_new_session=True)
            timed_out = _wait(child, timeout)
        duration = time.monotonic_ns() - start
        diagnostics_ok = _diagnostics(directory, self._expected.get(case_id))
        status = _status(receipt, name, child.pid, digest)
        if child.returncode or not diagnostics_ok:
            status = "failed"
        if timed_out:
            status = "timeout"
        try:
            self._verify(entry)
            stable = True
        except (OSError, ValueError):
            stable = False
            status = "failed"
        result = dict(id=case_id, name=name, module_sha256=digest, pid=child.pid,
                      manifest_sha256=self._report["manifest_sha256"], elapsed_ns=duration,
                      returncode=child.returncode, status=status, stable=stable,
                      diagnostics_ok=diagnostics_ok)
        with (directory / "result.json").open("x", encoding="utf-8") as file:
            json.dump(result, file, sort_keys=True)
        return result
