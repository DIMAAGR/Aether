"""Build the AET-153 media corpus offline. Never play audio or replace a prior generation."""
from array import array
from hashlib import sha256
import json
from math import sin, tau
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import wave

RATE = 48000
NOTES = (69, 72, 76, 81)
CODECS = {"wav": "pcm_s16le", "m4a": "aac", "mp3": "mp3", "flac": "flac",
          "ogg": "vorbis", "opus": "opus"}


def run(*args, capture=False):
    print("+", *args, flush=True)
    return subprocess.run(args, check=True, stdout=subprocess.PIPE if capture else None).stdout


def tones(path):
    samples = array("h")
    for note in NOTES:
        frequency = 440 * 2 ** ((note - 69) / 12)
        for i in range(RATE // 2):
            gain = min(i, RATE // 2 - 1 - i, 240) / 240
            value = round(4096 * gain * sin(tau * frequency * i / RATE))
            samples.extend((value, value // 2))
    if sys.byteorder != "little":
        samples.byteswap()
    with wave.open(str(path), "wb") as stream:
        stream.setparams((2, 2, RATE, 0, "NONE", "not compressed"))
        stream.writeframes(samples.tobytes())


def midi():
    # SMF format 0, one track, 96 ticks/quarter, 500000 microseconds/quarter.
    track = bytearray.fromhex("00 ff 51 03 07 a1 20")
    for note in NOTES:
        track.extend((0, 0x90, note, 64, 96, 0x80, note, 0))
    track.extend((0, 0xff, 0x2f, 0))
    return struct.pack(">4sIHHH4sI", b"MThd", 6, 0, 1, 96, b"MTrk", len(track)) + track


def encode(folder):
    wav = folder / "notes.wav"
    tones(wav)
    (folder / "notes.mid").write_bytes(midi())
    with tempfile.TemporaryDirectory(dir=folder) as temp:
        aac = Path(temp) / "encoded.m4a"
        run("afconvert", "-f", "m4af", "-d", "aac", "-b", "128000", wav, aac)
        for ext, codec, options in [
            ("m4a", "copy", []), ("mp3", "libmp3lame", ["-b:a", "128k"]),
            ("flac", "flac", []), ("ogg", "vorbis", ["-strict", "experimental"]),
            ("opus", "libopus", ["-b:a", "96k"]),
        ]:
            run("ffmpeg", "-nostdin", "-v", "error", "-i", aac if ext == "m4a" else wav,
                "-map_metadata", "-1", "-bitexact", "-c:a", codec, *options, folder / f"notes.{ext}")
    encoders = run("ffmpeg", "-hide_banner", "-encoders", capture=True)
    if b" libopencore_amrnb " in encoders:
        run("ffmpeg", "-nostdin", "-v", "error", "-i", wav, "-ar", "8000", "-ac", "1",
            "-c:a", "libopencore_amrnb", "-b:a", "12.2k", folder / "notes.amr")
    else:
        print("AMR-NB unavailable (libopencore_amrnb)")


def inspect(folder):
    codecs = CODECS.copy()
    if (folder / "notes.amr").exists():
        codecs["amr"] = "amr_nb"
    if (folder / "notes.mid").read_bytes() != midi():
        raise ValueError("incorrect MIDI track")
    for ext, codec in codecs.items():
        path = folder / f"notes.{ext}"
        info = run("ffprobe", "-v", "error", "-show_streams", "-of", "json", path, capture=True)
        stream, = json.loads(info)["streams"]
        rate, channels = (8000, 1) if ext == "amr" else (RATE, 2)
        if (stream["codec_name"], int(stream["sample_rate"]), stream["channels"]) != (codec, rate, channels):
            raise ValueError(f"unexpected stream in {path}")
        pcm = run("ffmpeg", "-nostdin", "-v", "error", "-xerror", "-i", path, "-f", "s16le",
                  "-ac", "1", "-", capture=True)
        if abs(len(pcm) - 4 * rate) > rate // 5:
            raise ValueError(f"unexpected duration of {path}")
        samples = array("h", pcm)
        if sys.byteorder != "little":
            samples.byteswap()
        for i, note in enumerate(NOTES):
            start = i * rate // 2 + rate // 8
            section = samples[start:start + rate // 4]
            crossings = sum(a < 0 <= b for a, b in zip(section, section[1:]))
            if abs(4 * crossings - 440 * 2 ** ((note - 69) / 12)) > 20:
                raise ValueError(f"unexpected pitch in {path} at {i / 2}s")
    paths = [folder / f"notes.{ext}" for ext in (*codecs, "mid")]
    return "".join(f"{sha256(p.read_bytes()).hexdigest()}  {p.name}\n" for p in sorted(paths))


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--verify":
        folder = Path(sys.argv[2]).resolve()
        if inspect(folder) != (folder / "SHA256SUMS").read_text():
            sys.exit("media digest mismatch")
        sys.exit(0)
    if len(sys.argv) != 2:
        sys.exit("generate.py [--verify] DIRECTORY")
    destination = Path(sys.argv[1]).resolve()
    destination.mkdir(mode=0o700)
    encode(destination)
    manifest = inspect(destination)
    print(manifest, end="")
    (destination / "SHA256SUMS").write_text(manifest)
