"""Private visual launch, with independent supervision and diagnostic retention."""
from contextlib import contextmanager
import os
from pathlib import Path
import re
import runpy
import sys
import tempfile

ANDROID = re.compile(r"^\d\d-\d\d [\d:.]+\s+\d+\s+\d+\s+([A-Z])\s")
HOST = re.compile(r"^(?:\S+\s+)?(error|erro|fatal|warning|warn|panic)(?:\b|:)", re.I)


def category(line):
    if line.startswith(("policy ", "avc:")):
        return "policy"
    match = ANDROID.match(line)
    if match:
        return {"E": "err", "F": "err", "W": "warn"}.get(match[1])
    match = HOST.match(line)
    if match:
        return "warn" if match[1].lower().startswith("warn") else "err"
    return None


@contextmanager
def diagnostics(path):
    # Includes native policy stderr inherited by subprocesses. Worker contract
    # channels remain independent until the supervisor has joined the children.
    saved = os.dup(2)
    try:
        with path.open("xb") as stream:
            os.dup2(stream.fileno(), 2)
            yield
    finally:
        os.dup2(saved, 2)
        os.close(saved)


def publish(root, dest, selected, failure):
    dest.mkdir(mode=0o700)
    output = dest / "filtered.log"
    with output.open("x") as stream:
        def emit(text):
            text = "".join(c for c in text if c.isprintable())
            print(text, file=stream)
            print(text, file=sys.stderr)
        for path in sorted(root.glob("*.stderr")):
            with path.open(errors="replace") as source:
                for line in source:
                    key = category(line)
                    if key in selected:
                        emit(f"[{key}] {path.stem} {line}")
        if failure and "err" in selected:
            emit(f"[err] supervisor {failure}")
    print(f"log {output}", file=sys.stderr)


def main():
    driver, presenter, mode = sys.argv[1:4]
    del sys.argv[1:4]
    if not all(Path(path).is_absolute() and Path(path).is_file() for path in (driver, presenter)):
        raise RuntimeError("missing prebuilt host")
    session = runpy.run_path(str(Path(__file__).with_name("session.py")),
                             init_globals={"HOSTED": (driver, presenter)})
    def launch():
        parser, args = session["parse_profile"]()
        if (not args.system_server_bootstrap or not args.install_activity
                or args.install_activity[1] not in session["VISUAL_FILES"] or not args.keystore
                or args.artd_verify or args.launch_mode not in ("hosted", "direct")):
            parser.error("unsupported hosted profile")
        session["bootstrap"](parser, args, driver)

    if mode == "full":
        launch()
        return
    selected = set(mode.split(",")) if mode != "off" else set()
    if not selected <= {"err", "warn", "policy"}:
        raise ValueError("unknown log filter")
    index = sys.argv.index("--logs") + 1
    dest = Path(sys.argv[index])
    # The current Android adapter still consumes transcripts for readiness,
    # shutdown and authorization. Scratch state is private even on failure.
    with tempfile.TemporaryDirectory(prefix=".run-", dir=dest.parent) as temp:
        root = Path(temp)
        work = root / "session"
        sys.argv[index] = str(work)
        failure = None
        try:
            with diagnostics(root / "host.stderr"):
                launch()
        except Exception as error:
            failure = error
            # Retain a bounded terminal reason even if scratch is about to go.
            preview = work / "preview.stdout"
            if preview.is_file():
                with preview.open("rb") as source:
                    source.seek(max(0, preview.stat().st_size - 512))
                    reasons = re.findall(rb"presentation failed or revoked at [0-9]+", source.read())
                if reasons:
                    failure = RuntimeError(f"{error} ({reasons[-1].decode()})")
                    raise failure from error
            raise
        finally:
            if selected:
                if work.is_dir():
                    (root / "host.stderr").rename(work / "host.stderr")
                publish(work if work.is_dir() else root, dest, selected, failure)


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        sys.exit(f"aether run: {error}")
