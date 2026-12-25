# AET-208 — Zephyr Z00: auditoria integral e baseline gráfica

**Estado:** Concluída em `25/12/2026` (`0.23.24+182`, `run-20261225-172308.WuvMZsq0`).  
**Trilha:** Zephyr (`Z00`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) · **Dependências:** [AET-152](152-latencia-de-interacao.md), [AET-183](183-apps-flutter.md), [AET-194](194-renderizador-original.md), [AET-206](206-recuperacao-desempenho.md).

## Objetivo

Mapear integralmente o pipeline gráfico atual do Aether e produzir baseline comparável (`0.23.24+182`) **antes** de iniciar qualquer otimização `Z01–Z11`.

## Critérios de conclusão

- [x] Auditoria estática de HWUI/Skia, ANGLE, Metal, SurfaceFlinger, WindowManager, BufferQueue, Gralloc, EGL/GLES, `CAMetalLayer`, `IOSurface`, Choreographer, VSync, apresentador Swift, wire protocol, cache de shaders, readbacks, cópias, fences e `60 Hz` ([zephyr.md](../docs/architecture/zephyr.md)).
- [x] Comparativo histórico recuperado (build 49 `AET-152`, builds `100/101` pré-`angle_display`, `308d2a39`/`ed2c47ed`, `0.22.15+154`, `0.22.18+157`, `0.23.24+182`).
- [x] Formalização de `ADR 113` e tarefas `AET-208..AET-219`.
- [x] Coleta de baseline `0.23.24+182` (`run-20261225-172308.WuvMZsq0`: frio/quente, `5` execuções `--bench` para apps principais e `3` para microG, `angle_display`, `aether-window`, `graphics-allocator`, pressão/energia) para Counter, Calculator, Notes, Material Files (`4/5`), VLC (+ `alloc-profile` pendente concluído: `36,64 MiB`), Uptodown, Flutter (`11,01 s` frio → `3,45 s` quente, `angle=172,7 MiB`), microG, Gallery (`0/5`, falha registrada), F-Droid (`0/5`, falha registrada), selftest GLES/ANGLE (`94,98 ms`, `rc=0`) e status `UNAVAILABLE` para Vulkan.
- [x] Mapa interativo HTML offline (`target/profile/zephyr-z00-map.html`) integrado a `tools/profile/` via [zephyr_z00.py](../tools/profile/zephyr_z00.py), rotulando `EXACT`/`SAMPLED`/`ESTIMATED`/`STATIC`/`UNAVAILABLE`.
- [x] Registro final em `docs/progress/engineering-log.md`, `docs/research/continuidade-pos-m06.md` e `tasks/README.md`.
