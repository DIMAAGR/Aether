"""Offline analysis for isolated AET-255 populations. This module starts no workload."""
from dataclasses import dataclass
from functools import lru_cache
from math import exp, fsum, lgamma, log
from random import Random
import re
from statistics import median, stdev


@dataclass(frozen=True)
class Sample:
    """One independently collected unit or a batch sharing one clock interval.

    Durations are integer nanoseconds, peak is bytes and lost counts missing
    records. Population binds system, workload, fixture, regime and generation
    in the accompanying campaign receipt. A mode changes only instrumentation.
    """
    operation: str
    population: str
    block: int
    mode: str
    iterations: int
    elapsed: int
    clock: int
    cpu: int
    peak: int
    allocations: int
    lost: int
    started: int


def _uint(value, minimum=0):
    if type(value) is not int or not minimum <= value < 2**64:
        raise ValueError("expected an unsigned 64-bit metric")


def _validate(rows):
    """Reject an entire series on loss or censorship. Never trim it to pass."""
    if not rows:
        raise ValueError("missing observations")
    first = rows[0]
    previous_end = 0
    resources = {}
    for row in rows:
        for name in (row.operation, row.population):
            if not isinstance(name, str) or not re.fullmatch(r"[a-zA-Z0-9_.-]{1,128}", name):
                raise ValueError("invalid population key")
        if (row.operation, row.population, row.iterations) != (
                first.operation, first.population, first.iterations):
            raise ValueError("mixed populations")
        if row.mode not in ("R", "D", "A", "P", "T"):
            raise ValueError("unknown measurement mode")
        for number in (row.block, row.cpu, row.peak, row.allocations, row.lost, row.started):
            _uint(number)
        for number in (row.clock, row.elapsed, row.iterations):
            _uint(number, 1)
        if row.lost or row.elapsed < 100 * row.clock:
            raise ValueError("incomplete observation or insufficient clock resolution")
        if row.started < previous_end:
            raise ValueError("overlapping or out-of-order observations")
        previous_end = row.started + row.elapsed
        _uint(previous_end)
        if row.mode not in resources:
            resources[row.mode] = dict(cpu_ns=0, peak_bytes=0, allocations=0, operations=0)
        totals = resources[row.mode]
        totals["cpu_ns"] += row.cpu
        totals["peak_bytes"] = max(totals["peak_bytes"], row.peak)
        totals["allocations"] += row.allocations
        totals["operations"] += row.iterations
    return resources


