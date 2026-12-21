"""Cost of the adapter check retired from hosted installation in build 34.
usage: python3 tasks/evidencias/148/verify_cost.py <runs>"""
import json, runpy, sys, time
from pathlib import Path
root = Path(__file__).resolve().parents[3]
session = runpy.run_path(str(root / "tools/android_session/session.py"))
apk_dir = root / "target/differential/visual-probes/ref-m05-close4"
digest = next(d for d, name in session["VISUAL_FILES"].items() if name == "counter.apk")
for i in range(int(sys.argv[1])):
    start = time.monotonic_ns()
    signer = session["verify_activity"](apk_dir, digest)
    print(json.dumps({"run": i, "ms": round((time.monotonic_ns() - start) / 1e6, 1), "signer": signer[:12]}))
