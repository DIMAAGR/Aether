"""AET-143: run visual_frames.correlate (with the dropped contract) on every
session under the given batch directories. usage: frames_check.py <batch>..."""
import sys, runpy, pathlib, re
sys.path.insert(0, "tests/differential")
m = runpy.run_path("tests/differential/visual_frames.py")
for root in sys.argv[1:]:
    for f in sorted(pathlib.Path(root).rglob("authority.stderr")):
        s = f.parent; a = f.read_text(errors="replace")
        v = re.findall(r"surfaceflinger: visible package=(\S+) pid=(\d+)", a)
        if not v or not (s/"preview.stdout").exists():
            print(s.name, "no-visible"); continue
        pkg, pid = v[0]
        try:
            r = m["correlate"]([l.rstrip() for l in a.splitlines()], (s/"preview.stdout").read_text(), pkg, int(pid))
            print(s.name[:18], pkg, {k: r[k] for k in ("frames", "dropped", "buffers")})
        except Exception as e:
            print(s.name[:18], pkg, "ERROR", e)
