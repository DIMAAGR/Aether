#!/usr/bin/env python3
"""Rebuild the ext4 filesystem of an upstream APEX payload with the macOS tools.

The reference is a payload produced on Linux by the r1 apexer. Its filesystem
is extracted, the apexer inputs are rebuilt with the r1 rules (Soong
buildFileContexts and buildCannedFsConfig; apexer CreateImageExt4 sizes,
options and environment), and the five commands run with the macOS builds of
mke2fs, sefcontext_compile, e2fsdroid and resize2fs. The result is compared
with the reference filesystem, the bytes before the AVB hashtree: bytes,
superblock, and per inode type, mode, owner, size, content, timestamps and
extended attributes (SELinux label and capabilities). The AVB hashtree is then
recomputed unsigned with the reference salt and compared with the reference
tree bytes and root digest; the signature belongs to the module key and is not
part of this check.

usage: payload_equivalence.py TOOLS_BIN APEX FILE_CONTEXTS MKE2FS_CONF AVBTOOL DEBUGFS WORK
"""
import hashlib, json, os, re, runpy, shutil, subprocess, sys, uuid, zipfile
from pathlib import Path

ARTIFACTS = runpy.run_path(str(Path(__file__).resolve().parents[4] / "tests/support/artifacts.py"))

tools, apex, fc_src, conf, avbtool, debugfs, work = sys.argv[1:8]
tools, work = Path(tools).resolve(), Path(work).resolve()
BLOCK = 4096
shutil.rmtree(work, ignore_errors=True)
work.mkdir(parents=True)

def run(cmd, env=None, **kw):
    r = subprocess.run([str(c) for c in cmd], capture_output=True, text=True,
                       env={**os.environ, **(env or {})}, **kw)
    if r.returncode:
        raise SystemExit(f"{cmd[0]} failed\n{r.stdout}\n{r.stderr}")
    return r.stdout

with zipfile.ZipFile(apex) as z:
    z.extract("apex_payload.img", work)
payload = work / "apex_payload.img"
info = run(["python3", avbtool, "info_image", "--image", payload])
original = int(re.search(r"Original image size:\s+(\d+)", info).group(1))
reference = work / "reference.img"
with open(payload, "rb") as f, open(reference, "wb") as g:
    g.write(f.read(original))

# Inputs: the image dir is the payload minus what apexer and mke2fs add.
tree = work / "tree"
tree.mkdir()
run([debugfs, "-R", f"rdump / {tree}", reference])
input_dir, manifests = work / "input", work / "manifests"
ARTIFACTS["clone"](tree, input_dir)
shutil.rmtree(input_dir / "lost+found", ignore_errors=True)
manifests.mkdir()
for m in ("apex_manifest.pb", "apex_manifest.json"):
    if (input_dir / m).exists():
        shutil.move(input_dir / m, manifests / m)

# Soong buildFileContexts: source, newline, forced labels for the manifest and /.
file_contexts = work / "file_contexts"
file_contexts.write_text(Path(fc_src).read_text() + "\n" +
                         "/apex_manifest\\.pb u:object_r:system_file:s0\n/ u:object_r:system_file:s0\n")

# Soong buildCannedFsConfig: files under bin are executables, every other file
# is read-only, and every directory that holds an entry is 0 2000 0755.
read_only, executable = ["apex_manifest.json", "apex_manifest.pb"], []
for root, dirs, files in os.walk(input_dir):
    rel = Path(root).relative_to(input_dir)
    for f in files:
        p = str(rel / f) if str(rel) != "." else f
        (executable if p.startswith("bin/") else read_only).append(p)
        d = str(rel) if str(rel) != "." else ""
        while d and d not in executable:
            executable.append(d)
            d = os.path.dirname(d)
canned = work / "canned_fs_config"
canned.write_text("/ 1000 1000 0755\n" + "".join(f"/{p} 1000 1000 0644\n" for p in sorted(read_only)) +
                  "".join(f"/{p} 0 2000 0755\n" for p in sorted(executable)))

