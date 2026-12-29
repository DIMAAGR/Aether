"""Seal one PythonCases attempt. Only the adapter may approve a test."""
from hashlib import sha256
import json
import math
import time

from . import python_case


def _identity(adapter, case_id):
    report = adapter._report
    method = report["python"].get(case_id)
    if not method:
        raise ValueError("expected an ID from the Python preflight")
    adapter._verify(method)
    control = adapter._expected.get(case_id)
    negative = None
    if control:
        stream, literal, count = control
        negative = dict(stream=stream, sha256=sha256(literal).hexdigest(), count=count)
    return dict(id=case_id, method=method, negative=negative,
                manifest_sha256=report["manifest_sha256"],
                diagnostics_sha256=report["diagnostics_sha256"])


def _write(path, value):
    data = json.dumps(value, sort_keys=True, allow_nan=False).encode() + b"\n"
    with path.open("xb") as out:
        out.write(data)
    return sha256(data).hexdigest()


def _regular(path):
    if path.is_symlink() or not path.is_file() or path.stat().st_nlink != 1:
        raise ValueError("not a private evidence file")
    return path


def _files(directory):
    """One fixed origin per artifact, including missing parts of interrupted runs."""
    if directory.is_symlink():
        raise ValueError("unexpected attempt directory")
    child = directory / "case"
    if child.is_symlink() or (child.exists() and not child.is_dir()):
        raise ValueError("unexpected child directory")
    files = {}
    for name in ("start.json", "case/stdout.log", "case/stderr.log", "case/unittest.json", "case/result.json"):
        path = directory / name
        if not path.exists() and not path.is_symlink():
            continue
        digest = sha256()
        size = 0
        with _regular(path).open("rb") as stream:
            for chunk in iter(lambda: stream.read(65536), b""):
                digest.update(chunk)
                size += len(chunk)
        files[name] = dict(size=size, sha256=digest.hexdigest())
    return files


def _causes(child, result):
    """Explain, never reinterpret, the adapter's decision."""
    causes = []
    if not result["stable"]:
        causes.append("source-drift")
    if result["status"] == "timeout":
        causes.append("timeout")
    if result["returncode"]:
        causes.append("signal" if result["returncode"] < 0 else "exit")
    if not result["diagnostics_ok"]:
        causes.append("diagnostics")
    try:
        events = json.loads((child / "unittest.json").read_bytes())
        causes.extend(key for key in ("skipped", "failures", "errors", "expected", "unexpected") if events[key])
    except FileNotFoundError:
        causes.append("missing-unittest")
    except (KeyError, TypeError, ValueError):
        causes.append("invalid-unittest")
    if not causes and result["status"] != "passed":
        causes.append("unittest")
    return causes


def _observed(adapter, identity, child, result):
    """Refuse to seal a success whose underlying receipt no longer agrees."""
    method = identity["method"]
    if (json.loads(_regular(child / "result.json").read_bytes()) != result
            or result["id"] != identity["id"]
            or result["manifest_sha256"] != identity["manifest_sha256"]
            or result["name"] != method["name"]
            or result["module_sha256"] != method["module_sha256"]):
        raise ValueError("inconsistent result identity")
    causes = _causes(child, result)
    if result["status"] == "passed":
        if (causes or python_case._status(child / "unittest.json", result["name"], result["pid"],
                                          result["module_sha256"]) != "passed"
                or not python_case._diagnostics(child, adapter._expected.get(result["id"]))):
            raise ValueError("inconsistent success evidence")
        adapter._verify(method)
    return dict(status=result["status"], returncode=result["returncode"], causes=causes)


def record(adapter, case_id, directory, *, timeout):
    """Reserve before dispatch. The caller keeps the digest outside this attempt."""
    if not math.isfinite(timeout) or timeout <= 0:
        raise ValueError("expected a finite positive timeout")
    identity = _identity(adapter, case_id)
    directory.mkdir(mode=0o700)
    start = dict(**identity, timeout_s=timeout, started_ns=time.monotonic_ns())
    stamp = _write(directory / "start.json", start)
    child = directory / "case"
    try:
        result = adapter.run(case_id, child, timeout=timeout)
    except (OSError, ValueError) as error:
        receipt = dict(status="failed", returncode=None, causes=["infrastructure"],
                       error=type(error).__name__, errno=getattr(error, "errno", None))
    else:
        if not isinstance(result, dict):
            raise ValueError("missing adapter result")
        receipt = None
    files = _files(directory)
    if files.get("start.json", {}).get("sha256") != stamp:
        raise ValueError("attempt header changed")
    if receipt is None:
        receipt = _observed(adapter, identity, child, result)
    receipt.update(version=1, id=case_id, files=files, finished_ns=time.monotonic_ns())
    return receipt, _write(directory / "receipt.json", receipt)


def verify(adapter, case_id, directory, digest):
    """Return the historical status only when its evidence and source still match."""
    if directory.is_symlink():
        raise ValueError("unexpected attempt directory")
    data = _regular(directory / "receipt.json").read_bytes()
    if sha256(data).hexdigest() != digest:
        raise ValueError("wrong receipt digest")
    receipt = json.loads(data)
    if receipt["version"] != 1 or receipt["id"] != case_id or _files(directory) != receipt["files"]:
        raise ValueError("evidence drift")
    start = json.loads(_regular(directory / "start.json").read_bytes())
    if any(start[k] != value for k, value in _identity(adapter, case_id).items()):
        raise ValueError("different campaign or diagnostic contract")
    return receipt
