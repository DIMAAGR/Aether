# AET-210 — Zephyr Z02: ciclo de vida gráfico integrado ao QGK

**Estado:** Concluída em `25/12/2026` no recorte QGK/buffers (`0.23.28+186`: fonte única `RetentionPolicy`, `shrink_streak`, integridade no reuso, isolamento 5-way + `malloc` vs `mmap` + `Editor.Blink` `500 ms`, marcas `SurfaceFlinger`, repetibilidade `Notes`/`Math` e execução simultânea multi-app verificados; follow-ups de `Notes` sem foco/minimizada e ativação por componente de `Z03–Z09` permanecem abertos abaixo).  
**Trilha:** Zephyr (`Z02`, prioridade 1 no [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental)) · **Depende de:** [AET-209](209-zephyr-fundacao-core.md) · **Próxima etapa:** [AET-212](212-zephyr-memoria-zero-copy.md) (`Z04`).

## Objetivo

Aplicar os princípios reais do QGK ao subsistema gráfico com ciclo de vida independente (`Dormant` → `Initializing` → `Active` → `Idle` → `Suspended` → `Released`), **alocando apenas quando necessário, reutilizando enquanto houver demanda e liberando fisicamente quando a retenção deixar de ser vantajosa** — sem thrashing em renderização contínua nem duplicação de políticas entre Rust e C.

## Checklist de implementação

- [x] Estados independentes (`Dormant`, `Initializing`, `Active`, `Idle`, `Suspended`, `Released`), `LifecycleState::from_u8` e `InitGate` (`AtomicU8` lock-free, previne inicialização duplicada sob concorrência).
- [x] `ComponentTable::apply_pressure` (`Warning`/`Critical`) e `effective_budget` preservando `max_buffer_bytes = 64 MiB` e nunca destruindo/suspendendo trabalho GPU `Active` nem `Presenter`.
- [x] Serviços sem interface não inicializam recursos gráficos desnecessários (`angle.rs` mantém `AngleProvider`/`ShaderCache` `Dormant` sem `b'D'`; sob `Critical`, `angle_display` não recebe `argv[2]` nem abre `graphics-programs`).
- [x] Seletor **`Legacy` vs `Zephyr`** em Core (`GraphicsEngine`, `display.rs`), CLI (`aether display graphics [legacy|zephyr]`), Natural CLI (`show/set display graphics` / `graphics engine`) e **Aether Settings → Display** redesenhado no estilo macOS System Settings (`NSSegmentedControl` + prévia de monitor + escala horizontal).
- [x] **Fonte única de verdade da política QGK (`0.23.28+186`):** `RetentionPolicy` em `src/core/contracts/graphics.rs` + `DEFAULT_RETENTION` (`Normal=2500 ms`, `Warning=1500 ms`, `Critical=250 ms`, `shrink_streak=8`, `mapped_threshold=64 KiB`) em `src/subsystems/zephyr/runtime.rs`, enviada **uma vez no spawn** via `zephyr_angle_arg()` → `--zephyr=N,W,C,STREAK,THRESH` (zero IPC por frame, zero limiares duplicados em `angle_display.c`).
- [x] Política adaptativa de buffers grandes em `tests/differential/host/angle_display.c`: `mmap`/`munmap` acima de `mapped_threshold`, liberação por inatividade via `poll()` respeitando pressão do host e encolhimento após `shrink_streak` solicitações grandes com `cap > 2×need`.
- [x] Correção de `shrink_streak` (`0.23.28+186`): atualizado **apenas** quando `is_large`, impedindo que respostas pequenas intercaladas (ex.: `OP_glGetError`, 4 B) reiniciem a contagem.
- [x] Integridade integral de bytes no reuso (`0.23.28+186`): `out_zeroed` + `out_reserve_full` restrito aos únicos 2 chamadores que sobrescrevem 100% dos bytes (`swap()` e `image_read()`, com `memset(o + 4, 0, size)` em falha de `read_rows`); demais 7 chamadores sempre recebem bytes zerados (`out_reserve`).
- [x] Instrumentação `--stats` (incluindo `flip_ns`/`flip_us`), `AETHER_TRACE_DAMAGE=1` em `scene_wire/drawing.rs` e marcas individuais de startup do `SurfaceFlinger` (`surfaceflinger: startup_first_frame total_us=... wait_app_us=... sf_own_us=... wait_presenter_us=...`) em `surface_flinger.rs` / `presentation.rs`.
- [x] `DEFAULT_RETENTION.idle_warning_ms` elevado de `500 ms` para `1500 ms` para eliminar colisão de cadência com o timer legítimo `Editor.Blink` (`500 ms`) do Android.
- [ ] Ativação sob demanda independente dos demais subsistemas (compositor dinâmico, decodificação de vídeo, diagnóstico, Vulkan, biblioteca de pipelines, texturas/apresentação) — progride incrementalmente em `Z03–Z09`.
- [ ] Expor ajustes adicionais de retenção/orçamento no `Aether Settings` (seção `Z10` / `AET-218`) quando demonstrada necessidade para o usuário final.

## Evidências e checklist de validação

