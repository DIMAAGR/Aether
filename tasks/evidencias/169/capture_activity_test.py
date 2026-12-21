"""Offline checks for the post-draw Activity reference collector."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from capture_activity import launches, menu_presented, picker_image, picker_script, return_image, run_session


def pair(index):
    return (
        f"binder-capture id={index} dir=request sender=org.fossify.math target=system_server "
        f"interface=android.app.IActivityTaskManager code=1 objects=84,348 hex={index:02x}" + "00" * 371,
        f"binder-capture id={index} dir=reply status=0 objects=- hex=0000000000000000",
    )


class ActivityReference(unittest.TestCase):
    def test_session_records_binary_identity_and_original_exit(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp)
            session = folder / "session"
            session.mkdir()
            (session / "authority.stderr").touch()
            script = folder / "script"
            script.write_text("close\n")
            for code in (0, 7):
                path = folder / str(code)
                path.mkdir()
                command = [Path(sys.executable), "-c", f"print('test'); raise SystemExit({code})"]
                with patch("capture_activity.batch.sessions", return_value=[path, session]):
                    if code:
                        with self.assertRaises(subprocess.CalledProcessError) as failure:
                            run_session(path, command, {"AETHER_APP_SCRIPT": str(script)})
                        self.assertEqual(failure.exception.returncode, code)
                    else:
                        self.assertEqual(run_session(path, command, {"AETHER_APP_SCRIPT": str(script)}),
                                         [path, session])
                self.assertGreater(int((path / "cli.pid").read_text()), 0)
                self.assertEqual(int((path / "exit.txt").read_text()), code)
                self.assertEqual(json.loads((path / "argv.json").read_text()), list(map(str, command)))
                self.assertTrue((path / "version.stdout").read_text().startswith("Python"))
                self.assertEqual((path / "binary.sha256").read_text().strip(),
                                 hashlib.sha256(Path(sys.executable).read_bytes()).hexdigest())
                self.assertEqual((path / "script.sha256").read_text().strip(),
                                 hashlib.sha256(script.read_bytes()).hexdigest())

    def test_picker_requires_pause_reply_and_oneway_stop_from_the_same_activity(self):
        token = "852a68730000000021000000" + "00" * 16
        request, reply = pair(2)
        request = request.split(" hex=")[0] + " hex=" + "00" * 348 + token
        start = [*pair(1), request, reply]
        callback = ("dir=request sender=org.fossify.math target=system_server "
                    "interface=android.app.IActivityClientController")
        pause = f"binder-capture id=3 {callback} code=5 objects=92 hex=" + "00" * 92 + token
        ack = "binder-capture id=3 dir=reply status=0 objects=- hex=00000000"
        stop = f"binder-capture id=4 {callback} code=6 objects=92 hex=" + "00" * 92 + token + "00" * 12
        for events in ([pause, ack, stop], [pause, stop, ack]):
            self.assertEqual(len(launches(start + events, picker=True)), 2)
        for invalid in ([pause, ack], [pause, stop], [pause, ack, stop, stop], [stop, pause, ack],
                        [pause, ack, stop.replace("21000000", "19000000")],
                        [pause, ack, stop.replace("852a6873", "852a6273")],
                        [pause, ack, stop.replace("org.fossify.math", "other")],
                        [pause, ack, stop[:-8]], [pause, ack.replace("hex=0", "hex=f"), stop]):
            with self.assertRaises(ValueError):
                launches(start + invalid, picker=True)

    def test_return_requires_both_expression_checks_and_a_distinct_converter_frame(self):
        output = """script step=2 match=07f808f10692fe1f frame=1 at_ms=1
