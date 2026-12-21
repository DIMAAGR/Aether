"""Synthetic G10.2 collector controls. No runtime or display."""
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import capture_g10 as g

PREVIEW = ("script steps=10 drawable=1080x2400\n" + " tap x=1\n" * 4
           + "script step=6 expect=7+8 frame=18\nscript step=8 match=d547d649bdf0d2c2 frame=25\n"
           + "script complete steps=10 at_ms=3000\n")


class Calculator(unittest.TestCase):
    def test_audio_sync_then_oneway(self):
        token = "00000000ffffffff545359531b000000" + g.AUDIO.encode("utf-16le").hex() + "0000"
        route = f"dir=request sender={g.PACKAGE} target=system_server interface={g.AUDIO}"
        first = f"binder-capture id=1 {route} code=182 objects=- hex={token}"
        reply = "binder-capture id=1 dir=reply status=0 objects=- hex=0000000000000000"
        effect = f"binder-capture id=2 {route} code=51 objects=- hex={token}00000000feffffff"
        totals = {(g.PACKAGE, "system_server", g.AUDIO, code, direction): 1
                  for code, direction in (("51", "1"), ("182", "0"))}
        g.check_audio([first, reply, effect], totals)
        for events in ([first, effect], [first, reply, effect, reply], [first, reply, effect, effect],
                       [first, reply, effect[:-2]], [first, reply, effect.replace("feffffff", "01000000")],
                       [first, reply, effect.replace(g.PACKAGE, "other")],
                       [first, reply.replace("hex=0", "hex=1"), effect],
                       [first, reply, effect, reply.replace("id=1", "id=2")]):
            with self.assertRaises(ValueError):
                g.check_audio(events, totals)
        with self.assertRaises(ValueError):
            g.check_audio([first, reply, effect], {})

    def test_only_the_named_session_is_collected(self):
        real = subprocess.run
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            own, other = [root / ("activity-" + key * 32) for key in "ab"]

            def launch(command, **kwargs):
                if command[0] != "instrument":
                    return real(command, **kwargs)
                self.assertIn("systemserver", command)
                for folder in (own, other):
                    folder.mkdir()
                    (folder / "activation.jsonl").write_text('{"event":"session.core.collected"}\n')
                (own / "regime.json").write_text('{"regime":"systemserver"}')
                (own / "preview.stdout").write_text(PREVIEW)
                (own / "authority.stderr").write_text(
                    "binder-count sender=org.fossify.math target=system_server "
                    "interface=android.media.IAudioService code=182 oneway=0 n=1\n"
                    "binder-count-end keys=1 absent=0\n")
                kwargs["stdout"].write(f"evidência {own}\n".encode())
                return subprocess.CompletedProcess(command, 0)

            with (patch.object(g, "WORKSPACE", root), patch.object(g.suite_store, "ROOT", root),
                  patch.object(g.measure, "idle", return_value=100), patch.object(subprocess, "run", launch)):
                self.assertEqual(g.main("instrument", "auto", "discover"), 0)
                folder, = g.suite_store.runs(root)
                self.assertTrue((folder / "discover-00" / own.name).is_dir())
                self.assertFalse((folder / ".keep").exists())
                self.assertTrue(other.is_dir())
                self.assertIn("areNavigationRepeatSoundEffectsEnabled", (folder / "binder-count.tsv").read_text())
