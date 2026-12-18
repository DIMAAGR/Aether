"""Cold page-in cost with MADV_SEQUENTIAL and WILLNEED, sequential and random
access, one fresh 40 MiB window per measurement (AET-151).
usage: cold2.py <large file nobody read recently> <starting GiB>
"""
import mmap, os, sys, time, zlib, random
path = sys.argv[1]; size = 40 << 20; base = int(sys.argv[2]) << 30
fd = os.open(path, os.O_RDONLY)
def run(i, advice, pattern):
    m = mmap.mmap(fd, size, prot=mmap.PROT_READ, offset=base + i * size)
    t = time.perf_counter()
    if advice is not None: m.madvise(advice)
    if pattern == "seq":
        zlib.adler32(m)
    else:
        # Random 16 KiB pages, a quarter of the window, as class loading might.
        pages = list(range(size // 16384)); random.Random(i).shuffle(pages)
        s = 0
        for p in pages[: len(pages) // 4]:
            s += m[p * 16384]
    dt = (time.perf_counter() - t) * 1000; m.close(); return dt
cases = [("none seq", None, "seq"), ("SEQUENTIAL seq", mmap.MADV_SEQUENTIAL, "seq"), ("WILLNEED seq", mmap.MADV_WILLNEED, "seq"),
         ("none rand25%", None, "rand"), ("SEQUENTIAL rand25%", mmap.MADV_SEQUENTIAL, "rand")]
res = {}
for rnd in range(3):
    for k, (name, adv, pat) in enumerate(cases):
        res.setdefault(name, []).append(run(rnd * len(cases) + k, adv, pat))
for name, v in res.items(): print(f"{name:20} " + " ".join(f"{x:.0f}" for x in v) + " ms")
