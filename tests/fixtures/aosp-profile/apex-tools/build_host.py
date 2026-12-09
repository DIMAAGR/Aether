#!/usr/bin/env python3
"""Build r1 host tools for macOS from their Android.bp definitions.

Reads the Blueprint files of the pinned sources with the parser of closure.py,
merges defaults and the branches of the Linux host variant (the one that
produced the upstream payloads), and compiles that source set for macOS with the Xcode clang using the r1
global flags (cc/config/global.go and darwin_host.go). Static libraries only;
binaries link their transitive static and whole-static libraries.

usage: build_host.py SRC_ROOT OUT_DIR [--uapi linux/x.h ...] module...

Linux UAPI headers named with --uapi are staged, with the headers they
include, from bionic/libc/kernel/android/uapi and then bionic/libc/kernel/uapi
of the same checkout (asm from
asm-arm64, then asm-generic) and searched after the macOS SDK headers.
"""
import concurrent.futures, glob, hashlib, json, os, subprocess, sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "colab"))
import closure

src_root, out = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
args = sys.argv[3:]
uapi_headers = [args[i + 1] for i, a in enumerate(args) if a == "--uapi"]
wanted = [a for i, a in enumerate(args) if a != "--uapi" and (i == 0 or args[i - 1] != "--uapi")]
modules, errors = closure.load(src_root)
if errors:
    sys.exit("\n".join(errors))

# The upstream payload is produced by the Linux host variant. The macOS build
# compiles the same source set: r1 keeps fs_config and canned_fs_config of
# libcutils, which e2fsdroid needs, only in the linux branch.
BRANCHES = ("host", "not_windows", "linux", "linux_glibc", "glibc", "host_linux", "linux_glibc_arm64")
GLOBAL = ["-O2", "-DANDROID", "-DNDEBUG", "-UDEBUG", "-D__compiler_offsetof=__builtin_offsetof",
          "-D__ANDROID_UNAVAILABLE_SYMBOLS_ARE_WEAK__", "-fPIC", "-funwind-tables", "-fstack-protector-strong",
          "-D_FORTIFY_SOURCE=0", "-Wno-error", "-Wno-everything", "-fno-exceptions", "-ffunction-sections", "-fdata-sections"]
NO_SIMD = {"libz", "libz_static", "libz_defaults"}
SDK = subprocess.run(["xcrun", "--sdk", "macosx", "--show-sdk-path"], capture_output=True, text=True,
                     check=True).stdout.strip()
SYS = ["-isysroot", SDK, "-mmacosx-version-min=11.0"]
# Source paths embedded by __FILE__ (assert) become relative to the checkout,
# so the binaries do not depend on where the work directory is.
PREFIX = [f"-ffile-prefix-map={src_root}/=", f"-ffile-prefix-map={out}/=out/"]

def stage_uapi(headers):
    import re as _re, shutil
    base = src_root / "bionic/libc/kernel/uapi"
    dest = out / "uapi"
    queue, done = list(headers), set()
    absent_uapi.clear()
    while queue:
        h = queue.pop()
        if h in done:
            continue
        done.add(h)
        overlay = src_root / "bionic/libc/kernel/android/uapi"
        cands = [overlay / h, base / h] if not h.startswith("asm/") else \
            [base / "asm-arm64" / h, base / "asm-generic" / h[4:]]
        srcf = next((c for c in cands if c.is_file()), None)
        if srcf is None:
            absent_uapi.append(h)  # guarded include; the compiler reports it if reached
            continue
        (dest / h).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(srcf, dest / h)
        queue += _re.findall(r'#include <([^>]+)>', srcf.read_text())
    return sorted(done)

absent_uapi = []
staged = stage_uapi(uapi_headers) if uapi_headers else []
if staged:
    SYS += ["-idirafter", str(out / "uapi")]

def first(v):
    if isinstance(v, closure.Select):
        return first(v.branches[0])
    return v

def merge(a, b):
    out = dict(a)
    for k, v in b.items():
        if k in ("name", "defaults"):
            continue
        if isinstance(v, closure.Select):
            v = first(v)
        out[k] = closure.add(out.get(k), v) if k in out else v
    return out

def definition(name):
    defs = [m for m in modules.get(name, []) if m["type"].startswith(("cc_", "toolchain_"))
            and not m["type"].startswith(("cc_test", "cc_fuzz", "cc_benchmark", "cc_prebuilt"))]
    if not defs:
        raise KeyError(name)
    return defs[0]

def props(m, stack=()):
    p = {}
    for d in closure.flatten(m["props"].get("defaults")):
        if d in stack:
            continue
        for dm in modules.get(d, []):
            if dm["type"].endswith("defaults"):
                p = merge(p, props(dm, stack + (d,)))
    p = merge(p, {k: v for k, v in m["props"].items()})
    target = p.pop("target", {}) or {}
    for b in BRANCHES:
        if isinstance(target, dict) and isinstance(target.get(b), dict):
            p = merge(p, target[b])
    arch = p.pop("arch", {}) or {}
    if any(d in NO_SIMD for d in [m["props"].get("name")] + closure.flatten(m["props"].get("defaults"))):
        # zlib: the x86_64 Linux host that produced the upstream payloads
        # builds without SIMD; its arm64 branch needs cpu_check_features,
        # which r1 provides only for Linux and Android.
        p = merge(p, {"cflags": ["-DCPU_NO_SIMD", "-DINFLATE_CHUNK_READ_64LE"]})
    elif isinstance(arch, dict) and isinstance(arch.get("arm64"), dict):
        p = merge(p, arch["arm64"])
    if isinstance(p.get("static"), dict):
        p = merge(p, p.pop("static"))
    return p

