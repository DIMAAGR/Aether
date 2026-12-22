"""Rebuilds the v2 block of a signed APK, for cases the signing tool never writes."""
import struct
import subprocess

MAGIC = b"APK Sig Block 42"
V2 = 0x7109871A


def packed(data):
    return struct.pack("<I", len(data)) + data


def items(data):
    out = []
    while data:
        size = struct.unpack("<I", data[:4])[0]
        out.append(data[4:4 + size])
        data = data[4 + size:]
    return out


class Block:
    """A single signer. The digests cover no byte of the block itself."""

    def __init__(self, apk, key, temp):
        self.key, self.temp = key, temp
        end = apk.rindex(MAGIC) + 16
        size = struct.unpack("<Q", apk[end - 24:end - 16])[0]
        self.start = end - size - 8
        self.head, self.tail = apk[:self.start], apk[end:]
        pairs, at = apk[self.start + 8:end - 24], 0
        while True:
            length, kind = struct.unpack("<QI", pairs[at:at + 12])
            if kind == V2:
                break
            at += 8 + length
        signer, = items(items(pairs[at + 12:at + 8 + length])[0])
        self.data, signatures, self.public = items(signer)
        self.algorithm = items(signatures)[0][:4]

    def sign(self, data):
        digest = {0x0201: "-sha256", 0x0202: "-sha512"}[struct.unpack("<I", self.algorithm)[0]]
        path = self.temp / "signed-data"
        path.write_bytes(data)
        return subprocess.run(["openssl", "dgst", digest, "-sign", self.key, path],
                              check=True, capture_output=True, timeout=30).stdout

    def signer(self, data=None):
        data = self.data if data is None else data
        signature = packed(self.algorithm + packed(self.sign(data)))
        return packed(data) + packed(signature) + packed(self.public)

    def certificates(self, *certificates):
        """The signed data with other certificates in it."""
        digests, _, *rest = items(self.data[:])
        return packed(digests) + packed(b"".join(map(packed, certificates))) + b"".join(map(packed, rest))

    def apk(self, value, first=0, pair=0):
        """The file with this v2 value. `first` and `pair` falsify two lengths."""
        pairs = struct.pack("<QI", len(value) + 4 + pair, V2) + value
        size = len(pairs) + 24
        block = struct.pack("<Q", size + first) + pairs + struct.pack("<Q", size) + MAGIC
        end = self.tail.rindex(b"PK\x05\x06")
        directory = struct.pack("<I", self.start + len(block))
        return self.head + block + self.tail[:end + 16] + directory + self.tail[end + 20:]


def variants(apk, key, temp):
    """Label, bytes, and whether the file must be accepted."""
    block = Block(apk, key, temp)
    certificate, = items(items(block.data)[1])
    signer = packed(packed(block.signer()))
    yield "resigned", block.apk(signer), True
    broken = {
        "der-garbage": [b"\xff" * len(certificate)],
        "der-length": [certificate[:2] + b"\xff\xff" + certificate[4:]],
        "der-truncated": [certificate[:len(certificate) // 2]],
        "der-empty": [b""],
        "no-certificate": [],
    }
    for label, certificates in broken.items():
        yield label, block.apk(packed(packed(block.signer(block.certificates(*certificates))))), False
    yield "no-signer", block.apk(packed(b"")), False
    yield "signer-length", block.apk(packed(struct.pack("<I", 1 << 30) + signer[8:])), False
    yield "negative-length", block.apk(packed(struct.pack("<i", -1) + signer[8:])), False
    yield "signer-cut", block.apk(signer[:len(signer) // 2]), False
    yield "block-sizes", block.apk(signer, first=8), False
    yield "pair-length", block.apk(signer, pair=1 << 40), False
