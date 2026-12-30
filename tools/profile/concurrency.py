"""Offline Darwin samples for one --bench -l opening. No runtime imports."""
import argparse
import json
from pathlib import Path
import re

if __package__:
    from .collect import parse_bench
else:
    from collect import parse_bench


def require(ok):
    if not ok:
        raise ValueError("inconsistent concurrency capture")


def window(rows, start, end):
    require(0 < start < end < 2**63)
    samples, cores, usage = [], [], []
    prior = {}
    previous, last = 0, []
    processes = threads = 0
    for stamp, tree, cpu, *extra in rows:
        require(type(stamp) is int and previous < stamp)
        finish, counters = extra if extra else (stamp, [])
        require(type(finish) is int and stamp <= finish and len(counters) <= len(tree))
        delta = stamp - previous
        previous = stamp
        if not start <= stamp <= finish < end:
            continue
        require(0 < len(tree) <= 64 and len(cpu) <= 256)
        seen = set()
        count = 0
        for pid, states in tree:
            require(type(pid) is int and 0 < pid < 2**31 and pid not in seen)
            seen.add(pid)
            require(len(states) <= 256 and all(type(s) is int and 0 <= s <= 5 for s in states))
            count += sum(s != 0 for s in states)
        current, changes = {}, []
        for pid, birth, ns in counters:
            require(all(type(v) is int and v >= 0 for v in (pid, birth, ns)))
            require(pid in seen and pid not in current and birth > 0)
            current[pid] = (birth, ns)
            if pid in prior and prior[pid][0] == birth and ns >= prior[pid][1]:
                changes.append([pid, ns - prior[pid][1]])
        if changes:
            usage.append([stamp-delta-start, finish-start, changes])
        prior = current
        processes = max(processes, len(tree))
        threads = max(threads, count)
        for index, (busy, idle) in enumerate(cpu):
            require(all(type(n) is int and 0 <= n < 2**35 for n in (busy, idle)))
            if len(last) == len(cpu):
                work, rest = busy - last[index][0], idle - last[index][1]
                if min(work, rest) >= 0 and work + rest:
                    cores.append([stamp - delta - start, stamp - start, index, work, work + rest])
        last = cpu
        samples.append([stamp - start, tree])
    require(samples)
    return dict(duration=end-start, samples=samples, cores=cores, processes=processes,
                threads=threads, cpu=usage)


def bundle(samples, stdout, preview):
    record = parse_bench(stdout, terminal=True)
    record.pop('evidence_dir', None)
    marks = re.findall(r'^startup pid=(\d+) frame=\d+ received=\d+ presented=(\d+)$', preview, re.M)
    require(len(marks) == 1 and 'startup_ms' in record)
    pid, end = map(int, marks[0])
    require(re.findall(r'^bench · .*? · PID (\d+) ·', stdout, re.M) == [str(pid)])
    times = re.findall(r'^bench startup_ns=(\d+) shutdown_ns=\d+$', stdout, re.M)
    require(len(times) == 1)
    duration = int(times[0])
    trace = window(samples, end-duration, end)
    roots = [p['pid'] for p in record.get('procs', []) if p['role'] == 'aether (CLI)']
    require(len(roots) == 1 and roots[0] != pid)
    require(all(tree[0][0] == roots[0] for _, tree in trace['samples']))
    require(any(p == pid for _, tree in trace['samples'] for p, _ in tree))
    return {'apps': {'trace': {'app': 'trace', 'pkg': 'Aether Traces', 'baseline': record,
                               'concurrency': trace}}}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ('samples', 'stdout', 'preview', 'out'):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    with args.samples.open() as data:
        report = bundle(map(json.loads, data), args.stdout.read_text(), args.preview.read_text())
    with args.out.open('x') as output:
        json.dump(report, output, separators=(',', ':'))
