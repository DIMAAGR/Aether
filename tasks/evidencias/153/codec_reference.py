"""Decode the fixed Vorbis inputs on Android without playback; compare PCM."""
import base64
import json
import re
import secrets
import sys

from extractor_reference import ROOT, add_slices, batch, expected, instrument, read_corpus, suite_store
from decoder_reference import compare_pcm, samples
from check_packets import PREFIX, SUFFIX, line_fields, ogg_packets, sha

PACKAGE = "dev.aether.probes.codec"
COMPONENT = "c2.android.vorbis.decoder"
SOURCE = ROOT / "tests/fixtures/media/codec"
HOST = suite_store.ROOT / "suites/aet-169/20261221-050715-34da677a0e"
LIMIT = 1024 * 1024
# Independent output lengths observed in the pinned FFmpeg run. The Android
# decoder follows the Ogg page granule; five FFmpeg outputs end 128 frames earlier.
FFMPEG_FRAMES = {"notes.ogg": 96000, "Effect_Tick.ogg": 4384, "KeypressDelete.ogg": 5063,
                 "KeypressInvalid.ogg": 8050, "KeypressReturn.ogg": 5063, "KeypressSpacebar.ogg": 5063,
                 "KeypressStandard.ogg": 5063}

# Two independent runs of the fixed API35 reference, with same-process flush.
SDK_PCM_DIGESTS = {
    "notes.ogg": "62a027dbada7fef5ee859e9b76abcab89a7e3d4b0c974bca790e28982c9e630b",
    "Effect_Tick.ogg": "e12b3431f1c7f741241dd975344c1fa460605895d977a74494acc6ca04b2fea8",
    "KeypressDelete.ogg": "fbe47b321c4a8b3d90e33c6d8bd83657986e102c348800e657904d69000520f3",
    "KeypressInvalid.ogg": "c4efb1acf69529e852d75759ff115cd1e527e7398a323fe1484c076b9cefb0ee",
    "KeypressReturn.ogg": "4d6dfa9132babc178564f931aed493e6e0c3821c7f75b99fb82277f027d283b9",
    "KeypressSpacebar.ogg": "a3e524078e864de590d65f16d37ad99e4cc26450a5be162f18757e6feb0ff454",
    "KeypressStandard.ogg": "e01161eab57407eeea573e2dc833636b2358a64efd872f02c8950a3d385c56bb",
}


def validate(output, corpus):
    lines = output.splitlines()
    if any(pattern.search(line.encode()) for line in lines for _, pattern in batch.FATAL):
        raise ValueError("fatal MediaCodec instrumentation output")
    prefix = "INSTRUMENTATION_RESULT: codec="
    start = [i for i, line in enumerate(lines) if line.startswith(prefix)]
    if (len(start) != 1 or lines[-1] != "INSTRUMENTATION_CODE: -1"
            or sum(line.startswith("INSTRUMENTATION_RESULT:") for line in lines) != 1
            or any(line.startswith(("INSTRUMENTATION_FAILED", "INSTRUMENTATION_ABORTED")) for line in lines)):
        raise ValueError("incomplete MediaCodec instrumentation")
    records = [lines[start[0]][len(prefix):], *lines[start[0] + 1:-1]]
    if len(records) != 2 * len(corpus) + 2 or records[-1] != f"done|{len(corpus)}":
        raise ValueError("missing decoder observations")
    identity = records[0].split("|")
    if (len(identity) != 5 or identity[:2] != ["identity", PACKAGE]
            or not all(re.fullmatch(r"[0-9]+", value) for value in identity[2:])
            or int(identity[2]) <= 0 or not 10000 <= int(identity[3]) < 20000 or identity[3] != identity[4]):
        raise ValueError("wrong decoder caller")
    results = {}
    for i, (name, data) in enumerate(corpus.items()):
        metadata, packets, _ = expected(name, data)
        rate, channels = int(metadata[2]), int(metadata[3])
        pages, _ = ogg_packets(data)
        frames = pages[-1]["granule"]
        timestamps = {packet[1] for packet in packets}
        first, second = (line.split("|") for line in records[1 + i*2:3 + i*2])
        for index, row in enumerate((first, second)):
            if (len(row) != 14 or row[:4] != ["codec", name, str(index), COMPONENT]
                    or row[4:10] != list(map(str, (rate, channels, 2, len(packets), frames, frames * channels * 2)))
                    or row[10] != SDK_PCM_DIGESTS[name] or row[13] != "eos"
                    or not all(re.fullmatch(r"[0-9]+", value) for value in row[11:13])
                    or int(row[11]) not in timestamps or int(row[12]) not in timestamps or int(row[12]) < int(row[11])
                    or not 0 < frames * channels * 2 <= LIMIT):
                raise ValueError(f"decoder metadata, trimming or EOS diverged: {name} pass {index}")
        if first[3:] != second[3:]:
            raise ValueError(f"decoder flush diverged: {name}")
        results[name] = dict(rate=rate, channels=channels, frames=frames, packets=len(packets),
                             bytes=frames * channels * 2, sha256=first[10], first_us=int(first[11]), last_us=int(first[12]))
    return results


