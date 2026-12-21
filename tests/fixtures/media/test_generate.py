"""Local format controls only. No Android process or audio device."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from generate import encode, inspect, midi


class Media(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        encode(self.folder)

    def test_reference_and_corruption(self):
        digest = inspect(self.folder)
        expected = Path(__file__).with_name("SHA256SUMS").read_text()
        self.assertEqual("".join(line for line in digest.splitlines(True)
                                 if not line.endswith("  notes.amr\n")), expected)
        track = self.folder / "notes.mid"
        track.write_bytes(midi()[:-1])
        with self.assertRaisesRegex(ValueError, "MIDI"):
            inspect(self.folder)
        track.write_bytes(midi())
        wav = self.folder / "notes.wav"
        original = wav.read_bytes()
        wav.write_bytes((self.folder / "notes.flac").read_bytes())
        with self.assertRaisesRegex(ValueError, "stream"):
            inspect(self.folder)
        wav.write_bytes(original[:44] + bytes(len(original) - 44))
        with self.assertRaisesRegex(ValueError, "pitch"):
            inspect(self.folder)


if __name__ == "__main__":
    unittest.main()
