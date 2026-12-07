#!/usr/bin/env python3
"""Check the linked ARM64/Linux worker ABI in a release differential driver."""
import argparse
import hashlib
from pathlib import Path
import re
import subprocess


CALLS = {
    "_aether_linux_svc_bridge": ["_aether_linux_svc", "_aether_linux_exit_thread_frame"],
    "_aether_linux_clone_bridge": ["_aether_linux_clone"],
    "_aether_linux_teardown_bridge": ["_aether_linux_teardown_frame"],
    "_aether_linux_enter_thread": ["_aether_linux_set_thread_frame"],
    "_aether_linux_leave_thread": [],
}


def frame_code(lines):
    """Ignore placement while retaining exact instructions and branch destinations."""
    base = lines[0][0]
    result = []
    for _, mnemonic, operands in lines:
        if mnemonic == "b" or mnemonic.startswith("b."):
            if re.fullmatch(r"0x[0-9a-f]+", operands):
                operands = f"frame{int(operands, 16) - base:+d}"
        result.append(f"{mnemonic} {operands}".rstrip())
    return "\n".join(result).encode()


def inspect(binary):
    symbols = subprocess.check_output(["xcrun", "nm", "-m", binary], text=True)
    expected = {name for calls in CALLS.values() for name in calls}
    for name in expected:
        definitions = [line for line in symbols.splitlines() if line.endswith(" " + name)]
        if len(definitions) != 1 or "(__TEXT,__text) external " not in definitions[0]:
            raise ValueError(f"{name}: expected exactly one linked external text definition")

    disassembly = subprocess.check_output(
        ["xcrun", "llvm-objdump", "--macho", "--arch=arm64", "--no-show-raw-insn",
         "--disassemble-symbols=" + ",".join(CALLS), binary], text=True
    )
    frames = {}
    active = None
    for line in disassembly.splitlines():
        if line.endswith(":"):
            active = line[:-1] if line[:-1] in CALLS else None
            if active:
                if active in frames:
                    raise ValueError(f"duplicate frame: {active}")
                frames[active] = []
        elif active:
            row = re.fullmatch(r"([0-9a-f]+):\s+(\S+)(?:\s+(.*))?", line)
            if row:
                frames[active].append((int(row[1], 16), row[2], (row[3] or "").strip()))
    for frame, calls in CALLS.items():
        lines = frames.get(frame)
        if not lines:
            raise ValueError(f"missing frame: {frame}")
        actual = [operands for _, op, operands in lines if op == "bl"]
        if actual != calls or any(op == "blr" for _, op, _ in lines):
            raise ValueError(f"{frame}: direct calls {actual}, expected {calls}")
        yield "\t".join((frame, str(len(lines)), hashlib.sha256(frame_code(lines)).hexdigest(),
                         ",".join(actual) or "-"))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--expect", type=Path, help="compare all five normalized frames")
    args = parser.parse_args()
    report = "\n".join(inspect(str(args.binary))) + "\n"
    print(report, end="")
    if args.expect and args.expect.read_text() != report:
        raise SystemExit("worker ABI differs from the reference")
