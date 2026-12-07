#!/usr/bin/env python3
"""Verify the five linked worker frames against their pre-link ARM64 text."""
import argparse
import hashlib
from pathlib import Path
import re
import subprocess
import sys
import tempfile
from typing import NamedTuple


CALLS = {
    "_aether_linux_svc_bridge": ["_aether_linux_svc", "_aether_linux_exit_thread_frame"],
    "_aether_linux_clone_bridge": ["_aether_linux_clone"],
    "_aether_linux_teardown_bridge": ["_aether_linux_teardown_frame"],
    "_aether_linux_enter_thread": ["_aether_linux_set_thread_frame"],
    "_aether_linux_leave_thread": [],
}
ROOT = Path(__file__).resolve().parents[3]
FRAME = ROOT / "src/platforms/macos/thread_pointer/bridge_frame.S"
ASSEMBLY = ROOT / "src/subsystems/linux/arch/aarch64_darwin/linux_entry.S"


def xcrun(*args):
    return subprocess.check_output(["xcrun", *args], text=True)


class Instruction(NamedTuple):
    address: int
    raw: bytes
    mnemonic: str
    operands: str


def frame_code(lines):
    """Keep the original AET-104 normalization, including every operand."""
    result = []
    for row in lines:
        operands = row.operands
        if row.mnemonic == "b" or row.mnemonic.startswith("b."):
            if re.fullmatch(r"0x[0-9a-f]+", operands):
                operands = f"frame{int(operands, 16) - lines[0].address:+d}"
        result.append(f"{row.mnemonic} {operands}".rstrip())
    return "\n".join(result).encode()


def bounds(name, starts, section):
    addresses = [address for address, symbol in starts if symbol == name]
    if len(addresses) != 1:
        raise ValueError(f"{name}: expected exactly one start, found {len(addresses)}")
    start = addresses[0]
    end = min((address for address, _ in starts if start < address < section.stop),
              default=section.stop)
    if start not in section or start % 4 or end % 4 or end <= start:
        raise ValueError(f"{name}: inconsistent text bounds {start:#x}..{end:#x}")
    return range(start, end, 4)


def text_frames(path, linked):
    filetype = "EXECUTE" if linked else "OBJECT"
    if not re.search(rf"^MH_MAGIC_64\s+ARM64\s+\S+\s+\S+\s+{filetype}\s",
                     xcrun("otool", "-hv", path), re.M):
        raise ValueError(f"{path}: expected ARM64 Mach-O {filetype}")
    sections = re.findall(r"^\s*\d+ __text\s+([\da-f]+)\s+([\da-f]+) TEXT\s*$",
                          xcrun("llvm-objdump", "--macho", "--section-headers", path), re.M)
    if len(sections) != 1:
        raise ValueError(f"{path}: missing or duplicate __text section")
    size, base = (int(field, 16) for field in sections[0])
    section = range(base, base + size)
    symbols = xcrun("nm", "-m", path).splitlines()
    text = [(int(m[1], 16), m[2]) for line in symbols if
            (m := re.fullmatch(r"([0-9a-f]+) \(__TEXT,__text\) .+ (\S+)", line))]
    starts = text
    if linked:
        for target in {name for calls in CALLS.values() for name in calls}:
            definitions = [line for line in symbols if line.endswith(" " + target)]
            if len(definitions) != 1 or "(__TEXT,__text) external " not in definitions[0]:
                raise ValueError(f"{target}: expected one external text definition")
        table = xcrun("llvm-objdump", "--macho", "--function-starts=both", path)
        starts = [(int(m[1], 16), m[2] or "") for line in table.splitlines()
                  if (m := re.fullmatch(r"([0-9a-f]+)(?:\s+(\S+))?\s*", line))]
    spans = {name: bounds(name, starts, section) for name in CALLS}
    if linked:
        for name, span in spans.items():
            if bounds(name, text, section).start != span.start:
                raise ValueError(f"{name}: symbol and LC_FUNCTION_STARTS disagree")
    # Use addresses, not label lines: an internal label cannot hide the tail.
    owners = {address: name for name, span in spans.items() for address in span}
    if len(owners) != sum(map(len, spans.values())):
        raise ValueError(f"{path}: overlapping frame bounds")
    frames = {name: [] for name in CALLS}
    disassembly = xcrun("llvm-objdump", "--macho", "--arch=arm64", "--disassemble", path)
    row = re.compile(r"^\s*([0-9a-f]+):\s+((?:[0-9a-f]{2} ){3}[0-9a-f]{2})\s+(\S+)(?:\s+(.*))?$")
    for line in disassembly.splitlines():
        match = row.fullmatch(line)
        if match and (name := owners.get(address := int(match[1], 16))):
            frames[name].append(Instruction(address, bytes.fromhex(match[2]), match[3],
                                             (match[4] or "").strip()))
    for name, span in spans.items():
        if [row.address for row in frames[name]] != list(span):
            raise ValueError(f"{path}: incomplete or duplicate disassembly for {name}")
    return frames


def verify_frame(name, original, linked, calls):
    if not original or len(original) > len(linked):
        raise ValueError(f"{name}: missing or inconsistent object/linked bounds")
    body = linked[:len(original)]
    if frame_code(original) != frame_code(body):
        raise ValueError(f"{name}: instructions or branch targets differ from object")
    for src, dst in zip(original, body):
        # ARM64_RELOC_BRANCH26 changes only the displacement of a named target.
        if src.raw != dst.raw and not (
            src.mnemonic in ("b", "bl") and src.operands.startswith("_") and
            int.from_bytes(src.raw, "little") >> 26 == int.from_bytes(dst.raw, "little") >> 26
        ):
            raise ValueError(f"{name}: unexpected encoding at {dst.address:#x}")
    actual = [row.operands for row in body if row.mnemonic == "bl"]
    if actual != calls or any(row.mnemonic == "blr" for row in body):
        raise ValueError(f"{name}: direct calls {actual}, expected {calls}")
    padding = linked[len(body):]
    for row in padding:
        if row.raw != bytes(4):
            raise ValueError(f"{name}: unexpected bytes outside frame at {row.address:#x}: {row.raw.hex()}")
    if padding:
        print(f"padding\t{name}\t{padding[0].address:#x}..{padding[-1].address + 4:#x}"
              f"\t{4 * len(padding)} zero bytes", file=sys.stderr)
    return "\t".join((name, str(len(body)), hashlib.sha256(frame_code(body)).hexdigest(),
                      ",".join(actual) or "-"))


def inspect(binary, obj):
    original = text_frames(obj, linked=False)
    linked = text_frames(binary, linked=True)
    return "\n".join(verify_frame(name, original[name], linked[name], calls)
                     for name, calls in CALLS.items()) + "\n"


def check_reference(report, expected):
    if report != expected:
        raise ValueError("worker ABI differs from the reference")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--object", type=Path, help="matching pre-link Mach-O containing all five frames")
    parser.add_argument("--expect", type=Path, help="compare all five normalized frames")
    args = parser.parse_args()
    try:
        with tempfile.TemporaryDirectory() as tmp:
            obj = args.object
            if obj is None:
                # For a binary from this checkout, assemble its actual production
                # input on its own, with no code or boundary labels appended.
                obj = Path(tmp) / "worker.o"
                xcrun("clang", "-arch", "arm64", "-include", FRAME, "-c", ASSEMBLY, "-o", obj)
            report = inspect(args.binary, obj)
        print(report, end="")
        if args.expect:
            check_reference(report, args.expect.read_text())
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        raise SystemExit(str(error))
