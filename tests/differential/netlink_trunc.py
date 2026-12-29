"""Check two sanitized app receipts offline. Does not launch or install an APK."""
import argparse
import hashlib
from pathlib import Path
import re
import sys

LIMIT = 2048
SIDES = ("android", "aether")
# RTM_NEWADDR contains at least nlmsghdr and ifaddrmsg. The fixture
# limits the reported length to INT_MAX and never reads ifaddrmsg.
MIN_DATAGRAM = 16 + 8


def oracle(n):
    return (f"local.size={n}\nlocal.from=0,{n},8,{n}\n"
            f"local.msg=0,32,{n},32,8,32,{n},32\n"
            f"local.prefix=1\nlocal.guards=1\nlocal.consume={n}\n"
            "local.advance=1\nlocal.end=done\n").encode("ascii")


def bounded(path):
    with path.open("rb") as file:
        data = file.read(LIMIT + 1)
    if len(data) > LIMIT:
        raise ValueError("oversized receipt")
    return data


def validate(body):
    size = re.match(rb"local.size=([1-9][0-9]{0,9})\n", body)
    n = int(size[1]) if size else 0
    if not MIN_DATAGRAM <= n <= 2**31 - 1 or body != oracle(n):
        raise ValueError("invalid truncation observations")


def record(side, apk, observations):
    """Accept ordered phase lines only, after the suite checked the full run."""
    if side not in SIDES:
        raise ValueError("unknown side")
    body = bounded(observations)
    validate(body)
    with apk.open("rb") as file:
        digest = hashlib.file_digest(file, "sha256").hexdigest()
    return f"side={side}\napk={digest}\n".encode("ascii") + body


def read(path, side):
    data = bounded(path)
    header = re.match(rb"side=(android|aether)\napk=([0-9a-f]{64})\n", data)
    if not header or header[1] != side.encode("ascii"):
        raise ValueError(f"{side}: receipt identity")
    validate(data[header.end():])
    return header[2]


def verify(reference, aether):
    # Compare two independently validated relationships, not network sizes.
    if read(reference, "android") != read(aether, "aether"):
        raise ValueError("different APK identities")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--record", choices=SIDES, help="use APK and sanitized phase instead")
    parser.add_argument("first", type=Path, help="Android receipt or APK")
    parser.add_argument("second", type=Path, help="Aether receipt or phase lines")
    args = parser.parse_args()
    if args.record:
        sys.stdout.buffer.write(record(args.record, args.first, args.second))
    else:
        verify(args.first, args.second)
        print("netlink: both sides satisfy the truncation contract")
