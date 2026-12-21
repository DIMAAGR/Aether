"""Offline bounded-FD Vorbis packet controls for AET-153.

This corpus has one logical Ogg stream per input. Preserve the native reader's
comments, frame origins and packet-table differences as measured observations.
The r1 timestamps are source-derived expectations, pending an Android run.
"""
from pathlib import Path
import hashlib
import json
import os
import stat
import struct
import subprocess
import sys


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PREFIX = b"P" * 31
SUFFIX = b"S" * 47
# Observed on macOS 27 for these exact files. Do not assume the AudioFile
# packet table represents the Android page sample count or trimming rule.
TABLE_DELTA = {
    "notes.ogg": 0,
    "Effect_Tick.ogg": -416,
    "KeypressDelete.ogg": -1017,
    "KeypressInvalid.ogg": 0,
    "KeypressReturn.ogg": -761,
    "KeypressSpacebar.ogg": -249,
    "KeypressStandard.ogg": -1017,
}
COMMENT_CHANGES = {"notes.ogg": (45, 22), "KeypressInvalid.ogg": (114, 61)}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def verify_bytes(data, digest):
    if sha(data) != digest:
        raise ValueError("unreviewed input digest")


def sources(folder):
    own_pins = dict((name, digest) for digest, name in
                    (line.split() for line in (HERE / "SHA256SUMS").read_text().splitlines()))
    inputs = {"notes.ogg": (folder / "notes.ogg", own_pins["notes.ogg"])}
    store = Path(os.environ.get("AETHER_STORE", ROOT / "target/store"))
    for row in (ROOT / "tests/differential/soundpool-assets.lock").read_text().splitlines():
        digest, size, guest = row.split()
        name = Path(guest).name
        if guest != "/product/media/audio/ui/" + name or name in inputs:
            raise ValueError(f"unexpected UI asset: {guest}")
        source = store / "sha256" / digest[:2] / digest
        metadata = source.lstat()
        if (not stat.S_ISREG(metadata.st_mode) or stat.S_IMODE(metadata.st_mode) != 0o444
                or metadata.st_size != int(size)):
            raise ValueError(f"unreviewed CAS object: {digest}")
        inputs[name] = (source, digest)
    if inputs.keys() != TABLE_DELTA.keys():
        raise ValueError("unexpected Ogg corpus")
    return inputs


def crc32_ogg(data):
    crc = 0
    for byte in data:
        crc ^= byte << 24
        for _ in range(8):
            crc = ((crc << 1) ^ (0x04c11db7 if crc & 0x80000000 else 0)) & 0xffffffff
    return crc


def ogg_packets(data):
    pages = []
    packets = []
    partial = bytearray()
    offset = 0
    serial = None
    previous_granule = 0
    while offset < len(data):
        if offset + 27 > len(data) or data[offset:offset + 5] != b"OggS\0":
            raise ValueError("Ogg header")
        flags, granule, serial_no, sequence, crc, nsegments = struct.unpack_from(
            "<BqIIIB", data, offset + 5)
        if serial is None:
            serial = serial_no
            if not flags & 2:
                raise ValueError("missing BOS")
        if serial_no != serial or sequence != len(pages) or bool(flags & 1) != bool(partial):
            raise ValueError("unexpected Ogg sequence or continuation")
        start = offset + 27
        payload = start + nsegments
        lengths = data[start:payload]
        end = payload + sum(lengths)
        if len(lengths) != nsegments or end > len(data):
            raise ValueError("truncated Ogg page")
        raw = data[offset:end]
        if crc32_ogg(raw[:22] + bytes(4) + raw[26:]) != crc:
            raise ValueError("Ogg CRC")
        completed = []
        for length in lengths:
            partial.extend(data[payload:payload + length])
            payload += length
            if length < 255:
                completed.append(len(packets))
                packets.append((bytes(partial), sequence))
                partial.clear()
        delta = max(0, granule - previous_granule) if granule >= 0 else None
        pages.append({"seq": sequence, "flags": flags, "granule": granule,
                      "delta": delta, "completed": completed})
        if granule >= 0:
            previous_granule = granule
        offset = end
    if not pages or partial or not pages[-1]["flags"] & 4:
        raise ValueError("incomplete Ogg stream or missing EOS")
    return pages, packets


def cookie_headers(data):
    if not data or data[0] != 2:
        raise ValueError("expected three Xiph-laced headers")
    position = 1
    lengths = []
    for _ in range(2):
        length = 0
        while True:
            if position >= len(data):
                raise ValueError("truncated Xiph lacing")
            byte = data[position]
            position += 1
            length += byte
            if byte != 255:
                break
        lengths.append(length)
    a, b = lengths
    if position + a + b >= len(data):
        raise ValueError("truncated Xiph headers")
    return [data[position:position + a], data[position + a:position + a + b],
            data[position + a + b:]]


def fields(line):
    return dict(word.split("=", 1) for word in line.split() if "=" in word)


