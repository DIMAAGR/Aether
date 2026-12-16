"""Dispatch only known test IDs to the existing scheduler, outside the TUI session."""
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/differential"))


def command(names):
    from m05_suite import matrix, identifiers
    if not names:
        raise ValueError("nenhum caso selecionado")
    if any(n.startswith("v6-") for n in names):
        from m06_suite import plan, select
        select(list(plan()), names)
        return ["m06_suite.py", *(a for n in names for a in ("--only", n))]
    flags = []
    if len(names) == 1 and re.fullmatch(r"early-close-m06-hello-[a-f0-9]{10}", names[0]):
        names = [names[0].removeprefix("early-close-")]
        flags = ["--early-close"]
    if all(re.fullmatch(r"m06-(hello|counter|layout|input)-[a-f0-9]{10}", n) for n in names):
        for name in names:
            path = ROOT / "target/differential" / name
            if not path.is_dir() or path.resolve() != path:
                raise ValueError("volume indisponível")
        return ["visual_cohort.py", *flags, *names]
    groups = []
    pending = set(names)
    for group in ["local", "baseline", "graphics", "visual-install", "sandbox", "reset", "pair", "custody"]:
        if not pending:
            break
        known = identifiers(matrix({group}, "selection"))
        if pending.intersection(known):
            groups.append(group)
            pending.difference_update(known)
    if pending:
        raise ValueError("caso desconhecido ou fora do executor seletivo")
    return ["m05_suite.py", *groups, *(a for n in names for a in ("--only", n))]


if __name__ == "__main__":
    entry, *args = command(sys.argv[1:])
    path = ROOT / "target/dashboard"
    path.mkdir(exist_ok=True, parents=True)
    with tempfile.NamedTemporaryFile(dir=path, suffix=".log", delete=False) as log:
        proc = subprocess.Popen([sys.executable, "-u", ROOT / "tests/differential" / entry, *args],
                                cwd=ROOT, stdin=subprocess.DEVNULL, stdout=log, stderr=log,
                                start_new_session=True)
        print(proc.pid, Path(log.name).relative_to(ROOT))
