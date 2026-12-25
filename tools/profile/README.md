# Dynamic execution & memory profiler (`AET-206`)

Permanent opt-in profiling tools for Aether on macOS Apple Silicon. Zero runtime cost when `--features alloc-profile` is disabled (default).

## Build instrumented release (keeps uninstrumented `target/release/aether` untouched)

```sh
CARGO_BUILD_JOBS=2 cargo build --release --features keystore,alloc-profile \
  --target-dir target/profile-build \
  --config 'profile.release.debug="line-tables-only"'
```

## Collect dynamic profile (baseline vs instrumented + `sample` + `vmmap` + `footprint` + `heap` + `atos` + Binder/QGK)

```sh
python3 tools/profile/collect.py --apps counter,uptodown --out target/profile/aet206-run1
python3 tools/profile/collect.py --apps counter,math,notes,files,vlc,uptodown,microg --out target/profile/aet206-all
```

## Build self-contained offline interactive HTML report

```sh
python3 tools/profile/build_report.py target/profile/aet206-all/bundle.json \
  --out target/profile/aet206-map.html
```

## Provenance labels

- `EXACT`: `alloc-profile` Rust `System` allocator counters, histogram, stack tracking (`>= bt_min`), survivors, `CLOCK_UPTIME_RAW` phase marks, `authority.stderr`/`regime.json` Binder events.
- `SAMPLED`: 1 ms macOS `sample` CPU flame graphs, 100 ms `startup::memory` tree sampling, point-in-time `vmmap`/`footprint`/`heap`.
- `ESTIMATED`: `PROC_PIDREGIONINFO` shared memory estimate and `libmalloc` `Malloc Large (empty)` quarantine attribution.
- `STATIC`: GitNexus call-graph notes and manual Rust ownership matrix.
