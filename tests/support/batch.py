"""Ordered test plan. Only explicitly independent cohorts may overlap."""
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor, as_completed
from dataclasses import dataclass
import json
import os
import re
from threading import Lock
from pathlib import Path
import shutil
import sys
import time
import traceback
from typing import Callable
from batch_events import Journal


class Blocked(Exception):
    """An external prerequisite is unavailable. Never count as a pass."""


@dataclass(frozen=True)
class Case:
    name: str
    component: str
    contract: str
    action: Callable[[Path], None]
    needs: tuple = ()
    # Fatal categories (FATAL below) that a negative control provokes on purpose.
    expects: tuple = ()


@dataclass(frozen=True)
class Group:
    title: str
    children: tuple


def flatten(items, prefix=()):
    for item in items:
        if isinstance(item, Group):
            yield from flatten(item.children, (*prefix, item.title))
        else:
            yield Case(item.name, " › ".join((*prefix, item.component)), item.contract, item.action, item.needs,
                       item.expects)


DISPLAY = Lock()


def show(number, case, state, log):
    with DISPLAY:
        render(str(number).zfill(2), case.component, case.contract, state, log)


def render(number, group, title, state, log):
    width = max(42, shutil.get_terminal_size().columns - 1)
    tty = sys.stdout.isatty()
    color = {"APPROVED": 32, "FAILED": 31, "BLOCKED": 33, "RUNNING": 36, "SKIPPED": 33}[state]
    tag = state
    if tty and "NO_COLOR" not in os.environ:
        tag = f"\033[{color}m{state}\033[0m"
    if state != "RUNNING" and tty:
        link = f"\033]8;;{log.resolve().as_uri()}\033\\"
        end = "\033]8;;\033\\"
        if state == "APPROVED":
            tag = link + tag + end
        else:
            tag += f" ({link}SHOW LOG{end})"
    elif state != "RUNNING":
        tag += f" ({log})"
    title = f"{group} · {title}"
    room = width - 26 - len(number)
    if tty and len(title) > room:
        title = title[:room-1] + "…"
    print(f"{number} | {title:<{room}} | {tag}", flush=True)


SESSION = re.compile(r"evidência (/.+/activity-[a-f0-9]{32})")
# LAB sessions are named relative to the checkout and moved into the case
# only after the batch (suite_store.collect): scan them where they are.
LAB_SESSION = re.compile(r"target/differential/aet-030-window-manager-verified-[a-f0-9]{8}")
ROOT = Path(__file__).resolve().parents[2]


def sessions(path, root=None):
    """Sessions under the case, and those its output names before suite_store collects them."""
    found = [path]
    for pattern in ("*/stdout.log", "*/*/stdout.log", "stdout.log"):
        for log in path.glob(pattern):
            for line in log.read_text(errors="replace").splitlines():
                match = SESSION.fullmatch(line.strip())
                folder = Path(match[1]) if match else (
                    (root or ROOT) / line.strip() if LAB_SESSION.fullmatch(line.strip()) else None)
                if folder and folder.is_dir() and not folder.is_symlink():
                    found.append(folder)
    return found


def screen_locked(path):
    # The presenter names a locked macOS session when it revokes, and the CLI
    # repeats it at the end of its failure line (AET-149).
    if not path.is_dir():
        return False
    for log in [*path.glob("stderr.log"), *path.glob("*/stderr.log")]:
        if any(line.rstrip().endswith("(macOS screen locked)")
               for line in log.read_text(errors="replace").splitlines()):
            return True
    return any(
        "screen_locked=1" in log.read_text(errors="replace").splitlines()
        for folder in sessions(path) for log in folder.rglob("preview.stdout"))