script step=3 tap x=134 y=1332 frame=1 at_ms=2
script step=4 tap x=944 y=1944 frame=2 at_ms=3
script step=5 tap x=404 y=1332 frame=3 at_ms=4
script step=6 match=6d1baa8419e97255 frame=4 at_ms=5
script step=7 snapshot=expression frame=4 at_ms=6
script step=8 tap x=907 y=80 frame=4 at_ms=7
script step=10 match=e69e9dfbe13b036b frame=5 at_ms=8
script step=11 snapshot=converter frame=5 at_ms=9
script step=12 tap x=74 y=80 frame=5 at_ms=10
script step=14 match=6d1baa8419e97255 frame=6 at_ms=11
script step=15 snapshot=returned frame=6 at_ms=12
script complete steps=16 at_ms=13"""
        self.assertTrue(return_image(output))
        for before, after in [("frame=5", "frame=4"), ("frame=6", "frame=5"), ("step=14", "step=6"),
                              ("step=6 match=6d", "step=6 match=7d"), ("step=14 match=6d", "step=14 match=7d"),
                              ("x=74", "x=70"), ("script complete", "script failure")]:
            self.assertFalse(return_image(output.replace(before, after)))

    def test_picker_steps_are_independent_lines(self):
        for direct in (False, True):
            self.assertEqual(picker_script(direct).splitlines()[2:],
                             ["tap 907 80", "wait 2000"] + (["snapshot picker"] if direct else []) + ["close"])

    def test_picker_image_requires_a_new_base_after_the_guarded_tap(self):
        output = """script step=2 match=07f808f10692fe1f frame=1
script step=3 tap x=907 y=80 frame=1 at_ms=920
script step=5 snapshot=picker frame=5 sha256=abc
script complete steps=6 at_ms=3000"""
        self.assertTrue(picker_image(output))
        for bad in ("frame=1", f"frame={1 << 62}"):
            self.assertFalse(picker_image(output.replace("frame=5", bad)))
        self.assertFalse(picker_image(output.replace("x=907", "x=902")))

    def test_menu_requires_the_same_live_modal_receipt_after_the_tap(self):
        serial = (1 << 61) + 1
        frame = serial + (1 << 62)
        receipt = f"panel receipt={serial} alpha=1.0 time=123"
        lines = ["script step=2 match=d6f4bd1971a83645 frame=1",
                 "script step=3 tap x=1022 y=80 frame=1", receipt,
                 f"script panel frame={frame}", f"script step=5 snapshot=menu frame={frame} sha256=abc",
                 "script complete steps=6 at_ms=3066"]
        self.assertTrue(menu_presented("\n".join(lines)))
        for bad in (lines[:2] + lines[3:], [receipt] + lines[:2] + lines[3:],
                    lines[:3] + ["panel receipt=2 alpha=0 time=124"] + lines[3:],
                    lines[:4] + [lines[4].replace(str(frame), "1")] + lines[5:],
                    lines[:2] + [receipt.replace("time=123", "time=0")] + lines[3:]):
            self.assertFalse(menu_presented("\n".join(bad)))

    def test_replies_may_interleave_but_requests_keep_order(self):
        first, first_reply = pair(1)
        second, second_reply = pair(2)
        self.assertEqual(launches([first, second, second_reply, first_reply]), [bytes([i]) + bytes(371) for i in (1, 2)])

    def test_rejects_replay_and_invalid_flat_binder_object_offsets(self):
        request, reply = pair(1)
        for duplicate in (request, reply):
            with self.assertRaises(ValueError):
                launches([request, reply, duplicate])
        for bad in ("-4,348", "84,88", "84,349", "84,352", "84", "348,84"):
            with self.assertRaises(ValueError):
                launches([request.replace("84,348", bad), reply])

    def test_foreign_messages_do_not_identify_the_target(self):
        request, reply = pair(1)
        for name in ("org.fossify.math", "system_server", "android.app.IActivityTaskManager"):
            self.assertEqual(launches([request.replace(name, "foreign"), reply]), [])

    def test_missing_failed_or_wrong_reply_is_not_reference_data(self):
        request, reply = pair(1)
        for invalid in ("", reply.replace("status=0", "status=1"), reply.replace("id=1", "id=2"),
                        reply.replace("objects=-", "objects=0"), reply.replace("hex=0", "hex=f")):
            with self.assertRaises(ValueError):
                launches([request, invalid])


if __name__ == "__main__":
    unittest.main()