def record(folder, name, command):
    (folder / (name + ".argv.json")).write_text(json.dumps([str(a) for a in command]) + "\n")
    try:
        child = subprocess.run(command, capture_output=True, timeout=20)
    except subprocess.TimeoutExpired as error:
        (folder / (name + ".stdout")).write_bytes(error.stdout or b"")
        (folder / (name + ".stderr")).write_bytes(error.stderr or b"")
        (folder / (name + ".exit")).write_text("timeout\n")
        raise
    (folder / (name + ".stdout")).write_bytes(child.stdout)
    (folder / (name + ".stderr")).write_bytes(child.stderr)
    (folder / (name + ".exit")).write_text(f"{child.returncode}\n")
    return child


def probe(binary, folder, name, path, offset, length):
    before = path.read_bytes() if path.is_file() and not path.is_symlink() else None
    result = record(folder, name, [binary, path, str(offset), str(length), "0"])
    print(f"{name} exit={result.returncode}", flush=True)
    if before is not None:
        assert path.read_bytes() == before
    return result.returncode, result.stdout.decode().splitlines()


def line_fields(lines, prefix):
    return fields(next(line for line in lines if line.startswith(prefix)))


def compare(binary, folder, name, data):
    pages, packets = ogg_packets(data)
    headers = [packet for packet, _ in packets[:3]]
    assert [header[:7] for header in headers] == [bytes([i]) + b"vorbis" for i in (1, 3, 5)]
    rate = int.from_bytes(headers[0][12:16], "little")
    channels = headers[0][11]
    audio_packets = packets[3:]
    original = folder / name
    original.write_bytes(data)
    original.chmod(0o444)
    wrapped = folder / (name + ".slice.bin")
    wrapped.write_bytes(PREFIX + data + SUFFIX)
    wrapped.chmod(0o444)
    code, lines = probe(binary, folder, "native", wrapped, len(PREFIX), len(data))
    assert code == 0
    format = line_fields(lines, "data_format_status=")
    assert (format["data_format_status"], format["format"], int(format["rate"]),
            int(format["channels"])) == ("0", "vorb", rate, channels)
    cookie_field = line_fields(lines, "cookie_status=")
    assert cookie_field["cookie_status"] == "0"
    cookie = bytes.fromhex(cookie_field["hex"])
    extracted = cookie_headers(cookie)
    # Headers 1 and 5 are Android CSD-0 and CSD-1. A comment can be normalized.
    assert extracted[0] == headers[0] and extracted[2] == headers[2]
    if name in COMMENT_CHANGES:
        assert extracted[1] != headers[1]
        assert (len(headers[1]), len(extracted[1])) == COMMENT_CHANGES[name]
    else:
        assert extracted[1] == headers[1]
    print(f"{name} CSD-0={sha(headers[0])} CSD-1={sha(headers[2])} "
          f"comment_bytes={len(headers[1])}/{len(extracted[1])}", flush=True)
    native = [fields(line) for line in lines if line.startswith("packet ")]
    assert len(native) == len(audio_packets)
    for i, (actual, (raw, _)) in enumerate(zip(native, audio_packets, strict=True)):
        assert (int(actual["index"]), int(actual["packet_bytes"]), actual["sha256"]) == (
            i, len(raw), sha(raw))
    ffprobe = record(folder, "ffprobe", [
        "ffprobe", "-v", "error", "-show_packets", "-show_data_hash", "sha256",
        "-show_entries", "packet=pts,duration,size,data_hash:stream=codec_name,sample_rate,channels,time_base,duration_ts",
        "-of", "json", original,
    ])
    assert ffprobe.returncode == 0
    independent = json.loads(ffprobe.stdout)
    stream, = independent["streams"]
    assert (stream["codec_name"], int(stream["sample_rate"]), stream["channels"]) == (
        "vorbis", rate, channels)
    for actual, (raw, _) in zip(independent["packets"], audio_packets, strict=True):
        assert actual["data_hash"] == "SHA256:" + sha(raw) and int(actual["size"]) == len(raw)
    frames = [int(packet["frames"]) for packet in native]
    positions = [int(packet["frame"]) for packet in native]
    assert all(packet["packet_to_frame_status"] == "0" for packet in native)
    position = 0
    for frame, start in zip(frames, positions):
        assert position == start
        position += frame
    table = line_fields(lines, "packet_table_status=")
    assert table["packet_table_status"] == "0"
    valid, priming, remainder = (int(table[key]) for key in ("valid", "priming", "remainder"))
    assert valid == pages[-1]["granule"] == int(stream["duration_ts"])
    delta = sum(frames) - priming - remainder - valid
    print(f"{name} packets={len(native)} granule={valid} frames={sum(frames)} "
          f"priming={priming} remainder={remainder} accounting_delta={delta}", flush=True)
    assert delta == TABLE_DELTA[name]
    middle = line_fields(lines, "frame_to_packet_status=")
    assert middle["frame_to_packet_status"] == "0"
    index = int(middle["packet"])
    assert 0 <= index < len(positions)
    assert int(middle["frame"]) == positions[index] + int(middle["in_packet"])

    # This corpus has no continuation pages, and every first data page starts
    # with an audio packet. This is needed for the following r1 calculation.
    first_page = pages[audio_packets[0][1]]
    assert not any(page["flags"] & 1 for page in pages)
    assert first_page["completed"][0] == 3
    cursor = first_page["granule"] - first_page["delta"]
    assert cursor == 0
    durations = [int(packet["duration"]) for packet in independent["packets"]]
    estimated_r1 = [cursor]
    for duration in durations[1:]:
        estimated_r1.append(cursor)
        cursor += duration
    # r1 repeats the first timestamp for the second packet. In these seven
    # inputs native packet positions thereafter include the first packet's
    # 128 frames. Preserve the difference; do not generalize this origin.
    normalized = [positions[0]] + [pos - frames[0] for pos in positions[1:]]
    assert frames[0] == 128 and normalized == estimated_r1
    raw_differences = sum(a != b for a, b in zip(positions, estimated_r1))
    valid_samples = [(page["seq"], page["delta"], page["completed"][0] - 3)
                     for page in pages if page["completed"] and page["completed"][0] >= 3]
    print(f"{name} raw_timestamp_differences={raw_differences} normalized=0 "
          f"r1_estimated_last_us={estimated_r1[-1] * 1_000_000 // rate} "
          f"page_valid_samples={valid_samples}", flush=True)
    assert line_fields(lines, "seek_last ")["sha256"] == native[-1]["sha256"]
    assert line_fields(lines, "seek_first ")["sha256"] == native[0]["sha256"]
    assert line_fields(lines, "eof_status=")["packets"] == "0"
    bounds = line_fields(lines, "bounded_calls=")
    assert int(bounds["max_end"]) <= len(data) and int(bounds["invalid"]) == 0
    assert "audio_close_status=0" in lines and "fd_close_status=0" in lines
    return len(native)


