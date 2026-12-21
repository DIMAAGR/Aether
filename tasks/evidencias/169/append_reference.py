"""Android reference for volume_append_tracks_file_end_independently_of_the_cursor."""
import hashlib
import os
from pathlib import Path
import re
import secrets
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/support"))
import batch
import suite_store


def collect(path):
    path.mkdir(mode=0o700)

    def run(label, *args):
        log = path / (label + ".stdout")
        with log.open("xb") as out, (path / (label + ".stderr")).open("xb") as err:
            result = subprocess.run(args, stdout=out, stderr=err, cwd=ROOT, timeout=60)
        (path / (label + ".exit")).write_text(f"{result.returncode}\n")
        result.check_returncode()
        return log.read_text().strip()

    ref = ROOT / "tests/differential/reference.sh"
    run("reference", ref, "check")
    serial = run("serial", ref, "serial")
    if not re.fullmatch(r"emulator-\d+", serial):
        raise ValueError("missing dedicated AVD")
    sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
    adb = sdk / "platform-tools/adb", "-s", serial
    with tempfile.TemporaryDirectory() as temp:
        binary = Path(temp) / "probe"
        run("build", "sh", "-ec", """
. tests/fixtures/ndk.sh
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -Wall -Wextra -Werror -fPIE -pie \
    -Wl,-z,now,-z,max-page-size=16384 tests/fixtures/quickcore/append.c -o "$1"
""", "append", binary)
        digest = hashlib.sha256(binary.read_bytes()).hexdigest()
        remote = run("create", *adb, "shell", "mktemp -d /data/local/tmp/aether-append.XXXXXXXX")
        if not re.fullmatch(r"/data/local/tmp/aether-append\.[a-zA-Z0-9]{8}", remote):
            raise ValueError("unexpected scratch directory")
        try:
            run("push", *adb, "push", binary, remote + "/probe")
            if run("digest", *adb, "shell", f"cd {remote} && sha256sum probe").split() != [digest, "probe"]:
                raise ValueError("different binary")
            output = run("probe", *adb, "shell", "-T", f"cd {remote} && chmod 700 probe && ./probe")
            if output != "append pwrite=abc cursor=0 write=abcd cursor=4 regular=zbcd":
                raise ValueError("unexpected append result")
        finally:
            run("cleanup", *adb, "shell", f"rm -f {remote}/probe {remote}/sample && rmdir {remote}")


if __name__ == "__main__":
    folder = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    case = batch.Case("append", "AET-169", "pwrite e O_APPEND no Android", collect)
    sys.exit(batch.run([[case]], folder, workers=1))
