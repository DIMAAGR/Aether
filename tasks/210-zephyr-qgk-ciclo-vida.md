# AET-210 — Zephyr Z02: ciclo de vida gráfico integrado ao QGK

**Estado:** Em andamento (`0.23.26+184` entregou fundação QGK de `ComponentTable`/`InitGate`/`effective_budget`/`angle.rs`; falta comprovar **liberação física efetiva** de memória e seletor `Legacy`/`Zephyr` em Core/CLI/Settings).  
**Trilha:** Zephyr (`Z02`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Modelar cada capacidade gráfica (dispositivo Metal, contextos, ANGLE, EGL/GLES, Vulkan, compilador de shaders, compositor, decodificação de vídeo, diagnóstico, texturas/buffers e apresentação) com estados independentes: `Dormant` → `Initializing` → `Active` → `Idle` → `Suspended` → `Released`, **e comprovar liberação física real de buffers/memória sob repouso e pressão**.

## Critérios de conclusão

- [x] Serviços sem interface não inicializam recursos gráficos desnecessários (`angle.rs` mantém `AngleProvider`/`ShaderCache` `Dormant` sem `b'D'`; sob `Critical`, `angle_display` não recebe `argv[2]` nem abre `graphics-programs`).
- [x] Orçamento de recursos (`effective_budget`) e `ComponentTable::apply_pressure` (`Warning`/`Critical`) nunca suspendem trabalho GPU `Active` nem `Presenter` (`1291/0/20`, `55/0/3`, `0.23.26+184`, `run-20261225-175900.dBo63Gvx`).
- [x] Prevenção de inicialização duplicada via `InitGate` (`AtomicU8` lock-free).
- [ ] **Liberação física real comprovada** (ex.: liberar/reduzir `out_reserve` de `~9,89 MiB` em `angle_display.c` e investigar retenção de `45,8 + 35,7 MiB` unmapped graphics no `Notes`, medindo delta real em `footprint`).
- [ ] Exposição da escolha **`Legacy` vs `Zephyr`** no Core, CLI (`aether display graphics`), Natural CLI e **Aether Settings → Display** (com redesign estilo macOS System Settings).