def dir_size(d):
    """apexer GetDirSize. It counts each directory at its st_size, which is one
    block on the ext4 of the Linux build host for directories of this size;
    APFS reports entry-based sizes, so one block is used instead."""
    size = 0
    for dirpath, _, filenames in os.walk(d):
        size += BLOCK
        for f in filenames:
            p = os.path.join(dirpath, f)
            if os.path.isfile(p):
                size += -(-os.path.getsize(p) // BLOCK) * BLOCK
    return size

def count(d):
    return sum(len(ds) + len(fs) for _, ds, fs in os.walk(d))

size_mb = dir_size(input_dir) // (1024 * 1024) + 16
inodes = count(input_dir) + count(manifests) + 11
uu = str(uuid.uuid5(uuid.NAMESPACE_URL, "www.android.com"))
image = work / "mac.img"
fake = {"E2FSPROGS_FAKE_TIME": "1"}
run([tools / "mke2fs", "-O", "^has_journal", "-b", BLOCK, "-m", "0", "-t", "ext4", "-I", "256", "-N", inodes,
     "-U", uu, "-E", f"hash_seed={uu}", image, f"{size_mb}M"], {"MKE2FS_CONFIG": conf, **fake})
compiled = work / "file_contexts.bin"
run([tools / "sefcontext_compile", "-o", compiled, file_contexts])
for src in (input_dir, manifests):
    run([tools / "e2fsdroid", "-e", "-f", src, "-T", "0", "-S", compiled, "-C", canned, "-a", "/", "-s", image], fake)
run([tools / "resize2fs", "-M", image], fake)

def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()

def inventory(img):
    """path -> (type, mode, uid, gid, size, sha256, mtime, atime, ctime, xattrs) via debugfs."""
    out = {}
    paths = []
    def walk(d):
        for line in run([debugfs, "-R", f"ls -p {d}", img]).splitlines():
            parts = line.split("/")  # "/ino/mode/uid/gid/name/size/"
            if len(parts) < 7 or parts[5] in (".", ".."):
                continue
            p = (d.rstrip("/") + "/" + parts[5]) if d != "/" else "/" + parts[5]
            paths.append(p)
            if parts[2].startswith("04"):
                walk(p)
    walk("/")
    for p in ["/"] + sorted(paths):
        stat = run([debugfs, "-R", f"stat {p}", img])
        mode = re.search(r"Mode:\s+(\d+)", stat).group(1)
        typ = re.search(r"Type: (\w+)", stat).group(1)
        uid = re.search(r"User:\s+(\d+)", stat).group(1)
        gid = re.search(r"Group:\s+(\d+)", stat).group(1)
        size = re.search(r"Size: (\d+)", stat).group(1)
        times = re.findall(r"(?:ctime|atime|mtime|crtime): (0x[0-9a-f]+)", stat)
        xattrs = run([debugfs, "-R", f"ea_list {p}", img]).strip()
        digest = None
        if typ == "regular":
            tmp = work / "dump.bin"
            run([debugfs, "-R", f"dump {p} {tmp}", img])
            digest = sha(tmp)
        out[p] = [typ, mode, uid, gid, size, digest, times, xattrs]
    return out

def superblock(img):
    text = run([tools / "dumpe2fs", "-h", img]) if (tools / "dumpe2fs").exists() else \
        run([debugfs, "-R", "stats", img])
    keep = ("Block count", "Inode count", "Free blocks", "Free inodes", "Filesystem features", "Filesystem UUID",
            "Directory Hash Seed", "Inode size", "Blocks per group", "Inodes per group", "Reserved block count")
    return {l.split(":", 1)[0].strip(): l.split(":", 1)[1].strip() for l in text.splitlines()
            if ":" in l and l.split(":", 1)[0].strip() in keep}

def hashtree(img_info):
    return {k: re.search(rf"{k}:\s+(\S+)", img_info).group(1)
            for k in ("Tree Offset", "Tree Size", "Data Block Size", "Hash Algorithm", "Salt", "Root Digest")}

# The AVB hashtree depends only on the filesystem bytes and the salt; the
# signature is the module key's and is out of scope (no key leaves the Mac or
# enters this check). Recompute the tree unsigned with the reference salt.
ref_tree = hashtree(info)
treed = work / "mac-hashtree.img"
ARTIFACTS["clone"](image, treed)
run(["python3", avbtool, "add_hashtree_footer", "--image", treed, "--partition_name", "payload",
     "--do_not_generate_fec", "--hash_algorithm", "sha256", "--salt", ref_tree["Salt"]])
mac_tree = hashtree(run(["python3", avbtool, "info_image", "--image", treed]))
off, size = int(ref_tree["Tree Offset"]), int(ref_tree["Tree Size"])
with open(payload, "rb") as f, open(treed, "rb") as g:
    f.seek(off), g.seek(off)
    tree_bytes_equal = f.read(size) == g.read(size)

ref_inv, mac_inv = inventory(reference), inventory(image)
diff = {p: {"reference": ref_inv.get(p), "mac": mac_inv.get(p)}
        for p in sorted(set(ref_inv) | set(mac_inv)) if ref_inv.get(p) != mac_inv.get(p)}
result = {
    "apex": os.path.basename(apex), "apex_sha256": sha(apex),
    "reference_filesystem_bytes": original, "reference_sha256": sha(reference),
    "mac_bytes": image.stat().st_size, "mac_sha256": sha(image),
    "byte_identical": sha(reference) == sha(image),
    "superblock_reference": superblock(reference), "superblock_mac": superblock(image),
    "entries": len(ref_inv), "entries_differing": diff,
    "tools": {t: sha(tools / t) for t in ("mke2fs", "sefcontext_compile", "e2fsdroid", "resize2fs")},
    "inputs": {"file_contexts": sha(fc_src), "mke2fs.conf": sha(conf),
               "canned_fs_config": sha(canned), "generated_file_contexts": sha(file_contexts)},
    "size_mb": size_mb, "inodes": inodes,
    "hashtree_reference": ref_tree, "hashtree_mac": mac_tree, "hashtree_bytes_equal": tree_bytes_equal,
}
(work / "equivalence.json").write_text(json.dumps(result, indent=1, sort_keys=True))
print(f"byte_identical={result['byte_identical']} entries={len(ref_inv)} differing={len(diff)} "
      f"reference={original} mac={result['mac_bytes']}")
print(f"hashtree_bytes_equal={tree_bytes_equal} root_digest_equal={ref_tree['Root Digest'] == mac_tree['Root Digest']}")
for k in result["superblock_reference"]:
    if result["superblock_reference"][k] != result["superblock_mac"].get(k):
        print(f"superblock {k}: reference={result['superblock_reference'][k]} mac={result['superblock_mac'].get(k)}")
for p, d in list(diff.items())[:20]:
    print(p, d)
sys.exit(0 if result["byte_identical"] and not diff and tree_bytes_equal
         and ref_tree["Root Digest"] == mac_tree["Root Digest"] else 1)