def compare_one(path, run, adb, name, data, row):
    # The fixture is the only package read here. This reads exactly the own
    # output file produced above; no shared-storage access.
    output = run("pcm-" + name, *adb, "exec-out", "run-as", PACKAGE, "base64", "files/" + name + ".pcm")
    encoded = "".join(output.splitlines())
    if len(encoded) > (LIMIT + 2) // 3 * 4:
        raise ValueError("oversized own PCM")
    raw = base64.b64decode(encoded, validate=True)
    if len(raw) != row["bytes"] or sha(raw) != row["sha256"]:
        raise ValueError(f"own PCM digest or size differs: {name}")
    pcm = path / (name + ".pcm")
    pcm.write_bytes(raw)
    reference = HOST / name
    if ((reference / "bounded.bin").read_bytes() != PREFIX + data + SUFFIX
            or (reference / "ffmpeg.exit").read_text().strip() != "0"
            or (reference / "converter.exit").read_text().strip() != "0"):
        raise ValueError("source host evidence differs")
    ffmpeg = reference / "ffmpeg.pcm"
    native = reference / "native.pcm"
    decoded = line_fields((reference / "converter.stdout").read_text().splitlines(), "decoder_frames=")
    if sha(native.read_bytes()) != decoded["sha256"]:
        raise ValueError("native PCM digest differs")
    android_samples = samples(pcm)
    ffmpeg_samples = samples(ffmpeg)
    native_samples = samples(native)
    channels = row["channels"]
    ffmpeg_frames = FFMPEG_FRAMES[name]
    native_frames = int(decoded["decoder_frames"])
    if (len(ffmpeg_samples) != ffmpeg_frames * channels or len(native_samples) != native_frames * channels
            or not ffmpeg_frames <= row["frames"] <= native_frames):
        raise ValueError("source PCM extent differs")
    values = dict(row, ffmpeg_frames=ffmpeg_frames, native_frames=native_frames,
                  android_tail_vs_ffmpeg=row["frames"] - ffmpeg_frames,
                  native_tail_vs_android=native_frames - row["frames"])
    for label, comparison in (("ffmpeg", ffmpeg_samples), ("audioconverter", native_samples[:len(android_samples)])):
        maximum, rms, correlation = compare_pcm(android_samples, comparison, channels)
        values[label] = dict(compared_frames=len(comparison)//channels, max_delta=maximum, rms=rms, correlation=correlation)
    return values


def compare(path, run, adb, corpus, results):
    final, errors = {}, {}
    for name, data in corpus.items():
        try:
            values = compare_one(path, run, adb, name, data, results[name])
            final[name] = values
            print(name, json.dumps(values, allow_nan=False), flush=True)
            if any(values[label]["max_delta"] > 1 for label in ("ffmpeg", "audioconverter")):
                raise ValueError("common PCM interval exceeds observed one-LSB bound")
        except Exception as error:
            errors[name] = str(error)
            print(name, "comparison failed", type(error).__name__, flush=True)
    (path / "comparison.json").write_text(json.dumps(final, indent=2, allow_nan=False) + "\n")
    if errors:
        (path / "comparison-errors.json").write_text(json.dumps(errors, indent=2) + "\n")
        raise ValueError(f"{len(errors)} PCM comparisons failed")


def collect(path):
    corpus = read_corpus()
    def exercise(path, run, adb, component):
        report = run("probe", *adb, "shell", "am", "instrument", "-w", component)
        results = validate(report, corpus)
        compare(path, run, adb, corpus, results)
    (path.parent / ".keep").write_text("AET-153 · Android Vorbis decoder and flush reference\n")
    instrument(path, SOURCE, PACKAGE, "CodecProbe", lambda output: validate(output, corpus),
               lambda _run, tmp: add_slices(tmp, corpus), exercise=exercise)


if __name__ == "__main__":
    folder = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    case = batch.Case("codec", "AET-153", "Seven Ogg assets · MediaCodec PCM and flush", collect)
    sys.exit(batch.run([[case]], folder, workers=1))