# A positive case is never approved on its exit code alone: a fatal failure in
# any session log of the case fails it, even when the supervisor's SIGTERM won
# the race and the expected status was observed. Negative controls declare the
# categories they provoke in Case.expects. Only the location and the category
# are recorded, never the line itself.
FATAL = (
    ("SIGABRT", re.compile(rb"^linux: SIGABRT thread=")),
    ("syscall pendente", re.compile(rb"^linux: syscall pendente ")),
    ("operação fora do perfil", re.compile(rb"fora do perfil")),
    ("JNI fatal", re.compile(rb"JNI DETECTED ERROR|JNI FATAL|Runtime aborting")),
    ("log fatal do Android", re.compile(rb"^\d\d-\d\d \d\d:\d\d:\d\d\.\d+ +\d+ +\d+ F ")),
    ("exceção fatal Java", re.compile(rb"FATAL EXCEPTION")),
    ("sinal fatal", re.compile(rb"Fatal signal \d+")),
    ("ANR Android", re.compile(rb"^\d\d-\d\d \d\d:\d\d:\d\d\.\d+ +\d+ +\d+ [IE] (?:ActivityManager|WindowManager): ANR in ")),
    # Java's default handler: the thread died. Fatal in system_server (RuntimeInit).
    ("exceção não capturada", re.compile(rb'^Exception in thread "')),
)


def fatal(path, expects=()):
    """Unexpected fatal categories in the case's session logs, with file and line."""
    found = []
    seen = set()
    for folder in sessions(path):
        if not folder.is_dir():
            continue
        for stream in sorted({*folder.rglob("*.stderr"), *folder.rglob("stderr.log")}):
            if stream in seen or stream.is_symlink():
                continue
            seen.add(stream)
            with stream.open("rb") as file:
                for number, line in enumerate(file, 1):
                    for label, pattern in FATAL:
                        if label not in expects and pattern.search(line):
                            found.append((label, stream, number))
    return found


def cause(path, error):
    # Record categories only. Never copy application output into the summary.
    for stream in sorted(path.rglob("stderr.log")):
        with stream.open("rb") as file:
            file.seek(max(0, stream.stat().st_size - 8192))
            tail = file.read()
        for marker, label in [(b"unexpected connections to lmkd", "conexão lmkd"),
                              (b"Activity Probe exited", "worker encerrado antes de destroy"),
                              (b"No space left", "espaço em disco"), (b"error[E", "compilação Rust"),
                              (b"Permission denied", "permissão"), (b"Timeout", "prazo excedido"),
                              (b"FileNotFoundError", "arquivo ausente"), (b"AssertionError", "asserção")]:
            if marker in tail:
                return label
    return type(error).__name__


def identifiers(plan):
    return {c.name: n for n, c in enumerate((c for group in plan for c in flatten(group)), 1)}


