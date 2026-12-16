"""Stage AOSP 15 r1 data/keyboards files (Apache-2.0) into the local CAS."""
from pathlib import Path
import runpy
import sys


def main(directory):
    root = Path(__file__).resolve().parents[3]
    store = runpy.run_path(str(root / "tests/support/artifacts.py"))["Store"]()
    for row in (root / "tests/differential/keyboard-assets.lock").read_text().splitlines():
        digest, size, guest = row.split()
        source = directory / Path(guest).name
        if source.stat().st_size != int(size):
            raise ValueError(guest)
        store.put(source, digest)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
