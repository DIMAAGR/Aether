"""Cold page-in cost of 40 MiB windows of a large file read by nobody recently.
Each method uses its own window, so none benefits from another's cache.
usage: cold.py <large file nobody read recently> <starting GiB>
"""
import mmap, os, sys, time, zlib
path = sys.argv[1]; size = 40 << 20; base = int(sys.argv[2]) << 30
fd = os.open(path, os.O_RDONLY)
def window(i): return base + i * size
def touch_mmap(i, advise):
    m = mmap.mmap(fd, size, prot=mmap.PROT_READ, offset=window(i))
    t = time.perf_counter()
    if advise: m.madvise(mmap.MADV_WILLNEED)
    zlib.adler32(m); dt = time.perf_counter() - t; m.close(); return dt
def touch_read(i):
    t = time.perf_counter(); b = os.pread(fd, size, window(i)); zlib.adler32(b); return time.perf_counter() - t
def touch_mmap_after_read(i):
    # The host reads first (as a digest would), then the guest maps the same bytes.
    t = time.perf_counter(); os.pread(fd, size, window(i)); r = time.perf_counter() - t
    return r + touch_mmap(i, False)
results = {}
order = [("mmap", lambda i: touch_mmap(i, False)), ("mmap+WILLNEED", lambda i: touch_mmap(i, True)),
         ("pread", touch_read), ("pread then mmap", touch_mmap_after_read)]
for rnd in range(3):
    for k, (name, f) in enumerate(order):
        dt = f(rnd * len(order) + k)
        results.setdefault(name, []).append(dt * 1000)
for name, v in results.items():
    print(f"{name:16} cold 40 MiB: " + " ".join(f"{x:.0f}" for x in v) + " ms")
