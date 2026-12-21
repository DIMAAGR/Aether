"""Compare AudioConverter's packet decoder with FFmpeg without sound output."""
from array import array
import math
from pathlib import Path
import secrets
import sys

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/support"))
sys.path.insert(0, str(ROOT / "tests/fixtures/media"))
from batch import Case, run
import suite_store
from check_packets import PREFIX, SUFFIX, line_fields, ogg_packets, record, sha, sources, verify_bytes, fields

INPUTS = ROOT / "target/media-153-02"


def samples(path):
    output = array("h")
    output.frombytes(path.read_bytes())
    if sys.byteorder != "little":
        output.byteswap()
    return output


def compare_pcm(native, reference, channels):
    if len(native) % channels or len(reference) % channels or not reference:
        raise ValueError("partial or empty PCM frame")
    if len(native) < len(reference):
        raise ValueError("decoder ended before independent PCM")
    overlap = native[:len(reference)]
    diff = [x - y for x, y in zip(overlap, reference, strict=True)]
    energy = sum(x * x for x in overlap) * sum(y * y for y in reference)
    if not energy:
        raise ValueError("empty PCM energy")
    return (max(map(abs, diff)), math.sqrt(sum(x * x for x in diff) / len(diff)),
            sum(x * y for x, y in zip(overlap, reference, strict=True)) / math.sqrt(energy))


def collect(path, binary, name, source, digest):
    path.mkdir(mode=0o700)
    data = source.read_bytes()
    verify_bytes(data, digest)
    _, packets = ogg_packets(data)
    header = packets[0][0]
    channels = header[11]
    rate = int.from_bytes(header[12:16], "little")
    original = path / name
    wrapped = path / "bounded.bin"
    original.write_bytes(data)
    wrapped.write_bytes(PREFIX + data + SUFFIX)
    original.chmod(0o444)
    wrapped.chmod(0o444)
    native = path / "native.pcm"
    child = record(path, "converter", [binary, wrapped, str(len(PREFIX)), str(len(data)), "0", native])
    if child.returncode:
        raise ValueError(f"AudioConverter exit {child.returncode}")
    if wrapped.read_bytes() != PREFIX + data + SUFFIX:
        raise ValueError("bounded input changed")
    lines = child.stdout.decode().splitlines()
    packet_rows = [fields(line) for line in lines if line.startswith("packet ")]
    decoded = line_fields(lines, "decoder_frames=")
    restarted = line_fields(lines, "decoder_reset_frames=")
    if (int(decoded["packets"]) != len(packets) - 3 or decoded["packets"] != restarted["packets"]
            or decoded["decoder_frames"] != restarted["decoder_reset_frames"]
            or decoded["sha256"] != restarted["sha256"] or sha(native.read_bytes()) != decoded["sha256"]):
        raise ValueError("decoder packet consumption or reset diverged")
    predicted = sum(int(row["frames"]) for row in packet_rows[1:])
    total = int(decoded["decoder_frames"])
    if native.stat().st_size != total * channels * 2:
        raise ValueError("decoded PCM length diverged from the reported count")
    bounds = line_fields(lines, "bounded_calls=")
    if int(bounds["max_end"]) > len(data) or int(bounds["invalid"]) or "decoder_dispose_status=0" not in lines:
        raise ValueError("decoder lifetime or source bounds diverged")
    ffmpeg = path / "ffmpeg.pcm"
    independent = record(path, "ffmpeg", ["ffmpeg", "-v", "error", "-n", "-i", original,
                         "-map", "0:a:0", "-f", "s16le", "-c:a", "pcm_s16le", ffmpeg])
    if independent.returncode:
        raise ValueError("independent decode failed")
    native_samples, reference = samples(native), samples(ffmpeg)
    max_delta, rms, correlation = compare_pcm(native_samples, reference, channels)
    print(f"{name} rate={rate} channels={channels} packets={len(packet_rows)} "
          f"native_frames={total} predicted_frames={predicted} independent_frames={len(reference)//channels} "
          f"trailing={total-len(reference)//channels} aligned_max_delta={max_delta} "
          f"rms={rms:.6f} correlation={correlation:.9f}", flush=True)
    if total != predicted:
        raise ValueError("decoded frames diverged from overlapped packet accounting")
    if max_delta > 1:
        raise ValueError("aligned PCM exceeds one signed-16-bit quantization step")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("decoder_reference.py <packet_probe executable>")
    binary = Path(sys.argv[1]).resolve(strict=True)
    folder = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    cases = [[Case(name, "AET-153", name + " · packet decoder",
                   lambda path, n=name, s=source, d=digest: collect(path, binary, n, s, d))]
             for name, (source, digest) in sources(INPUTS).items()]
    sys.exit(run(cases, folder, workers=1))
