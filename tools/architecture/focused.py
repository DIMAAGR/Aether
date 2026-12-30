"""Run exactly one authorized new Rust case during AET-242 through AET-253.

The implementation loop calls this through evidence-run. It must never fall back
to a suite when a name is wrong. The first four TSV columns are id, target,
name and features ('-' means Cargo defaults). Later columns belong to the
evidence ledger. Python entries are inventory only. Keep the manifest and
commands local to this checkout. There is no CI or legacy discovery here.

Only admit cases exposing diagnostics on stdout/stderr. Host sessions with
additional logs require their own isolated collector under ADR 084.
"""

from collections import Counter
from pathlib import Path
import re
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]
CASES = ROOT / "tests/reconstrucao/cases.tsv"
TOOL_PREFIXES = (
    "tests::",
    "layers::tests::",
    "metrics::tests::",
    "calls::tests::",
    "inventory_calls::tests::",
    "layers::resolution::tests::reconstrucao_resolucao::",
)
ADMIN = ["--offline", "--locked", "--manifest-path", "interfaces/admin/Cargo.toml", "--target-dir", "target"]
ADMIN_CASES = {
    "lib:admin": {
        "bench::tests::reconstrucao::groups_keep_first_seen_order_on_ties_and_latest_timestamp",
        "journal::reconstrucao::updates_keep_order_and_move_owned_fields_even_at_capacity",
    },
    "test:admin_bench": {"repeated_conditions_are_copied_once_per_group"},
}
TARGETS = {
    "lib": ["--locked", "--lib"],
    "lib:admin": [*ADMIN, "--lib"],
    "test:admin_bench": [*ADMIN, "--test", "reconstrucao_bench"],
    "test:admin": [*ADMIN, "--test", "reconstrucao_gates"],
    "bin:aether": ["--locked", "--bin", "aether"],
    "test:reconstrucao": ["--locked", "--test", "reconstrucao"],
    "tool:architecture": [
        "--manifest-path", "tools/architecture/Cargo.toml", "--locked", "--bin", "architecture",
    ],
}

# Include ADR 084 categories without importing a batch runner into the TDD path.
FATAL = re.compile(
    rb"SIGABRT|SIGSEGV|SIGBUS|SIGILL|fatal signal|fatal exception|fatal error|"
    rb"JNI (?:DETECTED ERROR|FATAL)|Runtime aborting|Exception in thread|"
    rb"linux: syscall pendente|fora do perfil|(?:ActivityManager|WindowManager): ANR in |"
    rb"^\d\d-\d\d \d\d:\d\d:\d\d\.\d+ +\d+ +\d+ F |"
    rb"state corruption|corrupt(?:ed)? state|capability unexpectedly closed|"
    rb"unexpected capability (?:exit|shutdown|closure)",
    re.I | re.M,
)


def valid_name(target, name, features):
    """The new namespace keeps legacy unit tests out even on a shared target."""
    if target in ADMIN_CASES:
        return features == "-" and name in ADMIN_CASES[target]
    if target == "test:admin":
        # Standalone integration binary. No library cases or arbitrary filters.
        return features == "-" and bool(re.fullmatch(r"(?:owner_[a-z0-9_]+|worker_events_never_lease_or_free_notifications)", name))
    if target == "python":
        return features == "-" and bool(
            re.fullmatch(r"[A-Za-z_]\w*(?:\.[A-Za-z_]\w*)+", name, re.ASCII)
        )
    if target not in TARGETS or not re.fullmatch(r"[A-Za-z_]\w*(?:::[A-Za-z_]\w*)+", name, re.ASCII):
        return False
    if target == "tool:architecture":
        # The scanner has a single, flat test module. Never admit a nested
        # harness by prefix alone. The exact function still comes from CASES.
        site_test = name.startswith("sites::tests::") and name.count("::") == 2
        return features == "-" and (site_test or name.startswith(TOOL_PREFIXES))
    modules = name.split("::")[:-1]
    return any(m == "reconstrucao" or m.startswith("reconstrucao_") for m in modules)


def _cases(path):
    lines = path.read_text(encoding="utf-8").splitlines()
    columns = lines[0].split("\t") if lines else []
    if columns[:4] != ["id", "target", "name", "features"] or len(set(columns)) != len(columns):
        raise ValueError("invalid cases.tsv header")
    cases = {}
    identities = set()
    for number, line in enumerate(lines[1:], 2):
        fields = line.split("\t")
        if len(fields) != len(columns):
            raise ValueError(f"invalid column count at line {number}")
        key, target, name, features = fields[:4]
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", key) or key in cases:
            raise ValueError(f"invalid or duplicate ID at line {number}")
        if not valid_name(target, name, features):
            raise ValueError(f"invalid target or test name at line {number}")
        flags = features.split(",") if features != "-" else []
        if any(not re.fullmatch(r"[a-zA-Z0-9_][a-zA-Z0-9_-]*", flag) for flag in flags):
            raise ValueError(f"invalid feature at line {number}")
        identity = target, name, frozenset(flags)
        if identity in identities or len(set(flags)) != len(flags):
            raise ValueError(f"duplicate case or feature at line {number}")
        identities.add(identity)
        cases[key] = (target, name, features)
    return cases


def integration_catalog(path, listing, ignored):
    """Match two raw libtest --list --format terse outputs without running tests.

    The manual integration target has one unconditional entry per name.
    Keep the per-case selector separate: a catalog check must never be able
    to dispatch a command or silently broaden a failed selection.
    """
    expected = Counter()
    for target, name, features in _cases(path).values():
        if target == "test:reconstrucao":
            if features != "-":
                raise ValueError("integration cases must be unconditional")
            expected[f"{name}: test\n"] += 1
    if ignored or not expected or Counter(listing.splitlines(keepends=True)) != expected:
        raise ValueError("integration catalog differs from cases.tsv")
    return len(expected)


def select(path, case_id):
    cases = _cases(path)
    if case_id not in cases or cases[case_id][0] == "python":
        raise ValueError("expected a registered Rust case ID")
    return cases[case_id]


def passed(result, name):
    """Fail closed on a missing, ambiguous or unfamiliar libtest receipt."""
    lines = result.stdout.splitlines()
    summaries = [line for line in lines if line.startswith(b"test result:")]
    return not (
        [line for line in lines if re.match(rb"running \d+ tests?$", line)] != [b"running 1 test"]
        or lines.count(f"test {name} ... ok".encode()) != 1
        or len(summaries) != 1
        or not re.fullmatch(
            rb"test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; "
            rb"\d+ filtered out; finished in \d+(?:\.\d+)?s", summaries[0]
        )
        or FATAL.search(result.stdout)
        or FATAL.search(result.stderr)
    )


def run(path, case_id):
    try:
        target, name, features = select(path, case_id)
        flags = ["--features", features] if features != "-" else []
        command = ["cargo", "test", *TARGETS[target], *flags, "--", name, "--exact", "--nocapture"]
        result = subprocess.run(command, cwd=ROOT, capture_output=True)
    except (ValueError, OSError) as error:
        print(f"focused: {error}", file=sys.stderr)
        return 2

    sys.stdout.buffer.write(result.stdout)
    sys.stderr.buffer.write(result.stderr)
    sys.stdout.buffer.flush()
    sys.stderr.buffer.flush()
    if result.returncode:
        return result.returncode if result.returncode > 0 else 128 - result.returncode
    if not passed(result, name):
        print("focused: expected exactly one passing case without fatal diagnostics", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 2:
        print("usage: focused.py CASE_ID", file=sys.stderr)
        sys.exit(2)
    sys.exit(run(CASES, sys.argv[1]))
