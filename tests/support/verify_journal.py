#!/usr/bin/env python3
"""Recheck every replacement in a dedup or compress journal: the path holds the
recorded bytes (SHA-256 and size), st_nlink is 1 and, for dedup, the store
object still has the same digest. usage: verify_journal.py JOURNAL..."""
import os, runpy, sys
from pathlib import Path

A = runpy.run_path(str(Path(__file__).resolve().parent / "artifacts.py"))
bad = checked = 0
store = A["Store"]()
for journal in sys.argv[1:]:
    for line in Path(journal).read_text().splitlines():
        kind, digest, size, path = line.split("\t", 3)
        st = os.lstat(path)
        ok = st.st_size == int(size) and st.st_nlink == 1 and A["sha256_file"](path) == digest
        if kind == "replace":
            ok = ok and A["sha256_file"](store.object_path(digest)) == digest
        checked += 1
        if not ok:
            bad += 1
            print(f"divergente: {path}")
print(f"conferidos={checked} divergentes={bad}")
sys.exit(1 if bad else 0)
