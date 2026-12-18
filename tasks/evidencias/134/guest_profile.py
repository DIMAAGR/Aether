"""Attribute host `sample` self time of one hosted worker to guest ELF symbols.

Phase 1 instrument of the post-M06 campaign. Read only: it observes the
worker with macOS `vmmap` and `sample` and never changes the runtime.

The worker maps each guest ELF from its file, so `vmmap -wide` names the
path. A library's load base is its lowest mapped region, and its extent comes
from its ELF program headers, so an address inside an anonymous copy of a
segment still resolves. Symbols are `.dynsym` plus the MiniDebugInfo symbol
table (`.gnu_debugdata`, xz) that AOSP keeps in stripped libraries.

usage:
  guest_profile.py capture <pid> <seconds> <outdir>
  guest_profile.py report <outdir> [--thread N] [--top N]
"""
import bisect
import collections
import lzma
import os
import re
import struct
import subprocess
import sys
from pathlib import Path

NDK = Path.home() / "Library/Android/sdk/ndk"
REGION = re.compile(r"^(.{0,27}?)\s+([0-9a-f]+)-([0-9a-f]+)\s+\[.*?\]\s+(\S+)\s+SM=\S+\s+(/.*)$")
FRAME = re.compile(r"^([ +!:|]*)(\d+) (.*)$")
UNKNOWN = re.compile(r"\?\?\?\s+\(in <unknown binary>\)\s+\[0x([0-9a-f]+)\]")
KNOWN = re.compile(r"^(.*?)\s+\(in ([^)]+)\)")


def tool(name):
    for bin_dir in sorted(NDK.glob("*/toolchains/llvm/prebuilt/*/bin"), reverse=True):
        if (bin_dir / name).is_file():
            return bin_dir / name
    raise SystemExit(f"{name}: NDK llvm tool not found")


def capture(pid, seconds, out):
    out.mkdir(parents=True, exist_ok=True)
    maps = subprocess.run(["vmmap", "-wide", str(pid)], capture_output=True, text=True)
    (out / "vmmap.txt").write_text(maps.stdout)
    subprocess.run(["sample", str(pid), str(seconds), "1", "-file", str(out / "sample.txt")],
                   capture_output=True, check=True)
    late = subprocess.run(["vmmap", "-wide", str(pid)], capture_output=True, text=True)
    (out / "vmmap-late.txt").write_text(late.stdout)
    # A session is archived when it ends: keep extents and symbols now.
    tables = out / "symbols"
    tables.mkdir(exist_ok=True)
    with (out / "libs.tsv").open("w") as f:
        for i, (base, end, path) in enumerate(libraries(out)):
            addrs, names = symbols(path)
            (tables / f"{i}.tsv").write_text("".join(f"{a:x}\t{n}\n" for a, n in zip(addrs, names)))
            f.write(f"{base:x}\t{end:x}\t{i}\t{path}\n")


def saved(out):
    """Libraries and symbol tables recorded at capture time, if any."""
    index = out / "libs.tsv"
    if not index.is_file():
        return None
    libs = []
    for line in index.read_text().splitlines():
        base, end, i, path = line.split("\t", 3)
        path = Path(path)
        addrs, names = [], []
        for row in (out / "symbols" / f"{i}.tsv").read_text().splitlines():
            a, n = row.split("\t", 1)
            addrs.append(int(a, 16))
            names.append(n)
        symbols.__defaults__[0][path] = (addrs, names)
        libs.append((int(base, 16), int(end, 16), path))
    return sorted(libs)


def elf_extent(path):
    data = path.read_bytes()
    if data[:4] != b"\x7fELF":
        return None
    phoff = struct.unpack_from("<Q", data, 0x20)[0]
    phentsize, phnum = struct.unpack_from("<HH", data, 0x36)
    end = 0
    for i in range(phnum):
        p_type, _, _, vaddr, _, _, memsz, _ = struct.unpack_from("<IIQQQQQQ", data, phoff + i * phentsize)
        if p_type == 1:
            end = max(end, vaddr + memsz)
    return end


