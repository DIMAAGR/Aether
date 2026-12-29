"""Compile a private R/D probe. Only the unoptimized sentinel may be executed."""
from dataclasses import dataclass
import os
from pathlib import Path
import re
import subprocess

from .bench_receipts import digest, require
from .selecao import ROOT


STAGES = ROOT/"src/platforms/macos/stages.rs"
PRINCIPAL = ROOT/"src/subsystems/android/binder/policy/principal.rs"


def sources():
    policy = PRINCIPAL.read_bytes()
    start = b"    const VISUAL_CONTEXT:"
    end = b"    pub(in super::super) fn context("
    require(policy.count(start) == policy.count(end) == 1, "ambiguous policy")
    method = policy[policy.index(start):policy.index(end)]
    require(method.count(b"fn ") == method.count(b"fn matches_visual_context(") == 1,
            "policy boundary changed")
    return {"decision.rs": b"pub struct FixturePrincipal;\nimpl FixturePrincipal {\n"+method+b"}\n",
            "stages.rs": STAGES.read_bytes(), "main.rs": Path(__file__).with_suffix(".rs").read_bytes()}


def validate(files):
    require(files == sources(), "unexpected fixture")


def _count(source):
    # This source is never linked into an inspected artifact.
    for needle, replacement in (
        (b"let bits = ON.load(Ordering::Relaxed);",
         b"let bits = { LOADS.fetch_add(1,Ordering::Relaxed); ON.load(Ordering::Relaxed) };"),
        (b"DESTINATION\n            .try_with", b'{ assert!(routes < ROUTE); DESTINATION }.try_with'),
        (b"if let Ok(mut output) = OUTPUT.lock()", b"if let Ok(mut output) = { assert!(false); OUTPUT.lock() }"),
    ):
        require(source.count(needle) == 1, "instrumentation site changed")
        source = source.replace(needle, replacement)
    return source + b"""
static LOADS: AtomicUsize = AtomicUsize::new(0);
pub fn sentinel_loads() -> usize {
    assert_eq!(ON.load(Ordering::Relaxed), 0);
    assert_eq!(OUTPUT.lock().unwrap().records, 0);
    LOADS.load(Ordering::Relaxed)
}
"""


def _run(path, *args):
    return subprocess.run(args, cwd=path, check=True, timeout=60, stdout=subprocess.PIPE,
                          env={**os.environ, "CARGO_NET_OFFLINE": "true"}).stdout


def _compile(folder, mode, checked):
    require(mode in ("R", "D"), "unsupported probe")
    path = folder/mode
    path.mkdir(0o700)
    files = sources()
    validate(files)
    flags = ["--cfg", 'feature="telemetry"'] if mode == "D" else []
    if checked:
        flags += ["--cfg", "sentinel"]
        files["stages.rs"] = _count(files["stages.rs"])
    else:
        flags += ["-O", "--emit=link,dep-info,llvm-ir"]
    for name, data in files.items():
        (path/name).write_bytes(data)
    _run(path, "rustc", "--edition=2024", "--crate-name=probe", "-Ccodegen-units=1",
         *flags, "main.rs")
    return path


def sentinel(folder, mode):
    return _run(_compile(folder, mode, True), "./probe")


@dataclass(frozen=True)
class Artifact:
    source: str
    binary: str
    dependencies: str
    symbols: str
    code: str
    ir: str


def artifact(folder, mode):
    path = _compile(folder, mode, False)
    files = {name: (path/name).read_bytes() for name in sources()}
    validate(files)
    source = digest(b"".join(digest(files[n]).encode() for n in sorted(files)))
    binary = digest((path/"probe").read_bytes())
    symbols = _run(path, "nm", "-n", "probe").decode()
    code = _run(path, "otool", "-tv", "probe").decode()
    ir = (path/"probe.ll").read_text()
    deps = (path/"probe.d").read_text()
    require(digest((path/"probe").read_bytes()) == binary, "changed artifact")
    code = code.partition("_aether_fixture_batch:")[2].split("\n_", 1)[0]
    ir = ir.partition("void @aether_fixture_batch(")[2].split("\n}", 1)[0]
    print(mode, "source", source, "binary", binary, "deps", deps.partition("probe: ")[2].splitlines()[:1])
    return Artifact(source, binary, deps, symbols, code, ir)


