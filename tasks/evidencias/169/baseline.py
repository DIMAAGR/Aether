#!/usr/bin/env python3
"""AET-169 A0: immutable, reproducible baseline of a build.

snapshot NAME [EXTRA...]  clone the runtime inputs (with --only, just EXTRA) into target/baselines/NAME
                          (APFS clones, read-only, pinned with .keep) and write
                          tasks/evidencias/169/baseline-NAME.tsv
check NAME                verify the clone against the manifest and report which
                          live inputs drifted from it

The source tree is pinned by the git tag baseline/NAME. This tool covers what
lives outside git: release binaries, the pinned DEX outputs, the canonical JNI
libraries, the AOSP profile and the content-addressed Store. Store objects are
named by their SHA-256, so the manifest records their names and sizes and the
check re-hashes them.
"""
import hashlib, os, platform, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
INPUTS = [
    "target/release/aether",
    "target/release/aether-dashboard",
    "target/differential/framework-probe",
    "target/m05-window-manager/layer-profile",
    "target/m05-aosp-profile",
    "target/store/apex",
    "target/store/sha256",
]
CONTENT_ADDRESSED = "target/store/sha256/"


def files(rel):
    path = ROOT / rel
    if path.is_file():
        yield rel
    elif path.is_dir():
        for base, dirs, names in os.walk(path):
            dirs.sort()
            for name in sorted(names):
                full = Path(base) / name
                if full.is_file() and not full.is_symlink() and name != ".DS_Store":
                    yield str(full.relative_to(ROOT))


def digest(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def command(*argv):
    try:
        return subprocess.run(argv, capture_output=True, text=True, check=False).stdout.strip().splitlines()[0]
    except (OSError, IndexError):
        return "indisponível"


def manifest(name):
    return ROOT / "tasks/evidencias/169" / f"baseline-{name}.tsv"


def snapshot(name, extra):
    store = ROOT / "target/baselines" / name
    if store.exists():
        sys.exit(f"{store} já existe: uma baseline não é reescrita")
    rows = []
    only = extra[:1] == ["--only"]
    for rel in (extra[1:] if only else INPUTS + extra):
        listed = list(files(rel))
        if not listed:
            sys.exit(f"insumo ausente: {rel}")
        for item in listed:
            src = ROOT / item
            dst = store / item
            dst.parent.mkdir(parents=True, exist_ok=True)
            subprocess.run(["cp", "-c", "-p", str(src), str(dst)], check=True)
            size = src.stat().st_size
            if item.startswith(CONTENT_ADDRESSED):
                value = "nome:" + Path(item).name
            else:
                value = digest(dst)
                if digest(src) != value:
                    sys.exit(f"{item} mudou durante a cópia")
            rows.append((value, size, item))
    head = [
        f"# baseline {name}",
        "# git " + command("git", "-C", str(ROOT), "rev-parse", "HEAD"),
        "# aether " + command(str(ROOT / "target/release/aether"), "--version"),
        "# rustc " + command("rustc", "-V"),
        "# macOS " + command("sw_vers", "-productVersion") + " " + platform.machine(),
        "# hardware " + command("sysctl", "-n", "hw.model"),
        "# javac " + command("javac", "-version"),
        f"# arquivos {len(rows)}, bytes {sum(r[1] for r in rows)}",
        "# sha256_ou_nome\tbytes\tcaminho",
    ]
    manifest(name).write_text("\n".join(head + [f"{a}\t{b}\t{c}" for a, b, c in rows]) + "\n")
    (store / ".keep").write_text(f"baseline {name}: não remover (AET-169 A0)\n")
    subprocess.run(["chmod", "-R", "a-w", str(store)], check=True)
    print(f"{len(rows)} arquivos em {store}, manifesto {manifest(name).relative_to(ROOT)}")


def check(name):
    store = ROOT / "target/baselines" / name
    bad = drift = 0
    for line in manifest(name).read_text().splitlines():
        if line.startswith("#"):
            continue
        value, size, item = line.split("\t")
        expected = value[5:] if value.startswith("nome:") else value
        kept = store / item
        if not kept.is_file() or digest(kept) != expected:
            bad += 1
            print(f"BASELINE ALTERADA\t{item}")
        live = ROOT / item
        if not live.is_file():
            drift += 1
            print(f"ausente no checkout\t{item}")
        elif live.stat().st_size != int(size) or digest(live) != expected:
            drift += 1
            print(f"desvio\t{item}")
    print(f"baseline {name}: {bad} arquivos alterados na cópia, {drift} insumos vivos diferentes")
    return 1 if bad else 0


if __name__ == "__main__":
    if len(sys.argv) >= 3 and sys.argv[1] == "snapshot":
        snapshot(sys.argv[2], sys.argv[3:])
    elif len(sys.argv) == 3 and sys.argv[1] == "check":
        sys.exit(check(sys.argv[2]))
    else:
        sys.exit(__doc__)