def symbols(path, cache={}):
    if path in cache:
        return cache[path]
    nm, objcopy = tool("llvm-nm"), tool("llvm-objcopy")
    names = {}

    def load(target, dynamic):
        args = [str(nm), "--defined-only", "-n", "--no-demangle"] + (["-D"] if dynamic else []) + [str(target)]
        for line in subprocess.run(args, capture_output=True, text=True).stdout.splitlines():
            parts = line.split()
            if len(parts) == 3 and parts[1] in "tTwW":
                names.setdefault(int(parts[0], 16), parts[2])

    load(path, True)
    tmp = Path(os.environ.get("TMPDIR", "/tmp")) / f"guest-profile-{os.getpid()}-{path.name}"
    packed = tmp.with_suffix(".xz")
    # objcopy's output keeps the source's mode (read-only for installed
    # libraries), so the decompressed table goes to a file of its own.
    debug = tmp.with_suffix(".debug")
    if subprocess.run([str(objcopy), f"--dump-section=.gnu_debugdata={packed}", str(path), str(tmp)],
                      capture_output=True).returncode == 0 and packed.is_file():
        try:
            debug.write_bytes(lzma.decompress(packed.read_bytes()))
            load(debug, False)
        except lzma.LZMAError:
            pass
    for f in (tmp, packed, debug):
        if f.exists():
            f.unlink()
    table = sorted(names.items())
    cache[path] = ([a for a, _ in table], [n for _, n in table])
    return cache[path]


def demangle(names):
    filt = tool("llvm-cxxfilt")
    result = subprocess.run([str(filt)], input="\n".join(names), capture_output=True, text=True)
    return dict(zip(names, result.stdout.splitlines()))


def libraries(out):
    bases = {}
    for name in ("vmmap.txt", "vmmap-late.txt"):
        f = out / name
        if not f.is_file():
            continue
        for line in f.read_text().splitlines():
            m = REGION.match(line)
            if not m:
                continue
            path = Path(m.group(5).strip())
            if path.suffix != ".so" and ".so." not in path.name:
                continue
            start = int(m.group(2), 16)
            bases[path] = min(bases.get(path, start), start)
    libs = []
    for path, base in bases.items():
        if path.is_file():
            extent = elf_extent(path)
            if extent:
                libs.append((base, base + extent, path))
    return sorted(libs)


def threads(sample):
    """Yield (thread, self counts by frame) from the call graph section."""
    lines = sample.read_text(errors="replace").splitlines()
    try:
        start = next(i for i, l in enumerate(lines) if l.startswith("Call graph:"))
    except StopIteration:
        return
    current, stack, selfs = None, [], None
    for line in lines[start + 1:]:
        if not line.strip() or line.startswith("Total number in stack"):
            break
        m = FRAME.match(line.rstrip())
        if not m:
            continue
        depth, count, frame = len(m.group(1)), int(m.group(2)), m.group(3)
        if frame.startswith("Thread_"):
            if current is not None:
                yield current, selfs
            current, stack, selfs = frame.split()[0], [], collections.Counter()
            stack = [(depth, count, frame)]
            continue
        while stack and stack[-1][0] >= depth:
            d, c, f = stack.pop()
            selfs[f] += c
        if stack:
            d, c, f = stack[-1]
            stack[-1] = (d, c - count, f)
        stack.append((depth, count, frame))
    if current is not None:
        while stack:
            d, c, f = stack.pop()
            selfs[f] += c
        yield current, selfs


def resolve(frame, libs, starts):
    m = UNKNOWN.search(frame)
    if m:
        address = int(m.group(1), 16)
        i = bisect.bisect_right(starts, address) - 1
        if i >= 0 and address < libs[i][1]:
            base, _, path = libs[i]
            addrs, names = symbols(path)
            j = bisect.bisect_right(addrs, address - base) - 1
            return path.name, names[j] if j >= 0 else "?"
        return "unmapped", "?"
    m = KNOWN.match(frame)
    if m:
        return m.group(2), m.group(1).strip()
    return "?", frame


