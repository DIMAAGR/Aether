"""Read-only scan: logical size, allocated size, hard links, SHA-256 duplicates,
APFS clone sharing (fcntl F_LOG2PHYS_EXT) and artifact kind. Writes JSON."""
import collections, fcntl, hashlib, json, os, struct, sys
F_LOG2PHYS_EXT = 65
roots = sys.argv[2:]
out = sys.argv[1]
files = []   # (path, size, blocks, dev, ino, nlink)
dirs = 0
for root in roots:
    for d, ds, fs in os.walk(root):
        dirs += 1
        for f in fs:
            p = os.path.join(d, f)
            try:
                st = os.lstat(p)
            except OSError:
                continue
            if not (st.st_mode & 0o170000 == 0o100000):
                continue
            files.append((p, st.st_size, st.st_blocks * 512, st.st_dev, st.st_ino, st.st_nlink))

def phys(p, offset=0):
    try:
        fd = os.open(p, os.O_RDONLY)
    except OSError:
        return None
    try:
        buf = struct.pack("=Iqq", 0, 1 << 20, offset)
        r = fcntl.fcntl(fd, F_LOG2PHYS_EXT, buf)
        _, contig, dev = struct.unpack("=Iqq", r)
        return dev
    except OSError:
        return None
    finally:
        os.close(fd)

def kind(p):
    try:
        with open(p, "rb") as f:
            h = f.read(4)
    except OSError:
        return "?"
    ext = os.path.splitext(p)[1].lower()
    if h == b"\x7fELF":
        return "elf"
    if h[:2] == b"PK":
        return {".apk": "apk", ".jar": "jar", ".apex": "apex", ".capex": "apex"}.get(ext, "zip")
    if h[:4] == b"dex\n":
        return "dex"
    if ext in (".img",):
        return "img"
    return "other"

def sha(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()

# Unique inodes (hard links counted once).
inodes = {}
for p, size, blocks, dev, ino, nlink in files:
    inodes.setdefault((dev, ino), []).append((p, size, blocks))
by_size = collections.defaultdict(list)
for key, paths in inodes.items():
    size = paths[0][1]
    if size >= 4096:
        by_size[size].append(key)
groups = collections.defaultdict(list)
for size, keys in by_size.items():
    if len(keys) < 2:
        continue
    for key in keys:
        p = inodes[key][0][0]
        try:
            groups[(size, sha(p))].append(key)
        except OSError:
            pass
dups = []
for (size, digest), keys in groups.items():
    if len(keys) < 2:
        continue
    members = []
    for key in keys:
        p, _, blocks = inodes[key][0]
        members.append({"path": p, "links": [q for q, _, _ in inodes[key]], "blocks": blocks,
                        "phys": phys(p)})
    distinct_phys = len({m["phys"] for m in members if m["phys"] is not None} or {None})
    unknown = sum(1 for m in members if m["phys"] is None)
    dups.append({"sha256": digest, "size": size, "copies": len(keys), "kind": kind(members[0]["path"]),
                 "physical_copies": distinct_phys + max(0, unknown - (1 if distinct_phys == 0 else 0)),
                 "members": members})
summary = {
    "roots": roots, "dirs": dirs, "files": len(files), "inodes": len(inodes),
    "logical": sum(paths[0][1] for paths in inodes.values()),
    "allocated": sum(paths[0][2] for paths in inodes.values()),
    "hardlink_extra_paths": len(files) - len(inodes),
}
json.dump({"summary": summary, "duplicates": dups}, open(out, "w"))
print(json.dumps(summary))
