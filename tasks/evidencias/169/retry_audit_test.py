import unittest
from retry_audit import entropy_mixer, WRITE_DENIED, EACCES


def row(message, pid=42):
    return f"12-21 10:00:00.000 {pid} 1 E EntropyMixer: {message}"


class EntropyMixerTest(unittest.TestCase):
    def test_boot_and_shutdown_update_without_read_error(self):
        good = [row(WRITE_DENIED), row(EACCES), row("Created seed file"), row("Updated seed file")]
        self.assertEqual(entropy_mixer("\n".join(good), 42),
                         dict(write_denied=True, read_errors=0, seed_updates=2))
        for wrong in (good[1:], good[:-1], [*good, row("Error reading /dev/urandom; seed file won't be properly updated")],
                      [*good, row("Error writing /data/system/entropy.dat")], [*good, row("Updated seed file", 43)],
                      [*good, "broken EntropyMixer: Updated seed file"]):
            with self.assertRaises(ValueError):
                entropy_mixer("\n".join(wrong), 42)


if __name__ == "__main__":
    unittest.main()