def reject(function, label):
    try:
        function()
    except ValueError:
        print(f"{label} rejected", flush=True)
    else:
        raise AssertionError(label)


def controls(binary, folder, notes, digest):
    wrapped = folder / "notes.slice.bin"
    wrapped.write_bytes(PREFIX + notes + SUFFIX)
    corrupt = folder / "header-corrupt.slice.bin"
    damaged = b"X" + notes[1:]
    corrupt.write_bytes(PREFIX + damaged + SUFFIX)
    link = folder / "symlink.slice.bin"
    link.symlink_to(wrapped.name)
    for label, path, offset, length in [
        ("outside", wrapped, wrapped.stat().st_size + 1, len(notes)),
        ("length", wrapped, len(PREFIX), wrapped.stat().st_size),
        ("empty", wrapped, len(PREFIX), 0),
        ("truncated4", wrapped, len(PREFIX), 4),
        ("bad_header", corrupt, len(PREFIX), len(notes)),
        ("symlink", link, len(PREFIX), len(notes)),
    ]:
        code, _ = probe(binary, folder, label, path, offset, length)
        assert code == 1
    # The host API accepted the tail clipped by one byte on this SDK, but one
    # packet was lost. Its clean EOF alone cannot certify an integral stream.
    code, lines = probe(binary, folder, "truncated_tail", wrapped, len(PREFIX), len(notes) - 1)
    assert code == 0
    assert line_fields(lines, "packet_count_status=")["count"] == "94"
    assert line_fields(lines, "packet_table_status=")["valid"] == "95232"
    reject(lambda: ogg_packets(notes[:-1]), "truncated tail lacing")
    reject(lambda: verify_bytes(notes[:-1], digest), "truncated tail digest")
    reject(lambda: ogg_packets(damaged), "bad Ogg header")
    reject(lambda: ogg_packets(notes[:-1] + bytes([notes[-1] ^ 1])), "altered Ogg CRC")


def main(binary, input_folder, results):
    results.mkdir(mode=0o700)
    inputs = sources(input_folder)
    verified = {}
    for name, (path, digest) in inputs.items():
        data = path.read_bytes()
        verify_bytes(data, digest)
        verified[name] = data
    counts = []
    for name, data in verified.items():
        print(f"{name} source_sha256={sha(data)}", flush=True)
        folder = results / name
        folder.mkdir()
        counts.append(compare(binary, folder, name, data))
    negative = results / "controls"
    negative.mkdir()
    controls(binary, negative, verified["notes.ogg"], inputs["notes.ogg"][1])
    print(f"{len(counts)} files, {sum(counts)} packets matched", flush=True)


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit("check_packets.py PROBE M4_DIRECTORY NEW_RESULTS_DIRECTORY")
    main(*(Path(arg).resolve() for arg in sys.argv[1:]))
