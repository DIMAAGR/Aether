"""Time between the verified installation and ApplicationInfo in the session.

library_cost.py <aether> <apk with optional libraries> <apk without them>
The optional-library proof runs in that interval. Alternates five openings of
each package in a disposable HOME. The first one of each prepares the volume
and is reported apart.
"""
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import time

cli = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="aether-cost-") as tmp:
    home = Path(tmp).resolve()
    env = dict(os.environ, HOME=str(home))
    env.setdefault("ANDROID_HOME", str(Path.home() / "Library/Android/sdk"))
    for apk in sys.argv[2:4]:
        subprocess.run([cli, "install", "--yes", Path(apk).resolve()], env=env, check=True, capture_output=True)
    samples = {p.stem: [] for p in (home / "Library/Application Support/Aether/Applications").glob("*.aet")}
    for _ in range(6):
        for package, times in samples.items():
            child = subprocess.Popen([cli, "run", home / f"Library/Application Support/Aether/Applications/{package}.aet",
                                      "--regime", "quickcore", "--hold", "1", "-l"],
                                     env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, errors="replace")
            start = None
            for line in child.stdout:
                if "instalação conferida" in line:
                    start = time.monotonic()
                elif "quickcore · ApplicationInfo" in line and start:
                    times.append((time.monotonic() - start) * 1000)
            child.wait(timeout=30)
    for package, (first, *rest) in samples.items():
        print(f"{package} first={first:.1f}ms median={statistics.median(rest):.1f}ms "
              f"min={min(rest):.1f} max={max(rest):.1f} n={len(rest)}")
