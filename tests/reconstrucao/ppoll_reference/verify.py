"""Compare existing linux-memory receipts without running either endpoint."""
import argparse
import hashlib
from pathlib import Path
import re

SCRIPT = Path(__file__).with_name("ppoll_reference.txt")


def receipt(directory):
    if (directory / "exit.txt").read_bytes() != b"0\n" or (directory / "stderr.log").read_bytes():
        raise ValueError(f"{directory.name}: failed or noisy process")
    return (directory / "stdout.log").read_bytes().decode("utf-8")


def oracle(script):
    # Both existing drivers strip these comments. Keep the expected results
    # independent of either observed transcript, including agreement on errors.
    expected = []
    for line in script.decode().splitlines():
        if not line or line.startswith("#"):
            continue
        command, result = line.split(" # ")
        expected.append(f"memoria: {command.split()[0]} {result}\n")
    return expected + ["retorno: 0\n"]


def compare(side, actual, expected):
    if len(actual) != len(expected):
        raise ValueError(f"{side}: incomplete or extra output")
    for number, (got, want) in enumerate(zip(actual, expected)):
        if got != want:
            raise ValueError(f"{side}: observation {number}, expected {want.strip()}")


def verify(mac, android, remote):
    script = SCRIPT.read_bytes()
    digest = hashlib.sha256(script).hexdigest()
    remote_id = digest + r" +/data/local/tmp/aether-diff/ppoll_reference\.txt\n"
    if not re.fullmatch(remote_id, receipt(remote)):
        raise ValueError("remote script identity")
    steps = oracle(script)
    compare("Mac", receipt(mac).splitlines(True), [f"sha256: {digest}\n", *steps])
    output = receipt(android).splitlines(True)
    if not output or not re.fullmatch(r"filho [1-9][0-9]*: saída 0\n", output.pop()):
        raise ValueError("Android child")
    compare("Android", output, ["página: 16384\n", *steps])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for side in ("mac", "android", "remote"):
        parser.add_argument(side, type=Path, help="evidence-run directory")
    args = parser.parse_args()
    verify(args.mac, args.android, args.remote)
    print("R251-REF-DIFF: both transcripts match the script")
