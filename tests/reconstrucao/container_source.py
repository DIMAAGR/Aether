"""Rebase visibility by one level for the standalone container fixtures."""
from pathlib import Path

BASE = Path(__file__).resolve().parents[2] / "src/core/app/activity/visual/container"
FACADE = BASE / "mod.rs"


def container_source(*modules):
    """Read only the owners a pilot needs, keeping their production bodies."""
    parts = []
    for module in modules:
        text = (BASE / f"{module}.rs").read_text()
        # Private helpers are visible to their parent after extraction.
        # The old parent-scoped entry points now name the same ancestor
        # from one level deeper. Rebase both for a single-module fixture.
        parts.append(text.replace("pub(super) ", "").replace("pub(in super::super) ", "pub(super) "))
    return "\n".join(parts)
