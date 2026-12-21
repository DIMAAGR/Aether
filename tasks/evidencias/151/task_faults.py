"""Faults, pageins, COW faults and CPU of one hosted worker over time
(AET-151). Read only: proc_pidinfo(PROC_PIDTASKINFO) every interval until the
process exits.
usage: task_faults.py <pid> [interval ms]
"""
import ctypes, ctypes.util, sys, time
libc = ctypes.CDLL(ctypes.util.find_library("c"), use_errno=True)
class TaskInfo(ctypes.Structure):
    _fields_ = [("virtual_size", ctypes.c_uint64), ("resident_size", ctypes.c_uint64),
                ("total_user", ctypes.c_uint64), ("total_system", ctypes.c_uint64),
                ("threads_user", ctypes.c_uint64), ("threads_system", ctypes.c_uint64),
                ("policy", ctypes.c_int32), ("faults", ctypes.c_int32), ("pageins", ctypes.c_int32),
                ("cow_faults", ctypes.c_int32), ("messages_sent", ctypes.c_int32),
                ("messages_received", ctypes.c_int32), ("syscalls_mach", ctypes.c_int32),
                ("syscalls_unix", ctypes.c_int32), ("csw", ctypes.c_int32), ("threadnum", ctypes.c_int32),
                ("numrunning", ctypes.c_int32), ("priority", ctypes.c_int32)]
PROC_PIDTASKINFO = 4
pid = int(sys.argv[1]); interval = (int(sys.argv[2]) if len(sys.argv) > 2 else 100) / 1000
info = TaskInfo(); start = time.monotonic(); last = None
# Mach absolute time units: on Apple silicon, ticks of 125/3 ns.
tb = (125, 3)
while True:
    n = libc.proc_pidinfo(pid, PROC_PIDTASKINFO, 0, ctypes.byref(info), ctypes.sizeof(info))
    if n != ctypes.sizeof(info):
        break
    row = (info.faults, info.pageins, info.cow_faults, (info.total_user + info.total_system) * tb[0] // tb[1] // 1_000_000,
           info.syscalls_unix, info.syscalls_mach, info.resident_size >> 20)
    if row != last:
        print(f"{(time.monotonic() - start) * 1000:7.0f} ms faults={row[0]} pageins={row[1]} cow={row[2]} "
              f"cpu_ms={row[3]} unix={row[4]} mach={row[5]} rss_mib={row[6]}", flush=True)
        last = row
    time.sleep(interval)
