"""Offline M5 controls. Raw child output is inherited by evidence-run."""
import hashlib
from pathlib import Path
import subprocess
import sys
import tempfile


def main(binary, folder):
    failures = []

    def check(path, expected):
        print(path.name, flush=True)
        result = subprocess.run([binary, path], timeout=10)
        print(f"exit={result.returncode} expected={expected}", flush=True)
        if result.returncode != expected:
            failures.append(path.name)

    manifest = Path(__file__).with_name("SHA256SUMS")
    with tempfile.TemporaryDirectory() as temp:
        for line in manifest.read_text().splitlines():
            digest, name = line.split()
            data = (folder / name).read_bytes()
            if hashlib.sha256(data).hexdigest() != digest:
                raise ValueError(f"unreviewed fixture: {name}")
            # Give the native reader only a private copy of the verified bytes.
            path = Path(temp) / name
            path.write_bytes(data)
            check(path, 0)
            if path.suffix not in (".mid", ".wav"):
                continue
            short = path.with_stem("short")
            short.write_bytes(data[:4])
            check(short, 1)
            wrong = path.with_stem("wrong")
            if path.suffix == ".mid":
                # Valid sequence with a different first pitch.
                note = bytes.fromhex("90 45 40 60 80 45 00")
                shifted = bytes.fromhex("90 46 40 60 80 46 00")
                wrong.write_bytes(data.replace(note, shifted, 1))
            else:
                # RIFF with the original duration but no signal.
                wrong.write_bytes(data[:44] + bytes(len(data) - 44))
            check(wrong, 1)
    if failures:
        sys.exit("unexpected results: " + ", ".join(failures))


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(), Path(sys.argv[2]))