- [x] `0.23.26+184` (`run-20261225-175900.dBo63Gvx`): `1291/0/20` `--lib --features keystore`, `55/0/3` dashboard, `check --no-default-features`.
- [x] `0.23.27+185` (`run-20261225-180639.BbzuAYt7`, `run-20261225-180745.y5Fmpv5k`, `run-20261225-180942.NbAI2eOx`): `1292/0/20` `--lib`, `6/6` Natural CLI, `55/0/3` dashboard, `15/0` `aether-settings` (`789 KiB`), roundtrip CLI + controles negativos `rc=0`.
- [x] **Experimento 3 estratégias (`run-20261225-181345.7c7g1gzQ`, `pressure_level=2` Warning → `500 ms`):**
  - `Legacy` (`malloc` retido): `4` allocs / `116` reuses, `27,5 MiB`, `4.837 minflt`, `676/144 ms` CPU, `BURST60 76,1 FPS (p99 25,10 ms)`, `idle_2.3s = 52,84 MiB (ml=27,48)`.
  - `Zephyr-eager` (refutado): `120` allocs / `0` reuses, `1.129,6 MiB`, `15.217 µs`, `75.267 minflt`, `673/230 ms` CPU (`+60%` kernel), `BURST60 70,4 FPS (-7,5%)`, `idle_2.3s = 27,00 MiB (ml=0)`.
  - `Zephyr-adaptativo`: `7` allocs / `113` reuses (`94,2%`), `50,3 MiB`, `1.882 µs`, `6.328 minflt (-91,6% vs eager)`, `658/146 ms` CPU, `BURST60 75,1 FPS (p99 16,76 ms)`, `VIDEO30 68,6 FPS`, `idle_releases=1`, `shrink_releases=1`, `idle_2.3s = 30,45 MiB (ml=0, -22,39 MiB / -42,4% vs Legacy)`.
- [x] **Isolamento causal 5-way + `malloc` vs `mmap` + `OP_glGetError` intercalado + `Editor.Blink` `500 ms` (`0.23.28+186`, `run-20261225-182500.1725aFGr`, `pressure_level=1` Normal, `loadavg=11.21` por build concorrente):**
  - Controles negativos de política: `bare_zephyr_rc=7`, `bad_policy_rc=7`, `bad_streak_rc=7`, `bad_thresh_rc=7`.
  - Integridade de bytes no reuso: `1080×2400` vermelho → azul byte-a-byte (0 bytes vermelhos residuais) + `OP_glGetError` (`out_reserve(4)`) = `0`.
  - `LEGACY-MEMSET` / `LEGACY-NOMEMSET`: `post=66,94 / 67,27 MiB (ml=27,48)`, `idle=66,94 / 67,25 MiB (ml=27,48)`, `shrink_releases=0`, `idle_releases=0`.
  - `ZEPHYR-MMAP-MEMSET` / `ZEPHYR-MMAP-NOMEMSET`: `allocs=5`, `reuses=52`, **`shrink_releases=1` mesmo com `OP_glGetError` intercalado após cada quadro `600×1334`**, `idle_releases=1`, `post=42,77 / 42,99 MiB (ml=0,00)`, **`idle=39,70 / 39,92 MiB (ml=0,00, -27,24/-27,33 MiB / -40,7% vs Legacy)`**.
  - `ZEPHYR-EAGER`: `allocs=68`, `alloc_bytes=523.044.008 B (498,8 MiB)`, `reuses=0`, `minflt=34.238 (8,0× vs adaptativo)`.
  - Isolamento `malloc` vs `mmap` (`1080×2400` sem resize): `MALLOC-NOMEMSET-1080` (`idle_releases=1` via `free()`): `46,25 → 46,25 MiB (ml=9,89, 0 B devolvidos)`; `MMAP-NOMEMSET-1080` (`idle_releases=1` via `munmap()`): `46,22 → 36,31 MiB (ml=0,00, -9,91 MiB devolvidos)`.
  - Cadência `Editor.Blink` `500 ms` com `DEFAULT_RETENTION=2500,1500,250,8,65536`: 6 quadros espaçados de `500 ms` → `reuses=5`, `blinking=41,66 MiB (ml=0)`; após `2,7 s` ocioso → `idle_releases=1`, `31,77 MiB (ml=0, -9,89 MiB)`.
  - *Nota honesta de dispersão:* devido a `loadavg=11.21`, tempos de burst/CPU (`flip_us`/`fps`) dessa execução não devem ser usados para comparar velocidade entre `MEMSET` e `NOMEMSET`; os contadores e footprints são determinísticos.
