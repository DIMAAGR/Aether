"""Drop the host file cache pages of the given files (AET-151 cold-start
measurement). Maps each file read-only and shared and calls
msync(MS_INVALIDATE), which discards its cached pages; nothing is written.
With --check, times a first touch through a fresh mapping before and after.
usage: evict.py [--check] <file>...
"""
import ctypes, ctypes.util, mmap, os, sys, time, zlib
libc = ctypes.CDLL(ctypes.util.find_library("c"), use_errno=True)
libc.mmap.restype = ctypes.c_void_p
libc.mmap.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_longlong]
libc.msync.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_int]
libc.munmap.argtypes = [ctypes.c_void_p, ctypes.c_size_t]
MS_INVALIDATE = 0x0002
MAP_FAILED = ctypes.c_void_p(-1).value


def evict(path):
    fd = os.open(path, os.O_RDONLY)
    try:
        n = os.fstat(fd).st_size
        if n == 0:
            return
        addr = libc.mmap(None, n, mmap.PROT_READ, mmap.MAP_SHARED, fd, 0)
        if addr == MAP_FAILED:
            raise OSError(ctypes.get_errno(), "mmap")
        try:
            if libc.msync(addr, n, MS_INVALIDATE) != 0:
                raise OSError(ctypes.get_errno(), "msync")
        finally:
            libc.munmap(addr, n)
    finally:
        os.close(fd)


def touch(path):
    with open(path, "rb") as f:
        m = mmap.mmap(f.fileno(), 0, prot=mmap.PROT_READ)
        t = time.perf_counter(); zlib.adler32(m); dt = time.perf_counter() - t
        m.close()
    return dt * 1000


def main(args):
    check = args[:1] == ["--check"]
    for path in args[1:] if check else args:
        if check:
            touch(path)
            warm = touch(path)
            evict(path)
            cold = touch(path)
            print(f"{os.path.basename(path)} warm={warm:.1f} ms after-evict={cold:.1f} ms")
        else:
            evict(path)


if __name__ == "__main__":
    main(sys.argv[1:])
