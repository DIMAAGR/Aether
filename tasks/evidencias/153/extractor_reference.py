"""Compare the seven pinned Ogg inputs with the Android SDK MediaExtractor."""
from bisect import bisect_left
import json
from pathlib import Path
import secrets
import sys
import zipfile

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tasks/evidencias/169"))
sys.path.insert(0, str(ROOT / "tests/fixtures/media"))
from probe_apk import batch, instrument, suite_store
from check_packets import PREFIX, SUFFIX, ogg_packets, sha, sources, verify_bytes

SOURCE = ROOT / "tests/fixtures/media/extractor"
PACKAGE = "dev.aether.probes.extractor"
INPUTS = ROOT / "target/media-153-02"
HOST = ROOT / "target/aet153-DVxpKJ/packet-extraction/final-controls-v2"


def expected(name, data):
    pages, packets = ogg_packets(data)
    headers = [packet for packet, _ in packets[:3]]
    if [header[:7] for header in headers] != [bytes([i]) + b"vorbis" for i in (1, 3, 5)]:
        raise ValueError("unexpected Vorbis headers")
    rate = int.from_bytes(headers[0][12:16], "little")
    channels = headers[0][11]
    audio = packets[3:]
    independent = json.loads((HOST / name / "ffprobe.stdout").read_text())
    stream, = independent["streams"]
    if (stream["codec_name"], int(stream["sample_rate"]), stream["channels"], int(stream["duration_ts"])) != (
            "vorbis", rate, channels, pages[-1]["granule"]):
        raise ValueError("host reference metadata diverged")
    durations = []
    for packet, (raw, _) in zip(independent["packets"], audio, strict=True):
        if packet["data_hash"] != "SHA256:" + sha(raw) or int(packet["size"]) != len(raw):
            raise ValueError("host packet evidence diverged")
        durations.append(int(packet["duration"]))
    # Source-derived r1: the first two packets have the same time. Thereafter
    # the effective overlapped block advances the previous packet position.
    frames = [0]
    cursor = 0
    for duration in durations[1:]:
        frames.append(cursor)
        cursor += duration
    page_first = {page["completed"][0] - 3: page for page in pages
                  if page["completed"] and page["completed"][0] >= 3}
    packets_expected = [(len(raw), frames[index] * 1_000_000 // rate,
                         page_first[index]["delta"] if index in page_first else -1, sha(raw))
                        for index, (raw, _) in enumerate(audio)]
    duration_us = pages[-1]["granule"] * 1_000_000 // rate
    metadata = (str(len(data)), "audio/vorbis", str(rate), str(channels), str(duration_us),
                str(len(headers[0])), sha(headers[0]), str(len(headers[2])), sha(headers[2]))
    ordered = list(page_first.items())
    ends = [page["granule"] * 1_000_000 // rate for _, page in ordered]
    seeks = []
    for requested in (0, duration_us // 2, duration_us - 1):
        index, page = ordered[min(bisect_left(ends, requested), len(ordered) - 1)]
        raw = audio[index][0]
        time = (page["granule"] - page["delta"]) * 1_000_000 // rate
        seeks.append((requested, len(raw), time, page["delta"], sha(raw)))
    return metadata, packets_expected, seeks


def validate(output, corpus):
    lines = output.splitlines()
    if any(pattern.search(line.encode()) for line in lines for _, pattern in batch.FATAL):
        raise ValueError("fatal instrumentation output")
    start = [i for i, line in enumerate(lines) if line.startswith("INSTRUMENTATION_RESULT: extractor=")]
    if len(start) != 1 or lines[-1] != "INSTRUMENTATION_CODE: -1":
        raise ValueError("incomplete MediaExtractor instrumentation")
    lines = [lines[start[0]].split("=", 1)[1], *lines[start[0] + 1:-1]]
    records = iter(lines)
    for name, data in corpus.items():
        metadata, packets, seeks = expected(name, data)
        if tuple(next(records).split("|")) != ("file", name, *metadata):
            raise ValueError(f"track metadata diverged: {name}")
        for index, (size, time, samples, digest) in enumerate(packets):
            kind, file, i, length, stamp, flags, valid, actual = next(records).split("|")
            if (kind, file, int(i), int(length), int(stamp), int(valid), actual) != (
                    "packet", name, index, size, time, samples, digest) or int(flags) not in (0, 1):
                raise ValueError(f"packet/timestamp diverged: {name} index={index}")
        if next(records) != f"eof|{name}|-1|-1|-1|-1":
            raise ValueError(f"EOF diverged: {name}")
        for requested, size, time, samples, digest in seeks:
            kind, file, request, length, stamp, flags, valid, actual = next(records).split("|")
            if (kind, file, int(request), int(length), int(stamp), int(valid), actual) != (
                    "seek", name, requested, size, time, samples, digest) or int(flags) not in (0, 1):
                raise ValueError(f"seek diverged: {name} requested={requested}")
        if next(records) != f"short|{name}|0|-1|-1" or next(records) != f"noMagic|{name}|IOException":
            raise ValueError(f"truncated source exposed a track or incomplete magic opened: {name}")
        print(f"{name}: {len(packets)} packets, CSD, EOF and three seeks matched", flush=True)
    if list(records) != [f"done|{len(corpus)}"]:
        raise ValueError("unexpected trailing extractor observations")


def read_corpus():
    corpus = {}
    for name, (source, digest) in sources(INPUTS).items():
        data = source.read_bytes()
        verify_bytes(data, digest)
        corpus[name] = data
    return corpus


def add_slices(tmp, corpus):
    # Stored entries allow the SDK to obtain the actual APK descriptor
    # and a nonzero asset offset instead of unpacking to a separate file.
    with zipfile.ZipFile(tmp / "base.apk", "a", compression=zipfile.ZIP_STORED) as archive:
        for name, data in corpus.items():
            entry = zipfile.ZipInfo(f"assets/{name}.slice")
            archive.writestr(entry, PREFIX + data + SUFFIX)


def collect(path):
    corpus = read_corpus()
    instrument(path, SOURCE, PACKAGE, "ExtractorProbe", lambda output: validate(output, corpus),
               lambda _run, tmp: add_slices(tmp, corpus))


if __name__ == "__main__":
    folder = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    case = batch.Case("extractor", "AET-153", "Sete Ogg · MediaExtractor por FD", collect)
    sys.exit(batch.run([[case]], folder, workers=1))
