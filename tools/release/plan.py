"""Select one release per pushed Cargo identity. Manual runs only test packaging,
unless asked for a draft."""
import os
from pathlib import Path
import re
import subprocess
import tomllib


# From the least to the most proven, with what the tag and the title say.
STAGES = {
    "alpha": ("-alpha", " Alpha"),
    "beta": ("-beta", " Beta"),
    "pre-release": ("-rc", " Pre-release"),
    "release": ("", ""),
}


def stage(manifest):
    # A manifest from before the stages has none.
    value = tomllib.loads(manifest)["package"].get("metadata", {}).get("aether", {}).get("stage", "")
    if value and value not in STAGES:
        raise ValueError("expected a stage: " + ", ".join(STAGES))
    return value


def tag_name(current, stage):
    number, build = current.split("+")
    return f"v{number}{STAGES[stage][0]}+{build}"


def title(current, stage):
    return f"Aether {current.split('+')[0]}{STAGES[stage][1]}"


def version(manifest):
    value = tomllib.loads(manifest)["package"]["version"]
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}\+[1-9][0-9]*", value):
        raise ValueError("expected X.Y.Z+BUILD")
    return value


def plan(current, ref, before, draft=False):
    """Both identities are (version, stage). A new stage is a new release."""
    tag = tag_name(*current)
    if ref.startswith("refs/tags/"):
        if ref not in {"refs/tags/" + tag, "refs/tags/" + tag.split("+")[0]}:
            raise ValueError("tag does not match Cargo.toml")
    elif ref != "refs/heads/main" or (current == before and not draft):
        return ""
    return tag


def identity(manifest):
    return version(manifest), stage(manifest)


if __name__ == "__main__":
    current = identity(Path("Cargo.toml").read_text())
    before = None
    commit = os.environ.get("BEFORE", "")
    ref = os.environ["GITHUB_REF"]
    if os.environ.get("GITHUB_EVENT_NAME") == "workflow_dispatch":
        before = current
    elif ref == "refs/heads/main" and commit.strip("0"):
        before = identity(subprocess.check_output(
            ["git", "show", commit + ":Cargo.toml"], text=True))
    print("tag=" + plan(current, ref, before, os.environ.get("DRAFT") == "true"))
    print("title=" + title(*current))
    print("prerelease=" + str(current[1] != "release").lower())
