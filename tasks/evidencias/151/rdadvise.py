"""F_RDADVISE on cold data (AET-151): cost of the call itself and of touching
the mapping afterwards, immediately and after a pause. One fresh 40 MiB window
per measurement, plain mmap as control.
usage: rdadvise.py <large file nobody read recently> <starting GiB>
"""
import fcntl, mmap, os, struct, sys, time, zlib
F_RDADVISE = 44
path = sys.argv[1]; size = 40 << 20; base = int(sys.argv[2]) << 30
fd = os.open(path, os.O_RDONLY)
def run(i, advise, pause):
    off = base + i * size
    t = time.perf_counter()
    if advise:
        fcntl.fcntl(fd, F_RDADVISE, struct.pack("qi", off, size))
    call = (time.perf_counter() - t) * 1000
    time.sleep(pause)
    m = mmap.mmap(fd, size, prot=mmap.PROT_READ, offset=off)
    t = time.perf_counter(); zlib.adler32(m); touch = (time.perf_counter() - t) * 1000
    m.close()
    return call, touch
cases = [("plain", False, 0), ("rdadvise now", True, 0), ("rdadvise +150ms", True, 0.15), ("plain +150ms", False, 0.15)]
res = {}
for rnd in range(3):
    for k, (name, adv, pause) in enumerate(cases):
        res.setdefault(name, []).append(run(rnd * len(cases) + k, adv, pause))
for name, v in res.items():
    print(f"{name:16} call " + " ".join(f"{c:.1f}" for c, _ in v) + " ms · touch " + " ".join(f"{t:.0f}" for _, t in v) + " ms")
