# Zephyr — Subsistema Gráfico Dinâmico do Aether (`Z00`)

> **Estado:** Em migração incremental (`Z00`, `Z01` e `Z02` core QGK/buffers concluídas em `0.23.28+186`; `Z04` em validação desde `0.23.29+187`, com o [contrato da IOSurface](../../tasks/212-zephyr-memoria-zero-copy.md#resultado-de-25122026), conforme [ADR 113](../decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental)).  
> **Decisão:** [ADR 113](../decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) · **Tarefas:** [AET-208](../../tasks/208-zephyr-auditoria-baseline.md) (`Z00`) .. [AET-219](../../tasks/219-zephyr-benchmarks.md) (`Z11`).  
> **Build de referência da auditoria:** `0.23.24+182` (`d677fc68`, branch `marco/m07.5`). **Último checkpoint:** `0.23.28+186`.

> **Referência:** [o que fazem GPU, driver, ANGLE, Vulkan e Metal](../research/pilha-grafica.md), com o inventário das APIs. [Do pedido de desenho até a tela](../research/caminho-grafico.md), com a avaliação da arquitetura atual e as propostas em ordem de prova. [Método de engenharia gráfica](../engineering/metodo-grafico.md), obrigatório em toda mudança.

> **Direção aprovada (26/12/2026):** o Zephyr é um motor gráfico próprio em Rust sobre Metal e QGK. A ordem das etapas está no [ADR 113](../decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) e o plano em [motor próprio](zephyr-motor-proprio.md). O ponto de integração de cada tecnologia está em [Zephyr por tecnologia](../research/zephyr-por-tecnologia.md). A ordem citada nos achados da `Z00`, abaixo, é histórica.

## 1. Arquitetura em camadas (alinhada ao `RULES.md`)

A migração do Zephyr respeita estritamente a direção de dependências de [RULES.md](../../RULES.md#direção-das-dependências):

| Camada | Caminho | Responsabilidade |
| --- | --- | --- |
| **Core (contratos)** | `src/core/contracts/graphics/` *(criado na Z01)* | Contratos mínimos (`GraphicsSession`, `GraphicsCapabilities`, `PresentationTarget`, `ResourceBudget`) sem `Box<dyn Trait>` nem locks no caminho quente. |
| **Core (composição/QGK)** | `src/core/app/graphics/` *(criado na Z01; hoje em `src/core/app/activity/angle.rs` e `presenter.rs`)* | Decisão de início, supervisão da sessão gráfica, política global de memória e pressão (QGK), pedidos de suspensão/retomada e seleção A/B. |
| **Zephyr** | `src/subsystems/zephyr/` *(criado na Z01, apenas módulos reais)* | Buffers/texturas, compilação e cache de shaders, composição dinâmica, frame scheduler, despacho dinâmico e frontends futuros (GLES/Vulkan). |
| **Android** | `src/subsystems/android/display/` | Contratos Android (`SurfaceFlinger`, `WindowManager`, `DisplayManager`, `VSync`, `WindowSession`, `scene_wire`, `fullscreen`). |
| **Plataforma macOS** | `src/platforms/macos/` | Acesso nativo a AppKit, Metal, `CAMetalLayer`, `IOSurface`, `CADisplayLink` e apresentador Swift (`android_window.swift`) / futuro Rust (`Z03`). |

## 2. Pipeline gráfico atual verificado na `Z00`

```mermaid
flowchart TD
    APP["App Android (HWUI / Skia / Impeller / SurfaceView)"]
    EGL["Driver EGL/GLES convidado<br/>tests/fixtures/egl_probe/display.c"]
    SOCK["Socket Unix<br/>OP_SWAP / OP_IMAGE_READ<br/>REPLY_LIMIT = 64 MiB + 4 B"]
    ANG["Processo angle_display (sandbox)<br/>tests/differential/host/angle_display.c<br/>ANGLE Metal PbufferSurface"]
    READ["glReadPixels(RGBA, UNSIGNED_BYTE)<br/>+ flip vertical 3x memcpy/linha<br/>(stall GPU -> CPU sincrono)"]
    AHB["ANativeWindow / AHardwareBuffer<br/>graphics_allocator.rs (64 MiB/buf, 512 bufs, 512 MiB)<br/>mapper.aether.so (stub AHardwareBuffer_lock)"]
    SF["SurfaceFlinger (Rust)<br/>surface_flinger.rs / presentation.rs / app_layers.rs<br/>cover() CPU scan + VSync logico 60 Hz"]
    SW["aether-window (Swift)<br/>src/platforms/macos/android_window.swift<br/>mmap PROT_READ + makeBuffer(bytesNoCopy)"]
    MTL["Metal compute kernel present_rgbx<br/>uchar4 -> float4 / 255.0f<br/>CAMetalLayer bgra8Unorm, framebufferOnly=false"]
    DISP["WindowServer / Apple GPU / Display"]

    APP --> EGL
    EGL --> SOCK
    SOCK --> ANG
    ANG --> READ
    READ --> SOCK
    SOCK --> AHB
    AHB --> SF
    SF --> SW
    SW --> MTL
    MTL --> DISP
```

## 3. Achados da auditoria estática (`0.23.24+182`)

Fatos verificados diretamente no código-fonte (distintos de medições dinâmicas e hipóteses):

### 3.1 Cópias, readbacks, conversões e memória

| Etapa / Arquivo | Evidência exata | Classificação |
| --- | --- | --- |
| Readback síncrono GPU→CPU em `OP_SWAP` | `tests/differential/host/angle_display.c:679-740`: `eglCreatePbufferSurface` (não `IOSurface`) + `gl.glReadPixels(0, y, w, h, GL_RGBA, GL_UNSIGNED_BYTE, pixels)` | **Fato (código)** — gargalo estrutural |
| Flip vertical em CPU por quadro | `tests/differential/host/angle_display.c:733-737`: loop `3× memcpy` por linha para inverter origem OpenGL → Android | **Fato (código)** — cópia redundante |
| Limite de resposta de `64 MiB` no socket | `tests/fixtures/egl_probe/wire.h:14`: `REPLY_LIMIT = (64 << 20) + 4` (para quadros até `4096×4096` RGBA) | **Fato (código)** — custo de transporte |
| Writeback síncrono de `EGLImage` | `tests/differential/host/angle_display.c:779-799` (`image_read`) e `tests/fixtures/egl_probe/display.c:338` (`OP_IMAGE_READ`): lê textura de volta para `AHardwareBuffer` em `glFlush`, cerca, swap ou exclusão | **Fato (código)** — stall GPU→CPU |
| Loop CPU de opacidade alpha | `tests/fixtures/egl_probe/display.c:1452-1453`: percorre todos os pixels gravando `out[...+3] = 0xff` quando `!EGL_ALPHA_SIZE` | **Fato (código)** — cópia/escrita CPU por pixel |
| Alocador/mapeador gráfico | `src/subsystems/android/graphics_allocator.rs:28-31,41`: `BUDGET = 512 MiB`, `MAX_OUTSTANDING = 512`, `MAX_SIZE = 64 MiB`, `USAGES = 0xb33` (CPU R/W + GPU sample/draw); `essentials/graphics/gen/nativewindow.c:13-14` (`AHardwareBuffer_lock/unlock` stubs no-op) | **Fato (código)** |
| Varredura e composição CPU no `SurfaceFlinger` | `src/subsystems/android/display/surface_flinger/app_layers.rs:179-194` (`cover()` lê todas as linhas via `pixels.read` para `Vec`) e `L160-200` (blending/amostragem em software) | **Fato (código)** — trabalho CPU |
| Hop `aether-window` → Metal | `src/platforms/macos/android_window.swift:1605-1615`: `mmap(PROT_READ, MAP_SHARED)` + `makeBuffer(bytesNoCopy: ..., options: .storageModeShared)` | **Fato (código)** — **zero-copy** neste hop |
| Kernel compute `present_rgbx` | `src/platforms/macos/android_window.swift:1206-1250`: lê `uchar4` de até 1 base + 1 panel + 6 overlays (`MTLBuffer`), converte para `float4 / 255.0f` e escreve em `texture2d<float, access::write>` | **Fato (código)** — conversão por pixel + `framebufferOnly = false` (`L1292`) |

### 3.2 Fences, sincronização e frame pacing (`60 Hz`)

| Item | Evidência exata | Classificação |
| --- | --- | --- |
| `EGL_KHR_fence_sync` síncrono | `tests/fixtures/egl_probe/display.c:1620-1650`: `create_sync` chama `glFinish()` imediatamente; `client_wait_sync` sempre retorna `EGL_CONDITION_SATISFIED_KHR` | **Fato (código)** — sem fence assíncrona real |
| Fences do `SurfaceFlinger` | `src/subsystems/android/display/surface_flinger.rs:1806,1813` e `presentation.rs:825`: `acquire fence = -1`, sem GPU fence | **Fato (código)** |
| `CompositorTiming` fixo em `60 Hz` | `src/subsystems/android/display/display.rs:112` (`refresh_hz: 60`), `surface_flinger.rs:1815-1816,1887` (`16_666_667`), `presentation.rs:828,834-835` (`max_acquired_buffers(60)`, `16_666_667`), `display_manager.rs:124` (`app vsync offset = 0`) | **Fato (código)** — cadência lógica fixa |
| `vsync.rs` lógico | `src/subsystems/android/display/vsync.rs`: cadência racional inteira (`Cadence { hz }`) evitando drift acumulado, BitTube `nysv` de `216 B`, sem ligação com `CADisplayLink` | **Fato (código)** |
| `displaySyncEnabled` (`AET-152` C11) | `src/platforms/macos/android_window.swift:1299,1354,1361`: `false` em janela (~10 ms vs 32–49 ms commit→glass), `true` em tela cheia; `CADisplayLink` usado apenas em `retryLink`/`warmLink` (`L503,510`) | **Fato (código)** — decisão validada no build 49 |

### 3.3 Shaders, inicialização sob demanda e processo `angle_display`

| Item | Evidência exata | Classificação |
| --- | --- | --- |
| Ativação preguiçosa da ANGLE | `src/core/app/activity/angle.rs:19-90`: espia primeiro byte `b'D'`, valida SHA-256 de `libEGL.dylib` e `libGLESv2.dylib` em paralelo (`std::thread::scope`), abre `graphics-programs` fora do volume do app e inicia `angle_display` selado (`QOS_CLASS_USER_INTERACTIVE`) | **Fato (código)** — porém disparado por **todo** app visual desde `AET-194`/`ADR 099` |
| Evicção do cache de programas | `tests/differential/host/angle_display.c:96-147`: `CACHE_ENTRY = 4 MiB`, `CACHE_TOTAL = 32 MiB`; quando `cache_used > 24 MiB` (`3/4`), apaga **todos** os arquivos de `graphics-programs/` | **Fato (código)** — falta política LRU/incremental |
| Uso real do cache no `HOME` pessoal (`25/12`) | `vlc`: 45 arquivos (`136,7 KiB`), `uptodown`: 23 (`71,3 KiB`), `filemanager`: 19 (`56,8 KiB`), `files`: 17 (`51,2 KiB`), `estrongs`: 13 (`37,7 KiB`), `clock`: 12 (`39,2 KiB`), `notes`: 5 (`14,2 KiB`), `zarchiver`: 0 | **Fato (medido)** |
| Vulkan | `src/subsystems/android/package/system_config.rs:568-569` é apenas fixture `#[cfg(test)]`. Em produção não há ICD/MoltenVK nem fixture Vulkan executável ([AET-035](../../tasks/035-graficos-vulkan.md)) | **Indisponível** (documentado) |

## 4. Comparativo histórico (pré-`angle_display` → `0.23.24+182`)

| Marco / Build | Mudança gráfica | Dados medidos registrados | Fonte |
| --- | --- | --- | --- |
| **Build 49** (`AET-152`, `18/12/2026`) | C11: `displaySyncEnabled = false` em janela, `true` em fullscreen | Commit→glass reduzido de `32–49 ms` para `~10 ms` em janela | [tasks/152](../../tasks/152-latencia-de-interacao.md#build-49--lote-1-apresentação), `engineering-log.md:2254` |
| **Builds 100 / 101** (`21/12/2026`, `4e972b66` / `accbc9bb`) | **Antes** de `angle_display` e `AET-194` (Canvas por software) | Calculator (`org.fossify.math`, 5+5 intercaladas, `Normal`): mediana **`2159,67 ms`** (`b100`) / **`2134,58 ms`** (`b101`), pico **`290,72` / `283,65 MiB`**, repouso **`256,18` / `248,68 MiB`**, encerramento **`80,37` / `81,89 ms`** | [evidências/043](../../tasks/evidencias/043/cli.md#calculator--builds-100-e-101-no-quickcore--21122026) |
| **`308d2a39`** (`AET-183`, `21–22/12/2026`, `b117`) | Introduz `angle_display` (Flutter Impeller sobre ANGLE Metal; `ADR 096`) | Apps por Canvas permanecem sem processo ANGLE; cache de programas reduz ligação Impeller (7–20 s a frio) | `git show 308d2a39`, [ADR 096](../decisions/decisoes.md#adr-096--egl-e-gles-do-aplicativo-sobre-angle) |
| **`ed2c47ed`** (`AET-194`, `23/12/2026`) | Liga renderizador original HWUI em **todas** as janelas (`ADR 099`) | Estimativa registrada: `+150–260 ms` na abertura, `~+25 MiB` em repouso; todo app visual abre `angle_display` | `git show ed2c47ed`, [ADR 099](../decisions/decisoes.md#adr-099--renderizador-original-em-vez-do-canvas-por-software) |
| **`0.22.15+154`** (`24/12/2026`) | Pós-`angle_display` + `AET-187`/`microG` (antes da `AET-206`) | Counter `1722–2136 ms` (`402/280 MiB`), Calculator `2203,8 ms` (`Warning`), Notes `3128,7 ms` (`angI=101,3 MiB`), VLC `7321,6 ms` (`917,5/359 MiB`), Uptodown `13493,2 ms` (`CLI pico=1469,9 MiB`, `1841,8/313 MiB`) | [tasks/206](../../tasks/206-recuperacao-desempenho.md) |
| **`0.22.18+157`** (`25/12/2026`) | QGK para dados (`ADR 111`) | Counter `2080,8 ms` (`355,6/192,3 MiB`), Calculator `2302,9 ms` (`380,5/200,0 MiB`), VLC `5231,7 ms` (`575,3/293,5 MiB`), Uptodown `3680,2 ms` (`480,7/304,0 MiB`) | [tasks/206](../../tasks/206-recuperacao-desempenho.md) |
| **`0.23.24+182`** (`25/12/2026`) | Fim das otimizações de heap da CLI (`AET-206`) | Uptodown: `T0→T8 = 3809,8 ms`, **`CLI = 11,03 MiB`**, **`aether (app) = 178,24 MiB`**, **`angle_display = 87,31 MiB` (pico `178,72 MiB`)**, **`aether-window = 41,64 MiB` (pico `76,03 MiB`)**, total `343,13 MiB` repouso / `481,69 MiB` pico | `target/profile/aet206-02324/bundle.json` |

> **Leitura estrutural:** na `0.23.24+182` (Uptodown), **`angle_display` + `aether-window` + `graphics-allocator` representam `130,86 MiB` (`38,1%`) da memória em repouso e `256,66 MiB` (`53,3%` do pico agregado de `481,69 MiB`)**, muito acima da CLI (`11,03 MiB`) e dos serviços (`servicemanager` `15,75 MiB`, `check-policy` `5,36 MiB`, `vold` `1,89 MiB`).

## 5. Baseline dinâmica `Z00` (`0.23.24+182`, `run-20261225-172308.WuvMZsq0`)

Coleta executada com `target/release/aether` **sem instrumentação** (`--bench --regime quickcore`, MacBook M3 8 GB, `AC Power 100%`, `lowpowermode=0`, tela desbloqueada, pressão inicial `Warning`) via [tools/profile/zephyr_z00.py](../../tools/profile/zephyr_z00.py). Mapa interativo offline gerado em `target/profile/zephyr-z00-map.html` (`z00-bundle.json` em `target/profile/zephyr-z00/`).

| App / Fixture | Série (`N`) | `T0→T8` med (min–max / p95) | Pico MiB | Repouso MiB | `angle_display` rep/pico | `aether-window` rep/pico | `gfx%` repouso | `CLI` MiB | `app/ART` MiB | `graphics-programs` |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| **Counter** (`personal`) | warm (`5/5`) | `2087,3 ms` (`1979,2–2662,4` / `2662,4`) | `362,5` | `192,7` | `48,8 / 141,2` | `38,5 / 73,8` | **`45,3%`** | `6,1` | `79,4` | `0 → 0` |
| **Fossify Calculator** (`personal`) | warm (`5/5`) | `2512,5 ms` (`2400,0–2582,6` / `2582,6`) | `376,8` | `204,6` | `54,1 / 141,7` | `40,5 / 75,9` | **`46,2%`** | `6,2` | `84,1` | `0 → 0` |
| **Fossify Notes** (`personal`) | warm (`5/5`) | `2481,7 ms` (`2448,4–2521,5` / `2521,5`) | `374,6` | `285,1` | **`96,5 / 143,3`** | **`74,8 / 75,9`** | **`60,1%`** | `6,2` | `87,1` | `5 → 5` (`14,2 KiB`) |
| **Material Files** (`personal`) | warm (`4/5`)* | `3651,8 ms` (`3383,1–3782,5` / `3782,5`) | `394,7` | `239,9` | `61,2 / 154,3` | `38,6 / 74,0` | **`41,6%`** | `8,3` | `110,1` | `17 → 17` (`51,2 KiB`) |
| **VLC 3.7.2** (`personal`) | warm (`5/5`) | `5500,5 ms` (`5246,5–5735,2` / `5735,2`) | `549,9` | `297,6` | `60,5 / 150,0` | `40,5 / 75,8` | **`33,9%`** | `8,0` | `168,7` | `45 → 45` (`136,7 KiB`) |
| **Uptodown** (`personal`) | warm (`5/5`) | `4015,1 ms` (`3805,8–4270,7` / `4270,7`) | `471,2` | `307,5` | `84,0 / 176,8` | `40,4 / 75,8` | **`40,5%`** | `10,4` | `153,6` | `23 → 23` (`71,3 KiB`) |
| **Flutter Mcsweepy** (`lab`) | cold (`1/1`) | **`11010,1 ms`** | `462,8` | `338,8` | **`173,2`** | `40,7` | **`63,1%`** | — | — | `0 → 59` (`295,7 KiB`) |
| **Flutter Mcsweepy** (`lab`) | warm (`4/4`) | **`3450,8 ms`** (`3397,2–3669,7` / `3669,7`) | `516,2` | `340,6` | **`172,7 / 264,8`** | `40,5 / 76,0` | **`62,6%`** | `6,5` | `101,2` | `59` (`295,7 KiB`) |
| **microG Services** (`lab`, ADR 104 padrão) | cold (`1/1`) | `18765,3 ms` | `617,5` | `381,4` | `49,5` | `40,6` | `23,6%` | — | — | `0 → 3` (`7,1 KiB`) |
| **microG Services** (`lab`, ADR 104 padrão) | warm (`2/2`) | `30078,4 ms` (`24715,8–35441,1`) | `561,3` | `392,3` | `49,1 / 138,0` | `40,3 / 75,1` | `22,8%` | `8,1` | `140,3` | `3` (`7,1 KiB`) |
| **Fossify Gallery** (`lab`) | `0/5` (`FAILED`) | — | — | — | — | — | — | — | — | `0 → 6` (`18,5 KiB`) |
| **F-Droid** (`lab`) | `0/5` (`FAILED`) | — | — | — | — | — | — | — | — | `0 → 6` (`14,1 KiB`) |
| **GLES / ANGLE selftest** (`host`) | `1/1` (`MEASURED`) | `94,98 ms` (`rc=0`) | — | — | — | — | — | — | — | `Apple M3, EGL 1.5` |
| **Vulkan fixture** | `0/0` (`UNAVAILABLE`) | — | — | — | — | — | — | — | — | Sem ICD / MoltenVK (`AET-035`/`AET-217`) |

- `*` **Falhas honestas preservadas na baseline:** `files` teve `1/5` falha transitória (`run 2/5 rc=3: run: invalid data`); `gallery` (`0/5`, `domínio: unexpected end of file; apresentador: timed out` após `last=7` quadros) e `fdroid` (`0/5`, `domínio: not connected; apresentador: o app saiu com a janela aberta` após até `3497` quadros) falharam no encerramento/fluxo sob `--bench` em `HOME` de laboratório limpo.
- **Achados dinâmicos decisivos para `Z01–Z08`:**
  1. **Flutter (Impeller GLES):** cache de shaders economiza **`-7,56 s` (`-68,7%`)** (`11,01 s` frio → `3,45 s` quente, `0 → 59` arquivos / `295,7 KiB`); **`angle_display` consome `172,7 MiB` repouso / `264,8 MiB` pico (`62,6%` com `aether-window`)**.
  2. **Fossify Notes (`aet206-02218b` `footprint` + `vmmap` + `Z00`):** `aether-window` fica fixo em **`74,8 MiB`** (vs `38–41 MiB` nos demais apps) e `angle_display` em **`96,5 MiB`** (`60,1%` do repouso!). **Causa exata medida:** `counter`, `math` e `notes` atingem pico semelhante (`angle_display` `143,5–143,7 MiB`, `aether-window` `75,7–86,3 MiB`), mas apenas `notes` **não libera** **`45,8 MiB` `Owned physical footprint (unmapped) (graphics)`** em `angle_display` (vs `3,9 MiB` em `counter`/`math`), **`35,7 MiB` unmapped graphics** em `aether-window` (vs `0 B`) e **`4 IOSurfaces = 31,4 MiB`** (vs `3 = 20,9 MiB`, com `9,9 MiB` em swap). Total extra gráfico = `+84,4 MiB` vs Counter (enquanto fora dos 2 processos gráficos a diferença é só `+8,4 MiB`).
  3. **Buffer residual `angle_display`:** `Malloc Large = 10,371,072 B` (`~9,89 MiB`, exatamente um quadro `1080×2400×4` + cabeçalho de `out_reserve`) permanece retido tanto em `math` quanto em `notes` porque `out_reserve()` (`angle_display.c:235-244`) cresce via `realloc` e nunca reduz/libera.
  4. **Heap Rust CLI (`0.23.24+182`, `alloc-profile` concluído para VLC):** **VLC** `total_alloc = 36,64 MiB` (`273.128` allocs, **`-97,1%` vs `0.22.17+156` `1.277,5 MiB`**), `peak_live = 2,59 MiB`, **`0,00 MiB` em `>= 1 MiB`**; **Uptodown** `67,35 MiB` (`546.209` allocs), `peak_live = 3,95 MiB`, `survivors = 0 B`. A CLI (`6,1–10,4 MiB`) deixou de ser o gargalo dominante; o foco agora é a pilha gráfica (`angle_display` + `aether-window` = `22,8%–62,6%` do repouso).
  5. **Projeção realista rumo a `100 MiB`:** mesmo reduzindo `ANGLE + Window` para `25 MiB` combinados, `Counter` ficaria em `~130,4 MiB`, `Calculator` `~135,0 MiB`, `Notes` `~138,8 MiB`, `Flutter` `~152,4 MiB` e `VLC` `~221,6 MiB`. Atingir `≤ 100 MiB` exigirá também atacar ART e serviços residentes em etapas posteriores.
  6. **Ordem de execução revisada (`ADR 113`):** `Z02` (QGK com liberação física real) → `Z04` (`IOSurface`/zero-copy/fences) → `Z06` (Frame Scheduler/VSync) → `Z03` (apresentador Rust A/B) → `Z05` (compositor) → `Z07` (HWUI/Skia Metal + LRU) → `Z08` (GLES próprio/ANGLE) → `Z09` (Vulkan).
  7. **Pré-ANGLE vs Pós-ANGLE (Calculator `org.fossify.math`):** `2134,6–2159,7 ms` (`248,7–256,2 MiB` repouso, `Normal`) nos builds `100/101` → `2512,5 ms` (`204,6 MiB` repouso sob `Warning`, `angle_display=54,1 MiB` + `aether-window=40,5 MiB`). **Nota:** nova coleta em pressão `Normal` continua necessária para separar efeitos do macOS.

## 6. Escopo de proveniência

- **`EXACT`:** contadores `alloc-profile` Rust, `CLOCK_UPTIME_RAW` (`--bench`), `graphics-programs` em disco, `REPLY_LIMIT`/constantes verificadas em fonte.
- **`SAMPLED`:** `sample` 1 ms, `startup::memory` 100 ms, snapshots pontuais `vmmap`/`footprint`/`heap`.
- **`ESTIMATED`:** `PROC_PIDREGIONINFO` de memória compartilhada e atribuição de quarentena `Malloc Large (empty)`.
- **`UNAVAILABLE`:** Vulkan WSI/MoltenVK (sem backend nem fixture executável), `frame_time` de scan-out físico sem equipamento externo, telemetria GPU de contadores Metal privados não expostos sem Instruments.

## 7. Reversão e segurança

Cada estágio `Z01–Z11` mantém reversão isolada (commits pequenos, seleção A/B para apresentador Swift/Rust, `Legacy | Zephyr` no Core/CLI/Settings e ANGLE/frontend próprio) sem enfraquecer sandbox, `W^X`, verificação de digests ou isolamento por aplicativo.

## 8. Evolução pós-`Z00` e damage tracking planejado (`Z05`)

- **`Z01` (`0.23.25+183`, [AET-209](../../tasks/209-zephyr-fundacao-core.md)):** contratos mínimos em `src/core/contracts/graphics.rs`, composição em `src/core/app/graphics.rs` e `src/subsystems/zephyr/` sem `Box<dyn Trait>`, locks ou heap no caminho quente (`1288/0/20`, `55/0/3`).
- **`Z02` (`0.23.26+184` → `0.23.28+186`, [AET-210](../../tasks/210-zephyr-qgk-ciclo-vida.md)):**
  - Estados independentes QGK (`Dormant..Released`), `InitGate` lock-free, `effective_budget` e `ComponentTable::apply_pressure` (nunca suspende trabalho GPU `Active` nem `Presenter`).
  - Seletor `Legacy | Zephyr` no Core, CLI (`aether display graphics`), Natural CLI e **Aether Settings → Display** estilo macOS System Settings (`0.23.27+185`, `15/0`).
  - **Fonte única de verdade (`0.23.28+186`):** `RetentionPolicy` (`DEFAULT_RETENTION = 2500,1500,250,8,65536`) enviada uma vez no spawn via `--zephyr=N,W,C,STREAK,THRESH` (zero IPC por frame, zero constantes duplicadas em `angle_display.c`, `bare --zephyr` e valores inválidos → `rc=7`).
  - **Isolamento causal (`run-20261225-182500.1725aFGr`):** `free()` em `malloc` não devolve `Malloc Large` (`46,25 → 46,25 MiB`, `ml=9,89 MiB`); `munmap()` em `mmap` devolve imediatamente (`46,22 → 36,31 MiB`, `ml=0,00`, `-9,91 MiB`); `shrink_streak` ignora respostas pequenas intercaladas (`OP_glGetError`) e encolhe (`shrink_releases=1`, `idle=39,70–39,92 MiB` vs `66,94–67,25 MiB` `Legacy`, `-40,7%`); `Editor.Blink` (`500 ms`) mantém `reuses=5` sem thrashing e libera após `2,7 s` ocioso (`41,66 → 31,77 MiB`).
  - **Causa raiz do `Notes` e marcas `SurfaceFlinger` (`run-20261225-181925.FC5JLcwH` + `run-20261225-182629.PmQw2a9n`):** `MyEditText` recebe foco (`Editor.Blink` `500 ms`, colidia com o timeout anterior de `500 ms` elevado agora para `1500 ms`). `sf_own_us` = `0,92 ms` (`Notes`) e `1,35 ms` (`Math`); `wait_app_us` = `1777,1 ms` / `1617,3 ms`; `wait_presenter_us` = `96,5 ms` / `67,6 ms`. `AETHER_TRACE_DAMAGE=1` revelou `46× rect=[0,0,600,1334]` porque `display.c:1111-1113` não expõe `EGL_KHR_partial_update` nem `EGL_KHR_swap_buffers_with_damage`.
  - **Apps reais e multi-app simultâneo (`run-20261225-183038.dmln2b6o`, `run-20261225-183130.2rEZRNM5`, `pressure_level=1`, `HOME` de laboratório isolado, `HOME` pessoal intacto em `legacy`):** `Notes` manteve `reuses=42`/`idle_releases=0`/`alloc_us=4 µs` (sem thrashing sob `Editor.Blink` `500 ms`, `79,97 MiB` simultâneo); `Math` teve `reuses=7`/`idle_releases=1`, caindo para **`31,64 MiB` (`ml=0`, `-22,5 MiB` / `-41,5%` vs `Z00` `Legacy` `54,1 MiB`)**.
  - **Contrato de orientação `OP_SWAP`:** `wire.h:34` exige `rows from top to bottom` (`display.c:1443`, `AHardwareBuffer`, `app_layers.rs`, `PixelCopy`, `gles_stream.c`); eliminação do flip vertical de CPU pertence à `Z04` (`IOSurface` + UV/transform no apresentador Metal).
- **`Z06`, lote 1 (`0.23.34+192`, [AET-214](../../tasks/214-zephyr-frame-scheduler.md)):** até dois quadros no Metal e um na janela, só em janela simples e só com IOSurface. O aviso `1 << 61 | serial` diz que a GPU terminou o quadro e não vale como recibo. Os recibos seguem em ordem e exigem exibição positiva. O ganho só existe quando a tela leva dois pulsos ou mais ([evidências](../../tasks/evidencias/214/README.md)).
- **`Z06`, lote 2 (`0.23.35+193`):** o SurfaceFlinger mede os quadros enviados sozinhos e só usa a fila quando 26 dos últimos 32 passam de 25 ms. Fora disso, um por vez. A ideia de ligar a grade do VSync ao monitor foi testada e refutada.
- **Damage tracking ponta a ponta planejado (`Z05`, [AET-213](../../tasks/213-zephyr-compositor.md)):**
  - HWUI/EGL (`EGL_EXT_buffer_age`, `EGL_KHR_partial_update`, `EGL_KHR_swap_buffers_with_damage`) → ring buffer histórico por slot de swapchain → `SurfaceFlinger` (`scene_wire/drawing.rs:219`) → invalidação parcial no compositor/Metal (render pass/scissor ou compute restrito a dirty rects) → fallback integral seguro (`age == 0`, resize, escala/rotação/monitor, perda de contexto, retângulos inválidos/overflow, overlays alterados) → métricas de `%` área danificada, pixels efetivamente processados, bytes transferidos e distribuição de `buffer age`.
