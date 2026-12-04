#!/usr/bin/env python3
"""Atribui tentativas de syscall aos mapeamentos RX do trace ART fixado."""

import argparse
from collections import Counter
from dataclasses import dataclass
from hashlib import sha256
from pathlib import Path
import re
import subprocess

PAGE = 16384
SVC = bytes.fromhex("010000d4")
CALL = re.compile(r"^(\d+) \[([0-9a-f]+)\] (\w+)\(")
MAP = re.compile(
    r"\bmmap\([^,]+, (\d+), PROT_READ\|PROT_EXEC, [^,]+, \d+<([^>]+)>, "
    r"(0x[0-9a-f]+|0)\) = (0x[0-9a-f]+)$"
)
SPLIT_MAP = re.compile(r"^(\d+) \[[0-9a-f]+\] mmap\((.*) <unfinished \.\.\.>$")
RESUME_MAP = re.compile(r"^(\d+) \[[0-9a-f]+\] <\.\.\. mmap resumed>(.*)$")
UNMAP = re.compile(r"\bmunmap\((0x[0-9a-f]+), (\d+)\) = 0$")
SYMBOL = re.compile(r"([0-9a-f]+) ([0-9a-f]+) [tT] (\S+)")


@dataclass(frozen=True)
class Window:
    start: int
    end: int
    image: str
    file_offset: int

    def subtract(self, start, end):
        if end <= self.start or self.end <= start:
            return [self]
        remaining = []
        if self.start < start:
            remaining.append(Window(self.start, start, self.image, self.file_offset))
        if end < self.end:
            remaining.append(Window(end, self.end, self.image, self.file_offset + end - self.start))
        return remaining


def symbol_table(nm, path, dynamic):
    command = [str(nm), "--print-size", "--numeric-sort", str(path)]
    if dynamic:
        command.insert(1, "--dynamic")
    symbols = []
    for line in subprocess.check_output(command, text=True).splitlines():
        match = SYMBOL.fullmatch(line)
        if match:
            address, size, name = match.groups()
            start = int(address, 16)
            symbols.append((start, start + int(size, 16), name.split("@", 1)[0]))
    return symbols


def find_image(trace, images):
    windows = []
    attempts = Counter()
    split_mmaps = {}
    tids = set()
    for line in trace:
        match = CALL.match(line)
        if match:
            tid, pc, name = match.groups()
            tids.add(tid)
            pc = int(pc, 16)
            if name == "getpid" and not windows:
                # A saída do SVC de getpid em +0xb9f28 identifica o linker
                # fixado na AET-012. Confira o opcode antes de usar a base.
                if images["linker64"][0][0xb9f24:0xb9f28] != SVC:
                    raise ValueError("âncora de getpid ausente no linker fixado")
                base = pc - 0xb9f28
                windows.append(Window(base + 0x4c000, base + 0x15f9e0, "linker64", 0x4c000))
            image = next((w for w in windows if w.start <= pc - 4 < w.end), None)
            if image is None:
                attempts[name, "não atribuído", "-", "-", "indeterminado"] += 1
            else:
                offset = image.file_offset + pc - 4 - image.start
                binary, symbols = images.get(image.image, (b"", []))
                symbol = next((s for start, end, s in symbols if start <= offset < end), "-")
                opcode = "svc #0" if binary[offset:offset + 4] == SVC else "não conferido"
                attempts[name, image.image, f"{offset:#x}", symbol, opcode] += 1

        split = SPLIT_MAP.fullmatch(line)
        if split:
            split_mmaps[split[1]] = f"mmap({split[2]}"
        resumed = RESUME_MAP.fullmatch(line)
        if resumed:
            line = split_mmaps.pop(resumed[1], "") + resumed[2]
        mapped = MAP.search(line)
        if mapped:
            length, path, offset, address = mapped.groups()
            start = int(address, 16)
            end = start + ((int(length) + PAGE - 1) // PAGE) * PAGE
            windows = [part for w in windows for part in w.subtract(start, end)]
            windows.append(Window(start, end, Path(path).name, int(offset, 0)))
        removed = UNMAP.search(line)
        if removed:
            start = int(removed[1], 16)
            end = start + ((int(removed[2]) + PAGE - 1) // PAGE) * PAGE
            windows = [part for w in windows for part in w.subtract(start, end)]
    return attempts, tids


def main():
    root = Path(__file__).resolve().parents[2]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path, nargs="+")
    parser.add_argument("--bionic", type=Path, default=root / "target/differential/bionic")
    parser.add_argument("--nm", type=Path, required=True, help="llvm-nm do NDK fixado")
    args = parser.parse_args()
    images = {}
    lock = (root / "tests/differential/bionic.lock").read_text().splitlines()
    hashes = {Path(name).name: digest for digest, name in (line.split() for line in lock)}
    for image, dynamic in [("linker64", False), ("libc.so", True)]:
        path = args.bionic / image
        binary = path.read_bytes()
        if sha256(binary).hexdigest() != hashes[image]:
            parser.error(f"SHA-256 incompatível: {path}")
        images[image] = (binary, symbol_table(args.nm, path, dynamic))

    records = []
    for trace in args.trace:
        data = trace.read_bytes()
        attempts, tids = find_image(data.decode().splitlines(), images)
        if not attempts:
            parser.error(f"trace sem tentativas: {trace}")
        records.append((trace.stem, attempts))
        print(f"# trace={trace.name} SHA256={sha256(data).hexdigest()} TIDs={','.join(sorted(tids))}")
    print("caso\tsyscall\timagem\toffset_svc\tsimbolo\tinstrucao\ttentativas")
    for name, attempts in records:
        for key, count in sorted(attempts.items()):
            print("\t".join((name, *key, str(count))))


if __name__ == "__main__":
    main()