def lst(p, k):
    return [x for x in closure.flatten(p.get(k)) if isinstance(x, str)]

info = {}
def describe(name):
    if name in info:
        return info[name]
    m = definition(name)
    p = props(m)
    d = src_root / m["dir"]
    deps = lst(p, "static_libs") + lst(p, "whole_static_libs") + lst(p, "shared_libs") + lst(p, "header_libs")
    entry = {"name": name, "type": m["type"], "dir": d, "props": p, "deps": deps,
             "export": [d / x for x in lst(p, "export_include_dirs")] +
                       [src_root / x for x in lst(p, "export_system_include_dirs")]}
    info[name] = entry
    return entry

def exported(name, seen):
    if name in seen:
        return []
    seen.add(name)
    e = describe(name)
    inc = list(e["export"])
    keep = set(lst(e["props"], "export_static_lib_headers") + lst(e["props"], "export_shared_lib_headers") +
               lst(e["props"], "export_header_lib_headers") + lst(e["props"], "whole_static_libs"))
    for dep in e["deps"]:
        if dep in keep:
            inc += exported(dep, seen)
    return inc

def link_closure(name, seen=None):
    seen = seen if seen is not None else []
    if name in seen:
        return seen
    e = describe(name)
    seen.append(name)
    for dep in lst(e["props"], "static_libs") + lst(e["props"], "whole_static_libs") + lst(e["props"], "shared_libs"):
        link_closure(dep, seen)
    return seen

def compile_module(name):
    e = describe(name)
    p, d = e["props"], e["dir"]
    srcs = []
    for s in lst(p, "srcs"):
        srcs += sorted(glob.glob(str(d / s))) if "*" in s else [str(d / s)]
    srcs = [s for s in srcs if s.endswith((".c", ".cpp", ".cc")) and s not in {str(d / x) for x in lst(p, "exclude_srcs")}]
    inc = [str(d)] + [str(d / x) for x in lst(p, "local_include_dirs")] + \
          [str(src_root / x) for x in lst(p, "include_dirs")] + [str(x) for x in e["export"]]
    for dep in e["deps"]:
        inc += [str(x) for x in exported(dep, set())]
    objdir = out / "obj" / name
    objdir.mkdir(parents=True, exist_ok=True)
    objs = []
    def one(s):
        cpp = not s.endswith(".c")
        flags = GLOBAL + PREFIX + SYS + lst(p, "cflags") + (lst(p, "cppflags") + ["-std=gnu++20"] if cpp else
                                                    lst(p, "conlyflags") + ["-std=gnu17"])
        flags = [f for f in flags if not f.startswith("-Werror")]
        cmd = ["clang++" if cpp else "clang", *flags, *[f"-I{x}" for x in dict.fromkeys(inc)], "-c", s]
        key = hashlib.sha256("\0".join(cmd).encode() + Path(s).read_bytes()).hexdigest()[:20]
        o = objdir / (key + ".o")
        cmd += ["-o", str(o)]
        if o.exists():  # same command and same source bytes
            return str(o)
        r = subprocess.run(cmd, capture_output=True, text=True)
        if r.returncode:
            # Kept out of the archive. The binary link fails if any symbol
            # of a skipped source is needed, so the recorded skip proves the
            # tool does not depend on it.
            err = next((l for l in r.stderr.splitlines() if "error:" in l), r.stderr[-300:])
            skipped.setdefault(name, []).append({"source": str(Path(s).relative_to(src_root)), "error": err.split("error:", 1)[-1].strip()})
            return None
        return str(o)
    with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as ex:
        objs = [o for o in ex.map(one, srcs) if o]
    return objs, e["type"]

built = {}
skipped = {}
def build(name):
    if name in built:
        return built[name]
    objs, typ = compile_module(name)
    if "binary" in typ:
        libs = []
        for dep in link_closure(name)[1:]:
            a = build(dep)
            if a:
                libs.append(a)
        exe = out / "bin" / name
        exe.parent.mkdir(exist_ok=True)
        cmd = ["clang++", *SYS, *objs, *libs, *libs, "-lz", "-o", str(exe), "-Wl,-dead_strip"]
        r = subprocess.run(cmd, capture_output=True, text=True)
        if r.returncode:
            why = "\n".join(f"  skipped {n}: {x['source']}: {x['error']}" for n, rows in skipped.items() for x in rows)
            raise SystemExit(f"link {name}\n{r.stderr[-4000:]}\n{why}")
        built[name] = None
        return None
    if not objs:
        built[name] = None
        return None
    a = out / "lib" / f"{name}.a"
    a.parent.mkdir(exist_ok=True)
    a.unlink(missing_ok=True)
    subprocess.run(["ar", "rcs", str(a), *objs], check=True)
    built[name] = str(a)
    return str(a)

for w in wanted:
    build(w)
manifest = {n: {"dir": str(describe(n)["dir"].relative_to(src_root)), "type": describe(n)["type"]} for n in info}
(out / "modules.json").write_text(json.dumps({"modules": manifest, "skipped_sources": skipped, "uapi_headers": staged, "uapi_not_in_bionic": absent_uapi}, indent=1, sort_keys=True))
for n, rows in sorted(skipped.items()):
    for r in rows:
        print(f"skipped {n}: {r['source']}: {r['error']}")
for w in wanted:
    exe = out / "bin" / w
    print(w, hashlib.sha256(exe.read_bytes()).hexdigest() if exe.exists() else "(library)")
