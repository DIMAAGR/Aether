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

## Tempos por etapa

`aether run PACOTE -l` grava as etapas da abertura na sessão: `stages.jsonl` para o núcleo e linhas JSON no `.stderr` de cada processo auxiliar. Sem `-l` nada é gravado.

```sh
python3 -I tools/profile/stages.py SESSAO...
python3 -I tools/profile/stages.py --before SESSAO... --after SESSAO...
```

Com várias sessões de um lado, cada número é a mediana. Compare sempre o mesmo app dos dois lados. `--least` esconde o que ficou abaixo de tantos ms. `--json` entrega o esquema `aether-stages/1`, feito para o Aether Studio.

| Campo do registro | Significado |
| --- | --- |
| `v`, `pid`, `id`, `parent` | Versão, processo, número da etapa e a etapa em que está aninhada |
| `stage`, `start_ns` | Nome, fixo no código, e início em `CLOCK_MONOTONIC` |
| `wall_ns`, `cpu_ns` | Tempo de relógio e CPU da thread. A diferença é espera |
| `bytes` | Dados processados, quando se aplica |

O tempo inclusivo contém as etapas aninhadas. O exclusivo desconta essas etapas, então pode ser somado. `cpu_ns` não vê o trabalho que a etapa entregou a outra thread.

Custo medido: nenhum mensurável desligado e cerca de 1,2 µs por registro ligado, com 50 a 70 registros por sessão.
