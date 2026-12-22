"""Install only into the existing private Aether tools and this repository's hooks."""
from pathlib import Path
import argparse
import os
import runpy
import shutil
import subprocess
import tempfile

parser = argparse.ArgumentParser()
parser.add_argument("--hooks-only", action="store_true")
args = parser.parse_args()
base = Path.home() / ".local/share/aether-context-tools"
assert (base / "bin/context-mcp").is_file()
common = Path(subprocess.check_output(["git", "rev-parse", "--git-common-dir"], text=True).strip())
hooks = common / "hooks"
if subprocess.run(["git", "config", "--get", "core.hooksPath"], stdout=subprocess.DEVNULL).returncode != 1:
    raise SystemExit("Custom core.hooksPath found. Preserve the existing hooks and call sync manually.")
marker = "# Aether local Context Mode v1"
targets = [hooks / ("post-" + event) for event in ("checkout", "merge", "rewrite", "commit")]
for target in targets:
    if target.is_symlink() or (target.exists() and marker not in target.read_text().splitlines()):
        raise SystemExit(f"Existing hook preserved: {target}")
os.umask(0o077)
hooks.mkdir(exist_ok=True)
enabled = Path(subprocess.check_output(["git", "rev-parse", "--git-path", "aether-context.enabled"], text=True).strip())
enabled.touch(exist_ok=True)
for name in ([] if args.hooks_only else ["aether-context", "watch.mjs"]):
    source = Path(__file__).with_name(name)
    with tempfile.NamedTemporaryFile(dir=base / "bin", delete=False) as temp:
        temp.write(source.read_bytes())
    shutil.copymode(source, temp.name)
    os.replace(temp.name, base / "bin" / name)
if not args.hooks_only:
    runpy.run_path(str(Path(__file__).with_name("source_index.py")))["main"]("apply")
for target in targets:
    # Checkout, merge and rewrite must finish before a short-lived caller exits.
    background = "</dev/null >/dev/null 2>&1 &" if target.name == "post-commit" else ""
    with tempfile.NamedTemporaryFile(dir=hooks, mode="w", delete=False) as temp:
        temp.write(f"""#!/bin/sh
{marker}
# Never alter Git's result. Preserve all failed sync diagnostics locally.
tools="$HOME/.local/share/aether-context-tools"
[ -x "$tools/bin/aether-context" ] || exit 0
[ ! -f "$tools/context-mode.disabled" ] || exit 0
enabled=$(git rev-parse --git-path aether-context.enabled) || exit 0
[ -f "$enabled" ] || exit 0
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_COMMON_DIR GIT_PREFIX
umask 077
(
if ! nice -n 10 "$tools/bin/aether-context" sync </dev/null >"$tools/logs/context-sync-$$.tmp" 2>&1; then
    mv "$tools/logs/context-sync-$$.tmp" "$tools/logs/context-failed-$$.log"
    echo "Context Mode sync pending. See $tools/logs/context-failed-$$.log" >&2
else
    mv "$tools/logs/context-sync-$$.tmp" "$tools/logs/context-last.log"
fi
) {background}
exit 0
""")
    os.chmod(temp.name, 0o700)
    os.replace(temp.name, target)
print(base / "bin/aether-context")