- [x] **Build e suíte `0.23.28+186` (`run-20261225-182238.Lf2HOpjV`):** `1292/0/20` `--lib --features keystore`, `6/0/3` `natural::`, `check --no-default-features`, release `aether 0.23.28 (build 186)` + `aether-dashboard`.
- [x] **Rastreio de propriedade e causa raiz do `Notes`:**
  - `notes-angle.sample` (`pid 28294`) vs `math-angle.sample` (`pid 28222`): `math` parado `1609/1609` em `main`; `notes` em loop `swap → GL_ReadPixels → _MTLCommandBuffer waitUntilCompleted → AGXG15GFamilyTexture getBytes → TiledMemory::convertTiles2D<true>`, retendo pool `AGXMetal` (`45,8 + 35,7 MiB`) e 4ª `IOSurface` de `CAMetalLayer` (`9,9 MiB`, swapped).
  - `run-20261225-181925.FC5JLcwH`: `MyEditText` recebe foco (`showSoftInput()`); `Editor.Blink` (`483,34/500,00/516,67 ms`, 43 frames / 12 s, `receipt_to_display_ms = 38,90 ms` vs `math` 8 frames / `20,86 ms`).
  - `run-20261225-182629.PmQw2a9n` (`Legacy` `0.23.28+186`, `pressure_level=1`, `600×1334`):
    - **`SurfaceFlinger` startup:** `Notes` `total=1874,5 ms` (`wait_app=1777,1 ms`, **`sf_own=0,92 ms`**, `wait_presenter=96,5 ms`); `Math` `total=1686,2 ms` (`wait_app=1617,3 ms`, **`sf_own=1,35 ms`**, `wait_presenter=67,6 ms`).
    - **`damage` real:** `Notes` `46× rect=[0,0,600,1334]`, `Math` `7× rect=[0,0,600,1334]` (pois `tests/fixtures/egl_probe/display.c:1111-1113` não expõe `EGL_KHR_partial_update` nem `EGL_KHR_swap_buffers_with_damage`).
    - **`ANGLE_STATS`:** `Notes` `flip_us=21.878 µs`, `utime=217 ms`, `stime=99 ms`; `Math` `flip_us=700 µs`, `utime=22 ms`, `stime=12 ms`.
- [x] **Auditoria do contrato de orientação de `OP_SWAP`:** `wire.h:34` define `rows from top to bottom`, consumido por `display.c:1443` → `AHardwareBuffer` → `SurfaceFlinger` (`app_layers.rs`), `PixelCopy` e `gles_stream.c`. Não remover o flip de CPU em `swap()` isoladamente sem sinalização de orientação por camada ou avanço para `Z04`.
- [x] **Diagnóstico `Gallery`/`F-Droid` (`0/5` em `Z00`):** `run-20261225-181512.f6hDlMHd` — `Gallery` (`first_frame_ms=235,8 ms`, `permission prompt shown`, zero fatais) e `F-Droid` (`127` quadros apresentados, `permission prompt shown`, zero fatais).
- [x] **Repetibilidade em apps reais (`0.23.28+186`, `run-20261225-183038.dmln2b6o`, `HOME` de laboratório isolado, `HOME` pessoal intacto em `legacy`, `pressure_level=1`, `loadavg=6.80`):**
  - `org.fossify.notes` (`Zephyr` `mode=2`, link frio `329 ms`): `allocs=5`, **`reuses=42`**, **`idle_releases=0`**, `shrink_releases=0`, **`alloc_us=4 µs`**, `minflt=1021` (vs `Legacy` `1011`), `flip_us=15.823 µs` (vs `21.878 µs`), `utime=200 ms`, `stime=76 ms`; `startup_first_frame total=2370,5 ms` (`wait_app=2266,9 ms`, **`sf_own=1,24 ms`**, `wait_presenter=102,4 ms`); `damage`: `43× [0,0,600,1334]`. Zero thrashing durante `Editor.Blink` `500 ms`.
  - `org.fossify.math` (`Zephyr` `mode=2`, link quente `2 ms`): `allocs=6`, **`reuses=7`**, **`idle_releases=1`**, `shrink_releases=0`, `alloc_us=43 µs`, `minflt=1083` (vs `Legacy` `1073`), `flip_us=813 µs`, `utime=23 ms`, `stime=13 ms`; `startup_first_frame total=1659,2 ms` (`wait_app=1581,0 ms`, **`sf_own=1,07 ms`**, `wait_presenter=77,1 ms`). Libera `munmap()` assim que fica realmente ocioso.
- [x] **Multi-app simultâneo (`0.23.28+186`, `run-20261225-183130.2rEZRNM5`, `pressure_level=1`, `loadavg=3.92`, `both_rc=0`, lab limpo):** `Notes` (`activity-0b2c2a8815b405e67cf38be11a1aebfd`: `reuses=38`, `idle_releases=0`, `alloc_us=5 µs`, `phys_footprint=79,97 MiB` / `83.854.056 B`, `ml=0`) e `Math` (`activity-2ce13b7e2d6650a4c10424b4f1292c05`: `reuses=7`, **`idle_releases=1`**, **`phys_footprint=31,64 MiB` / `33.178.344 B`**, **`ml=0`**, `-22,5 MiB` / `-41,5%` vs `Z00` `Legacy` `54,1 MiB`) em execução paralela independente.
- [ ] Follow-up: comparativo `Notes` sem foco, minimizada e parcialmente oculta (acompanhado junto à `Z05`/`Z06`, sem congelar apps nem descartar callbacks legítimos).
- [ ] Follow-up: multi-app simultâneo sob pressão artificial/real `Warning`/`Critical` e custo da ativação tardia em host `Normal` com `loadavg` baixo (`Z11`).
