"""Select one release per pushed Cargo identity. Manual runs only test packaging,
unless asked for a draft."""
import os
from pathlib import Path
import re
import subprocess
import tomllib


def version(manifest):
    value = tomllib.loads(manifest)["package"]["version"]
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}\+[1-9][0-9]*", value):
        raise ValueError("expected X.Y.Z+BUILD")
    return value


def plan(current, ref, before, draft=False):
    tag = "v" + current
    if ref.startswith("refs/tags/"):
        if ref not in {"refs/tags/" + tag, "refs/tags/" + tag.split("+")[0]}:
            raise ValueError("tag does not match Cargo.toml")
    elif ref != "refs/heads/main" or (current == before and not draft):
        return ""
    return tag


if __name__ == "__main__":
    current = version(Path("Cargo.toml").read_text())
    before = os.environ.get("BEFORE", "")
    ref = os.environ["GITHUB_REF"]
    if os.environ.get("GITHUB_EVENT_NAME") == "workflow_dispatch":
        before = current
    elif ref == "refs/heads/main" and before.strip("0"):
        before = version(subprocess.check_output(
            ["git", "show", before + ":Cargo.toml"], text=True))
    print("tag=" + plan(current, ref, before, os.environ.get("DRAFT") == "true"))