def run(plan, directory, workers=4, *, numbers=None):
    """Validate the entire dependency graph before running any action."""
    plan = [list(flatten(cohort)) for cohort in plan]
    seen = set()
    for cohort in plan:
        if not cohort:
            raise ValueError("empty cohort")
        for case in cohort:
            if not set(case.needs) <= seen or Path(case.name).name != case.name or case.name in ("", ".."):
                raise ValueError(case.name)
            if not set(case.expects) <= {label for label, _ in FATAL}:
                raise ValueError(f"{case.name}: unknown fatal category")
        current = {case.name for case in cohort}
        if seen & current or len(current) != len(cohort):
            raise ValueError("duplicate case")
        seen.update(current)
    if not seen:
        raise ValueError("empty plan")
    directory.mkdir(mode=0o700)
    journal = Journal(directory)
    print(directory, flush=True)
    if numbers is None:
        numbers = identifiers(plan)
    for group in plan:
        for case in group:
            journal.emit(number=numbers[case.name], name=case.name, component=case.component,
                         contract=case.contract, status="PENDING", log=case.name + ".log")
    state = {}
    failures = defaultdict(list)

    def attempt(case, log):
        started = time.monotonic()
        blocked = [key for key in case.needs if state[key] != "APPROVED"]
        path = directory / case.name
        reason = ""
        with log.open("a") as stream:
            if blocked:
                result = "BLOCKED"
                reason = ", ".join(blocked)
                print("Depende de", reason, file=stream)
            else:
                try:
                    journal.emit(name=case.name, status="RUNNING")
                    case.action(path)
                    result = "APPROVED"
                except Blocked as error:
                    result = "BLOCKED"
                    reason = str(error) or "pré-requisito externo"
                    print(reason, file=stream)
                except Exception as error:
                    traceback.print_exc(file=stream)
                    if screen_locked(path):
                        # An environment prerequisite, never a pass and never a guest failure.
                        result = "BLOCKED"
                        reason = "tela do macOS bloqueada durante a apresentação"
                        print(reason, file=stream)
                    else:
                        result = "FAILED"
                        reason = cause(path, error)
                # ADR 084: a revoked/locked presenter can coexist with a dead
                # guest thread. Preserve both observations, but fail positives.
                try:
                    masked = fatal(path, case.expects)
                except OSError as error:
                    traceback.print_exc(file=stream)
                    if result != "FAILED":
                        result = "FAILED"
                        reason = cause(path, error)
                else:
                    for label, source, number in masked:
                        print(f"falha fatal: {label} em {source}:{number}", file=stream)
                    if masked and result != "FAILED":
                        result = "FAILED"
                        reason = "falha fatal mascarada: " + ", ".join(sorted({m[0] for m in masked}))
            for item in sorted(path.rglob("*.log")):
                print(item, file=stream)
            print(result, file=stream)
        return result, reason, round(time.monotonic() - started, 3)

    with ThreadPoolExecutor(workers) as pool, (directory / "results.jsonl").open("w") as out:
        for cohort in plan:
            jobs = {}
            for case in cohort:
                log = directory / (case.name + ".log")
                log.write_text(f"{case.component} · {case.contract}\n")
                if not sys.stdout.isatty():
                    show(numbers[case.name], case, "RUNNING", log)
            if sys.stdout.isatty():
                print(f"▶ {cohort[0].component} · {cohort[0].contract}" if len(cohort) == 1
                      else f"▶ {len(cohort)} casos independentes", flush=True)
            for case in cohort:
                log = directory / (case.name + ".log")
                jobs[pool.submit(attempt, case, log)] = (case, log)
            for job in as_completed(jobs):
                case, log = jobs[job]
                result, reason, seconds = job.result()
                state[case.name] = result
                row = dict(number=numbers[case.name], name=case.name, component=case.component, contract=case.contract,
                           status=result, reason=reason, seconds=seconds, log=log.name)
                journal.emit(**row)
                print(json.dumps(row, ensure_ascii=False), file=out, flush=True)
                show(numbers[case.name], case, result, log)
                if reason:
                    failures[case.component, case.contract, result, reason].append(case.name)
    for component in sorted({c.component for g in plan for c in g}):
        subset = [state[c.name] for g in plan for c in g if c.component == component]
        print(f"{component}  {subset.count('APPROVED')}/{len(subset)}")
    for key, cases in sorted(failures.items()):
        print(" · ".join(key), "→", ", ".join(cases))
    print(f"{len(state) - sum(map(len, failures.values()))}/{len(state)} aprovados · {directory}")
    journal.emit(done=True, exit=int(bool(failures)))
    from suite_store import complete
    complete(directory)
    return int(bool(failures))


def rust_results(source, raw, directory):
    """Mirror libtest bytes verbatim. Parsed events are secondary evidence."""
    statuses = {b"ok": "APPROVED", b"FAILED": "FAILED", b"ignored": "SKIPPED"}
    group = None
    index = 0
    with (directory / "tests.jsonl").open("w") as events:
        for line in source:
            raw.write(line)
            raw.flush()
            match = re.fullmatch(rb"test ([\w:]+) \.\.\. (ok|FAILED|ignored)(?:, .*)?\n", line)
            if not match:
                continue
            path, _, name = match[1].decode().rpartition("::")
            label = path.removesuffix("::tests").replace("::", " › ")
            status = statuses[match[2]]
            index += 1
            print(json.dumps(dict(number=index, group=label, test=name, status=status),
                             ensure_ascii=False), file=events, flush=True)
            if sys.stdout.isatty():
                with DISPLAY:
                    if label != group:
                        print(f"  {label}")
                        group = label
                    render(f"  {index:03}", "Rust", name.replace("_", " "), status, directory / "stdout.log")