def _rank(ordered, percent):
    """Keep at least twenty expected samples above a reported tail."""
    if len(ordered) * (100 - percent) < 2000:
        return None
    return ordered[(len(ordered) * percent - 1) // 100]


@lru_cache(maxsize=32)
def _p95_indices(n):
    """Invert binomial tails for a two-sided nonparametric 95% interval.

    K is the number of samples below the population quantile. For lower
    and upper one-based ranks i and j the coverage event is i <= K < j.
    Compute each mass in log space so that large n does not underflow
    the entire recurrence. Only sample counts are cached, never values.
    """
    total = 0.0
    lower = None
    factor = lgamma(n + 1)
    success, miss = log(0.95), log(0.05)
    for k in range(n + 1):
        total += exp(factor - lgamma(k+1) - lgamma(n-k+1) + k*success + (n-k)*miss)
        if lower is None and total >= 0.025:
            lower = k - 1
        if total >= 0.975:
            if lower is not None and 0 <= lower <= k < n:
                return lower, k
            break
    raise ValueError("cannot bound the population quantile")


def summarize(rows, *, limit_ns=None, memory_limit=None):
    """A batch mean describes throughput, never the tail of individual calls."""
    resources = _validate(rows)
    if len({r.block for r in rows}) != len(rows) or len(resources) != 1:
        raise ValueError("dependent blocks or mixed modes")
    if limit_ns is not None:
        _uint(limit_ns, 1)
    if memory_limit is not None:
        _uint(memory_limit)
    count = len(rows)
    batch = rows[0].iterations
    raw = sorted(r.elapsed for r in rows)
    totals = resources[rows[0].mode]
    peak = totals["peak_bytes"]
    total = sum(raw)
    bounds = None
    timing = "inconclusive"
    if batch == 1 and count >= 400:
        bounds = tuple(raw[i] for i in _p95_indices(count))
        if limit_ns is not None:
            if bounds[1] < limit_ns:
                timing = "within"
            elif bounds[0] >= limit_ns:
                timing = "outside"
    report = dict(independent=count, batch=batch,
                  min_ns=raw[0]/batch, max_ns=raw[-1]/batch,
                  median_ns=median(raw)/batch, mean_ns=total/(count*batch),
                  stdev_ns=stdev(raw)/batch if count > 1 else None,
                  ops_per_s=count*batch*1_000_000_000/total,
                  p95_ci_ns=bounds, timing=timing, **totals,
                  memory="inconclusive" if memory_limit is None else
                         ("within" if peak <= memory_limit else "outside"))
    for percent in (90, 95, 99):
        report[f"p{percent}_ns"] = _rank(raw, percent) if batch == 1 else None
    return report


def _bootstrap(ratios, seed):
    """Resample complete independent blocks, not the four correlated runs."""
    if min(ratios) == max(ratios):
        return ratios[0], ratios[0]
    random = Random(seed)
    n = len(ratios)
    means = sorted(fsum(random.choices(ratios, k=n))/n for _ in range(2000))
    return means[49], means[1949]


def compare(plan, rows, *, seed):
    """Estimate the mean relative cost X/R - 1 with a paired percentile interval."""
    _uint(seed)
    resources = _validate(rows)
    if not plan or len(rows) != 4 * len(plan):
        raise ValueError("incomplete schedule")
    variants = resources.keys() - {"R"}
    if len(variants) != 1:
        raise ValueError("expected a single instrumentation mode")
    mode, = variants
    ratios = []
    for index, (block, order) in enumerate(plan):
        if block != index or order not in ("RXXR", "XRRX"):
            raise ValueError("invalid block")
        group = rows[4*index:4*index+4]
        if any(r.block != block for r in group) or "".join(r.mode for r in group) != order.replace("X", mode):
            raise ValueError("run order differs from plan")
        reference = sum(r.elapsed for r in group if r.mode == "R")
        variant = sum(r.elapsed for r in group if r.mode == mode)
        # Subtract as integers. Even a constant 0.1% difference must not
        # cross the inclusive budget because of cancellation around 1.0.
        ratios.append((variant-reference)/reference)

    interval = None
    decision = "inconclusive"
    if len(ratios) >= 30:
        low, high = interval = _bootstrap(ratios, seed)
        if mode == "T":
            decision = "reported"
        else:
            margin = {"D": 0.001, "A": 0.01, "P": 0.05}[mode]
            if high - low <= margin:
                if high <= margin:
                    decision = "within"
                elif low > margin:
                    decision = "outside"
    return dict(mode=mode, blocks=len(plan), seed=seed, resources=resources,
                mean_ratio=fsum(ratios)/len(ratios), ci=interval, overhead=decision)
def _records(path, header, maximum):
    import csv
    with path.open(newline="", encoding="utf-8") as stream:
        reader = csv.reader(stream, delimiter="\t", quoting=csv.QUOTE_NONE)
        if next(reader, None) != list(header):
            raise ValueError("invalid table header")
        for i, fields in enumerate(reader):
            if i >= maximum or len(fields) != len(header):
                raise ValueError("invalid table length")
            yield fields


def _number(text):
    if not re.fullmatch(r"[0-9]{1,20}", text):
        raise ValueError("expected integer metric")
    value = int(text)
    _uint(value)
    return value


def analyze(path, schedule=None, *, limit_ns=None, memory_limit=None):
    rows = []
    for op, pop, block, mode, *metrics in _records(path, Sample.__annotations__, 40000):
        rows.append(Sample(op, pop, _number(block), mode, *map(_number, metrics)))
    if schedule is None:
        result = summarize(rows, limit_ns=limit_ns, memory_limit=memory_limit)
        result["mode"] = rows[0].mode
    else:
        if limit_ns is not None or memory_limit is not None:
            raise ValueError("use individual limits only with a single series")
        plan = []
        config = set()
        for seed, variant, block, order in _records(schedule, ("seed", "mode", "block", "order"), 10000):
            config.add((_number(seed), variant))
            plan.append((_number(block), order))
        if len(config) != 1:
            raise ValueError("inconsistent schedule")
        (seed, variant), = config
        if any(r.mode not in ("R", variant) for r in rows):
            raise ValueError("mode differs from schedule")
        result = compare(plan, rows, seed=seed)
    return dict(operation=rows[0].operation, population=rows[0].population, **result)


if __name__ == "__main__":
    import argparse
    import csv
    import json
    from pathlib import Path

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("measurements", type=Path)
    parser.add_argument("--plan", type=Path)
    parser.add_argument("--limit-ns", type=int)
    parser.add_argument("--memory-limit", type=int)
    args = parser.parse_args()
    try:
        report = analyze(args.measurements, args.plan, limit_ns=args.limit_ns, memory_limit=args.memory_limit)
    except (ValueError, OSError, csv.Error) as error:
        parser.error(str(error))
    print(json.dumps(report, allow_nan=False, sort_keys=True))
