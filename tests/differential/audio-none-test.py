"""Mutation controls for a captured, complete no-output session."""
from pathlib import Path
import runpy
import sys

check = runpy.run_path(str(Path(__file__).with_name("binder-domain.py")))["check_no_output"]
logs = Path(sys.argv[1])
audio = (logs / "audio.stderr").read_text()
server = (logs / "managed.stderr").read_text(errors="replace")
if sys.argv[2:] == ["--volume-transition"]:
    check(audio, server, defaults_only=True, volume_transition=True)
    for options in ({}, {"defaults_only": True}, {"volume_transition": True}):
        try:
            check(audio, server, **options)
        except RuntimeError:
            continue
        raise AssertionError("transition accepted without both settings profiles")
    for variant, log in [(audio.replace("stream=9 index=5", "stream=9 index=6", 1), server),
                         (audio, server.replace("AudioSystem-JNI: Command failed for android_media_AudioSystem_setStreamVolumeIndex: -22",
                                                "AudioSystem-JNI: Command failed for android_media_AudioSystem_setStreamVolumeIndex: -19", 1)),
                         (audio, "\n".join("01-01 01:00:00.000" + line[18:] for line in server.splitlines()))]:
        try:
            check(variant, log, defaults_only=True, volume_transition=True)
        except RuntimeError:
            continue
        raise AssertionError("invalid late burst")
    sys.exit(0)
defaults_only = sys.argv[2:] in (["--install-only"], ["--defaults-only"])
check(audio, server, defaults_only=defaults_only)
try:
    check(audio, server, defaults_only=not defaults_only)
except RuntimeError:
    print("rejected cross-profile trace")
else:
    raise AssertionError("cross-profile trace")
request = "audio: no output code=19 stream=0 index=3"
reply = "audio: rejected node=1 code=19 exception=-3"
jni = "AudioSystem-JNI: Command failed for android_media_AudioSystem_setStreamVolumeIndex: -22"
pair = request + "\n" + reply
for label, a, s in [
    ("missing pair", audio.replace(pair, "", 1), server),
    ("duplicate", audio + pair + "\n", server),
    ("wrong index", audio.replace(request, request[:-1]+"4", 1), server),
    ("success", audio.replace(reply, "audio: ok", 1), server),
    ("wrong error", audio.replace(reply, reply[:-1]+"7", 1), server),
    ("wrong node", audio.replace(reply, reply.replace("node=1", "node=2"), 1), server),
    ("unrelated refusal", audio + "audio: rejected node=3 code=4 exception=-7\n", server),
    ("missing JNI", audio, server.replace(jni, "", 1)),
    ("wrong JNI", audio, server.replace(jni, jni[:-2]+"38", 1)),
]:
    try:
        check(a, s, defaults_only=defaults_only)
    except RuntimeError:
        print("rejected", label)
    else:
        raise AssertionError(label)
