import json, subprocess, sys, time
out = open(sys.argv[1], "a"); end = time.time() + float(sys.argv[2])
while time.time() < end:
    rows = subprocess.run(["ps", "-axo", "pcpu=,rss=,comm="], capture_output=True, text=True).stdout.splitlines()
    studio = [r for r in rows if "Android Studio" in r]
    builders = [r for r in rows if r.split("/")[-1].strip() in ("cargo", "rustc", "clang", "ld", "cc")]
    cpu = lambda rs: round(sum(float(r.split()[0]) for r in rs), 1)
    out.write(json.dumps({"time": int(time.time()), "studio": len(studio), "cpu_pct": cpu(studio),
        "rss_kib": sum(int(r.split()[1]) for r in studio), "builders": len(builders),
        "build_cpu_pct": cpu(builders)}, separators=(",", ":")) + "\n"); out.flush()
    time.sleep(1)
