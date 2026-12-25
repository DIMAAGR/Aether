# AET-210 — Zephyr Z02: ciclo de vida gráfico integrado ao QGK

**Estado:** Em andamento (checkpoint `0.23.27+185`: 3-way QGK adaptativo comprovado, `Legacy`/`Zephyr` no Settings Display, `Gallery`/`F-Droid` diagnosticados; falta rastrear a origem dos frames contínuos do `Notes` em repouso, comparar colisão com a janela de `500 ms` e validar repetibilidade em apps reais).  
**Trilha:** Zephyr (`Z02`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Modelar cada capacidade gráfica (dispositivo Metal, contextos, ANGLE, EGL/GLES, Vulkan, compilador de shaders, compositor, decodificação de vídeo, diagnóstico, texturas/buffers e apresentação) com estados independentes: `Dormant` → `Initializing` → `Active` → `Idle` → `Suspended` → `Released`, **e comprovar liberação física real de buffers/memória sob repouso e pressão sem thrashing durante uso contínuo**.

## Critérios de conclusão

- [x] Serviços sem interface não inicializam recursos gráficos desnecessários (`angle.rs` mantém `AngleProvider`/`ShaderCache` `Dormant` sem `b'D'`; sob `Critical`, `angle_display` não recebe `argv[2]` nem abre `graphics-programs`).
- [x] Orçamento de recursos (`effective_budget`) e `ComponentTable::apply_pressure` (`Warning`/`Critical`) nunca suspendem trabalho GPU `Active` nem `Presenter` (`1291/0/20`, `55/0/3`, `0.23.26+184`, `run-20261225-175900.dBo63Gvx`).
- [x] Prevenção de inicialização duplicada via `InitGate` (`AtomicU8` lock-free).
- [x] **Experimento QGK de 3 estratégias (`run-20261225-181345.7c7g1gzQ`, `pressure_level=2` Warning → `500 ms` ocioso; `1080×2400` + `1440×3200` + `600×1334` + `2,3 s` ocioso + retomada):**
  - `Legacy` (`malloc` retido): `4` allocs / `116` reuses, `27,5 MiB`, `4.837 minflt`, `676/144 ms` CPU, `BURST60 76,1 FPS (p99 25,10 ms)`, `idle_2.3s = 52,84 MiB (ml=27,48)`.
  - `Zephyr-eager` (controle refutado): `120` allocs / `0` reuses, `1.129,6 MiB`, `15.217 µs`, `75.267 minflt`, `673/230 ms` CPU (`+60%` kernel), `BURST60 70,4 FPS (-7,5%)`, `idle_2.3s = 27,00 MiB (ml=0)`.
  - **`Zephyr-adaptativo` (`--zephyr`, `mmap`/`munmap` + `poll` ocioso + pressão + shrink):** `7` allocs / `113` reuses (`94,2%`), `50,3 MiB`, `1.882 µs`, **`6.328 minflt (-91,6% vs eager)`**, **`658/146 ms` CPU**, **`BURST60 75,1 FPS (p99 16,76 ms)`**, **`VIDEO30 68,6 FPS`**, `idle_releases=1`, `shrink_releases=1`, **`idle_2.3s = 30,45 MiB (ml=0, -22,39 MiB / -42,4% vs Legacy)`**.
- [x] **Rastreio de propriedade do `Notes`:** `notes-angle.sample` (`pid 28294`) vs `math-angle.sample` (`pid 28222`) provou que `math` ficou `1609/1609` parado em `main`, enquanto `notes` continuou executando `swap → GL_ReadPixels → _MTLCommandBuffer waitUntilCompleted → AGXG15GFamilyTexture getBytes → TiledMemory::convertTiles2D<true>` em repouso, mantendo ativos o pool `AGXMetal` (`45,8 + 35,7 MiB`) e a 4ª `IOSurface` de `CAMetalLayer` (`9,9 MiB`, swapped).
- [x] **Diagnóstico `Gallery`/`F-Droid` (`0/5` em `Z00`):** `activity-49022294173b8fb23773ad7d59945a4c` (`Gallery`: `first_frame_ms=235,8 ms`, `permission prompt shown`, zero fatais) e `activity-33191efd2e9eb5c711a9791215b3e074` (`F-Droid`: `127` quadros apresentados, zero fatais).
- [x] Exposição da escolha **`Legacy` vs `Zephyr`** no Core, CLI (`aether display graphics [legacy|zephyr]`), Natural CLI (`aether show/set graphics engine`) e **Aether Settings → Display** redesenhado estilo macOS System Settings (`NSSegmentedControl` + prévia visual de monitor, `15/0` testes + release build).
