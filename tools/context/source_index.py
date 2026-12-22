"""Make Context Mode 2.2.7 remove one source by row, not by scanning the whole index.

The server deletes with `source_id = ?` on an FTS5 table, where that column has no index.
Each replaced file then holds the write lock for a full scan, and hooks give up after 5 s with
"database is locked". The edited statements return the same rows through the content table.
"""
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile

VERSION = "2.2.7"
PACKAGE = Path.home() / ".local/share/aether-context-tools/runtime/context-mode/node_modules/context-mode"
BY_ID = "rowid IN (SELECT id FROM chunks_content WHERE c0 = ?)"
BY_LABEL = "rowid IN (SELECT id FROM chunks_content WHERE c0 IN (SELECT id FROM sources WHERE label = ?))"
LABEL = "source_id IN (SELECT id FROM sources WHERE label = ?)"
EDITS = {
    "server.mjs": [
        ('raw.prepare(TRI_DELETE + " WHERE " + where)', 'raw.prepare(TRI_DELETE + " WHERE " + rows(where))'),
        ('raw.prepare("DELETE FROM chunks WHERE " + where)', 'raw.prepare("DELETE FROM chunks WHERE " + rows(where))'),
        ("function deleteChunkRows(raw, scope) {",
         f'function deleteChunkRows(raw, scope) {{\n  const rows = (w) => w === "source_id = ?" ? "{BY_ID}" : "{BY_LABEL}";'),
    ],
    "hook.mjs": [
        ('e.prepare(aE+" WHERE "+n)', 'e.prepare(aE+" WHERE "+aetherRows(n))'),
        ('e.prepare("DELETE FROM chunks WHERE "+n)', 'e.prepare("DELETE FROM chunks WHERE "+aetherRows(n))'),
        ("function kr(e,t){", f'function aetherRows(w){{return w==="source_id = ?"?"{BY_ID}":"{BY_LABEL}"}}function kr(e,t){{'),
    ],
}


def patched(text, edits):
    """Return the edited text, or None when it is already edited. Refuse anything else."""
    if all(text.count(new) == 1 for _, new in edits):
        return None
    if any(text.count(old) != 1 for old, _ in edits) or LABEL not in text:
        raise SystemExit("Unexpected Context Mode source. Nothing was changed.")
    for old, new in edits:
        text = text.replace(old, new)
    return text


def write(path, text):
    with tempfile.NamedTemporaryFile(dir=path.parent, mode="w", delete=False) as temp:
        temp.write(text)
    shutil.copymode(path, temp.name)
    os.replace(temp.name, path)


def main(action, package=PACKAGE):
    version = json.loads((package / "package.json").read_text())["version"]
    if version != VERSION:
        raise SystemExit(f"Context Mode {version}: review the removal query before editing it.")
    if action == "restore":
        for name in EDITS:
            original = package / (name + ".aether-original")
            if original.exists():
                os.replace(original, package / name)
        return
    ready = {name: patched((package / name).read_text(), edits) for name, edits in EDITS.items()}
    for name, text in ready.items():
        if text is not None:
            shutil.copy2(package / name, package / (name + ".aether-original"))
            write(package / name, text)
    print("source index:", {name: "edited" if text else "current" for name, text in ready.items()})


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "apply")
