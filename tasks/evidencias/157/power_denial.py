"""AET-157 E6: a minimal isolated, own property broker's real Shell denial."""
from pathlib import Path
import secrets
import sys

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/support"))
sys.path.insert(0, str(ROOT / "tests/differential"))
import batch
import suite_store
from m05_suite import command


def collect(path):
    (path.parent / ".keep").write_text("AET-157 E6 own isolated Shell property denial\n")
    command(path, [sys.executable, ROOT / "tests/differential/binder-domain.py",
                   "--property-power-denial", ROOT / "target/differential/aet-030-storage/property-areas",
                   "--logs", path / "logs"])
    if "Shell power command refused, own area byte-identical, manager and authority collected" not in (path / "stdout.log").read_text():
        raise ValueError("missing isolated property denial result")
    if batch.fatal(path):
        raise ValueError("fatal property control")


if __name__ == "__main__":
    lot = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    sys.exit(batch.run([[batch.Case("power-denial", "AET-157", "Own guest Shell power command denial", collect)]], lot, workers=1))