def inspect(mode, proof):
    """Strict Apple arm64 lowering. Unknown compiler shapes stay unverified."""
    require(mode in ("R", "D"), "unsupported probe")
    off = mode == "D"
    expected = "probe: main.rs decision.rs" + (" stages.rs" if off else "")
    require(expected in proof.dependencies.splitlines(), "different dependencies")
    require(re.search(r"icmp eq i64 [^,\n]+, 38$", proof.ir, re.M),
            "decision missing in IR")
    batch = re.findall(r"^([0-9a-f]+) T _aether_fixture_batch$", proof.symbols, re.M)
    lines = proof.code.strip().splitlines()
    require(len(batch) == 1 and lines and lines[0].startswith(batch[0]+"\t"),
            "missing or mismatched batch")
    require("ldrb\t" in proof.code and ", #0x26" in proof.code and
            "ccmp\t" in proof.code and "#0x3a75" in proof.code, "missing SID decision")
    stores = [i for i, line in enumerate(lines)
              if re.search(r"\tstrb\tw\d+, \[x\d+\], #0x1$", line)]
    require(len(stores) == 1, "unrecognized answer loop")
    store = stores[0]
    symbols = re.findall(r"^([0-9a-f]+) \w _(\w+6stages2ON)$", proof.symbols, re.M)
    if not off:
        require(not symbols and "6stages" not in proof.symbols and "atomic" not in proof.ir
                and "6stages" not in proof.ir and "\tblr\t" not in proof.code,
                "reference retains routing")
        return
    require(len(symbols) == 1, "missing route word")
    address, name = symbols[0]
    require(proof.ir.count("load atomic i64, ptr @"+name+" monotonic") == 1,
            "missing atomic route load")
    # Resolve the page + offset to the named static. Do not count arbitrary
    # loads, e.g. the TLS resolver or the read of the input slice.
    loads = []
    for i, line in enumerate(lines):
        access = re.search(r"\tldr\t(x\d+), \[(x\d+), #(0x[0-9a-f]+)\]$", line)
        if access and i > store:
            value, base, offset = access.groups()
            page = int(address, 16) - int(offset, 16)
            if any("\tadrp\t"+base+", " in item and item.endswith("; "+hex(page))
                   for item in lines[:store]):
                loads.append((i, value))
    require(len(loads) == 1, "route load outside observed loop")
    i, register = loads[0]
    require(i > store + 2 and "\tb.eq\t" in lines[store+2] and
            int(lines[store+2].split()[-1], 16) > int(lines[i].split()[0], 16),
            "unrecognized loop exit")
    require(i + 2 < len(lines) and lines[i+1].endswith("\tcmp\t"+register+", #0x2")
            and "\tb.lo\t" in lines[i+2], "missing route branch")
    target = int(lines[i+2].split()[-1], 16)
    start = int(lines[store].split()[0], 16)
    # With ON zero, the TLS branch is skipped and bit 0 is clear. The SID
    # length check then returns to the answer store, enclosing the load.
    tail = [line for line in lines if int(line.split()[0], 16) >= target]
    require(tail and int(tail[0].split()[0], 16) == target
            and "\ttbnz\tw"+register[1:]+", #0x0," in tail[0], "missing v1 guard")
    require(any(", #0x26" in l for l in tail[:6]) and
            any("\tb.eq\t" in l and int(l.split()[-1], 16) < start for l in tail[:8]),
            "missing decision back edge")
    print("D route", address, lines[i], lines[i+1], lines[i+2], tail[0])