CATEGORIES = [
    ("dex-open-verify", r"DexFileVerifier|adler32|DexFileLoader|ArtDexFileLoader|crc32|inflate|zip|Zip"),
    ("method-verify", r"verifier::|RegType|MethodVerifier|VerifierDeps"),
    ("class-link", r"ClassLinker|DexFile::Find|ClassAccessor|mirror::Class::Find|LinkMethods|LoadMethod|DexCache|ClassTable|InternTable|Intern"),
    ("interpreter", r"interpreter::|ExecuteSwitch|DoCall|DoInvoke|ShadowFrame|ArtMethod::Invoke|art_quick|Instrumentation"),
    ("jni-native", r"JNI|CheckJNI|jni::|Jni"),
    ("gc-alloc", r"gc::|Heap::|SemiSpace|RosAlloc|BumpPointer|Allocat|mark_sweep|Collector"),
    ("aether-memory", r"AddressSpace|memory::"),
    ("aether-other", r"^aether$"),
    ("host-io", r"^(pread|pwrite|read|write|__openat|lstat|fgetxattr|getxattr|__fcntl|ftruncate|__renameatx_np)$"),
    ("host-sync", r"psynch|_tlv_get_addr|futex"),
]


def category(lib, symbol):
    for name, pattern in CATEGORIES:
        if name == "aether-other":
            if lib == "aether":
                return name
            continue
        if re.search(pattern, symbol) or (name == "dex-open-verify" and lib == "libz.so"):
            return name
    return f"other:{lib}"


def report(out, thread_filter, top):
    libs = saved(out) or libraries(out)
    starts = [l[0] for l in libs]
    per_lib = collections.Counter()
    per_symbol = collections.Counter()
    total = 0
    for thread, selfs in threads(out / "sample.txt"):
        if thread_filter and thread != thread_filter:
            continue
        for frame, count in selfs.items():
            if count <= 0:
                continue
            lib, symbol = resolve(frame, libs, starts)
            if lib == "libsystem_kernel.dylib" and symbol in ("kevent", "__psynch_cvwait", "__semwait_signal",
                                                                "__sigwait", "poll", "read", "mach_msg2_trap", "__recvfrom"):
                lib = "wait"
            per_lib[lib] += count
            per_symbol[(lib, symbol)] += count
            total += count
    busy = total - per_lib["wait"]
    print(f"samples={total} busy={busy} libraries_mapped={len(libs)}")
    for lib, n in per_lib.most_common(top):
        print(f"{n:8d} {100 * n / max(busy, 1):6.1f}%  {lib}")
    names = demangle([s for (_, s) in per_symbol])
    per_category = collections.Counter()
    for (lib, symbol), n in per_symbol.items():
        if lib != "wait":
            per_category[category(lib, names.get(symbol, symbol))] += n
    print("-- categories (busy share)")
    for name, n in per_category.most_common(top):
        print(f"{n:8d} {100 * n / max(busy, 1):6.1f}%  {name}")
    print("-- symbols (busy share)")
    for (lib, symbol), n in [kv for kv in per_symbol.most_common() if kv[0][0] != "wait"][:top]:
        print(f"{n:8d} {100 * n / max(busy, 1):6.1f}%  {lib}  {names.get(symbol, symbol)[:140]}")


def main(argv):
    if argv[:1] == ["capture"] and len(argv) == 4:
        capture(int(argv[1]), int(argv[2]), Path(argv[3]))
    elif argv[:1] == ["report"] and len(argv) >= 2:
        args = argv[2:]
        thread = args[args.index("--thread") + 1] if "--thread" in args else None
        top = int(args[args.index("--top") + 1]) if "--top" in args else 25
        report(Path(argv[1]), thread, top)
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
