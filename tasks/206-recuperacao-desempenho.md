# AET-206 — Campanha de investigação e recuperação de desempenho

**Estado** · Concluída para a entrega `0.22.18+157` (pendentes M00 no fechamento do marco e decisões arquiteturais de `angle_display`/Zygote/split de binários) · marco M07.5 · iniciada em 24/12/2026 sobre `06e84e2e` (`0.22.15+154`).

**Relacionadas** · [AET-043](043-bench-sessao.md), [AET-187](187-ecossistema-google.md), [AET-194](194-renderizador-original.md), [AET-200](200-servicos-entre-apps.md), [AET-204](204-rede-dos-apps.md), [AET-205](205-instalacao-por-terceiros.md), [quadro](README.md).

## Fase 1 — Auditoria da instrumentação

- **[bench_microg_02215.py](evidencias/187/bench_microg_02215.py):** **inválido como medida de abertura**. Usava a duração total de `subprocess.run(..., capture_output=True)`, somando `--hold 3`, encerramento, destruição da janela, `stderr` herdado de vizinho detached e espera `ARRIVAL = 60 s` (gerando 8,16 s no Material Files e ~76 s com microG parado).
- **[startup.rs](../src/core/app/activity/startup.rs) (`aether run --bench`):** instrumento válido para `T0→T8` (relógio monotônico Darwin até `Metal presentedTime`), separando 9 fases + `shutdown_ns`, memória por processo, FDs e `host_memory` (antes/depois). Não inclui `--hold`, repouso de 10 s nem encerramento. Limites: ainda não captura `T9` (interativo) nem `phys_footprint` no instante exato de cada fase.

## Fase 2 — Investigação histórica (mesmo instrumento `--bench`)

| App | Histórico | `0.22.15+154` (hoje) | Condição do host |
| --- | --- | --- | --- |
| Counter (`dev.aether.probes.counter`) | `1985 ms` (22/12, `a99988ad`); `2332 ms` / `224 MiB` pico (b116) | **`1722–2136 ms`** (`Normal`, `nol`/`withl`, `run-20261224-235004.Eo1SlPYb`); **`402 MiB` pico / `280 MiB` repouso** | `Normal` (`angle_display` +141 MiB) |
| Calculator (`org.fossify.math`) | `2080–2160 ms` / `283–302 MiB` pico (b100, `Normal`, `run-20261221-123519.nu3cQaN5`) | **`2203,8 ms`** (`math2`, cache quente, `swap=0`, `Warning`); `2720 ms` (`math1`); `3655 ms` (1ª fria); **`360–380 MiB` pico** | `Warning` (`angle_display` +142 MiB) |
| Fossify Notes (`org.fossify.notes`) | — | **`3128,7 ms`** (`prep=1257,8 ms`, `pico=426,0 MiB`, `angI=101,3 MiB`) | `Warning` |
| Material Files (`me.zhanghai.android.files`) | — | **`5048,6 ms`** (`prep=1691,1 ms`, `finA=1379,2 ms`, `CLI pico=203,2 MiB`, `pico=469,3 MiB`) | `Warning` |
| VLC (`org.videolan.vlc`) | — | **`7321,6 ms`** (`prep=3201,0 ms`, `art=1877,8 ms`, `CLI pico=426,6 MiB`, `app=390,4 MiB`, `pico=917,5 MiB`) | `Warning` |
| Uptodown (`com.uptodown`) | — | **`13493,2 ms`** (`prep=1610,2 ms`, **`finA=7308,6 ms`**, `a2fr=1797,6 ms`, `f2mt=1325,4 ms`, **`CLI pico=1469,9 MiB`**, `pico=1841,8 MiB`, `+492 MiB swapout`) | `Warning` |
| microG (`com.google.android.gms`, lab) | — | **`13905–14040 ms`** (`prep=5333–5762 ms`, `svcs=1718–1726 ms`, `art=2529–2750 ms`, `a2fr=3262–3613 ms`, **`CLI pico=607,8 MiB`**, `app=412,4 MiB`, `pico=1047–1300 MiB`, `1916 FDs`) | `Normal` |

Evidências: `run-20261224-234310.tTBKIxB2`, `run-20261224-234602.VaRaAwhX` e `run-20261224-235004.Eo1SlPYb`.

## Fase 3 — Auditoria estrutural e memória 4 KiB / 16 KiB

- **Carregador 4/16 KiB (`probe.apk`):** sem regressão. Controle isolado (`true` vs `--version` vs `probe`):
  - `/usr/bin/true`: RSS `0,94 MiB`, `peak_fp` `1,00 MiB`, `8,9 M` insns.
  - `release --version`: RSS `6,14 MiB`, `peak_fp` `1,83 MiB`, `53,0 M` insns (18 dylibs: `CryptoKit`, `Security`, `CoreGraphics`, `libsqlite3`, `libswiftCore`, `libswiftFoundation` + 7 weak `libswift*`).
  - `release probe`: RSS `7,41 MiB`, `peak_fp` `1,88 MiB` (**`+0,05 MiB` real** sobre `--version`).
  - `debug --version`: RSS `7,45 MiB`, `peak_fp` `2,19 MiB` vs `debug probe`: RSS `11,27 MiB`, `peak_fp` `2,25 MiB` (**`+0,06 MiB` real**).
- **Causa #1 de latência e memória em apps externos (`AET-205` + `AET-200` + `signature.rs`):** `signature::verify_snapshot` spawna `/usr/bin/java -Xmx768m --class-path apksigner.jar VerifyApk.java` em **toda** abertura de APK externo e **para cada um dos 11 apps instalados** em `Neighbors::visible_packages()` (`QUERY_ALL_PACKAGES` no Uptodown: `finA=7308 ms`, `CLI pico=1469,9 MiB`, `+492 MiB swapout`). Além disso, `neighbors::permissions()` chama `container::stored()` descartando os bytes (`let (directory, _) = ...`) só para ler `permissions-v1` (200 B), e o mesmo APK sofre de 5 a 8 SHA-256 completos numa única abertura.
- **Causa #2 de memória (`AET-194`, `ed2c47ed`):** `angle_display` adiciona `+141–158 MiB` no pico (`49–101 MiB` em repouso) em todos os apps, leva `463–717 ms` ligando shaders a frio (vs `8–43 ms` com `graphics-programs` quente) e re-hasheia `libEGL.dylib` + `libGLESv2.dylib` (`14,08 MiB`) em série em `angle::acquire()`.
- **Causa #3 (`AET-204`, `2f5fed03`):** `add_trusted_roots()` re-parseia `/etc/ssl/cert.pem`, calcula 128 MD5 + 128 SHA-256 e grava 128 arquivos `.0` novos em toda abertura com `INTERNET` (`+170–189 FDs` totais).
- **Causa #4 (binário monolítico):** 6 processos `aether` por sessão pagam inicialização de `CryptoKit`/`Security`/`CoreGraphics`/`SQLite`/`SwiftFoundation`.

## Fase 5 — Tabela de oportunidades e plano de entrega

| Prioridade | Gargalo | Origem | Ganho potencial | Risco | Reversão | Teste |
| --- | --- | --- | --- | --- | --- | --- |
| **P0-A** | `neighbors::permissions()` usa `container::stored()` descartando bytes | `da3fbc36` / `4a6b3578` | até 200 MB e 200–400 ms/vizinho | Baixíssimo | `git revert` | `neighbors` + `--bench` |
| **P0-B** | `signature::verify_bytes` sem cache verificado por `(APKSIG, apk_sha256)` → 1 a 12 JVMs `-Xmx768m` por abertura | `signature.rs` + `c503690c` | **~1–7 s** e **~0,5–1,2 GiB** no Uptodown/VLC/microG | Baixo (re-hash real dos bytes sempre; cache `0600` privado vinculado ao `APKSIG`, fora do sandbox do app) | `git revert` | Negativos de cache adulterado/symlink/`APKSIG` + `--bench` |
| **P0-C** | SHA-256 duplicado no mesmo lançamento (`signature.rs` recalcula `sha256_hex(bytes)` mesmo com digest já verificado) | `signature.rs` | ~50–150 ms no VLC/microG | Baixo | `git revert` | `signature::tests` + `--bench` |
| **P1-A** | `angle::acquire()` verifica `libEGL.dylib` + `libGLESv2.dylib` (14,08 MiB) em série | `ed2c47ed` | ~20–50 ms | Baixo | `git revert` | `angle::tests` + `--bench` |
| **P1-B** | `add_trusted_roots()` regrava 128 `.0` a cada abertura com `INTERNET` | `2f5fed03` | ~30–100 ms | Baixo | `git revert` | `certificates::tests` + TLS real |
| **P1-C** | `angle_display` `+141–158 MiB` pico e `463–717 ms` a frio | `ed2c47ed` | A medir após P0 | Médio | ADR 099 | Render Probe |
| **P2** | Binário `aether` linkando `CryptoKit`/`Swift`/`Security`/`CoreGraphics`/`SQLite` | `27cdcbb0`, `e0ab9f6e`, `23dca4c8` | ~25–30 MiB RSS × 6 processos | Alto | Split de binários | M00 + `otool -L` |
| **P3** | `microG` ART sem Zygote + `:ui` dobrando `Artifact::open_all` (`1916 FDs`) | Arquitetura | Grande (M08/M09) | Alto | ADR próprio | — |
| **P4** | `background-session` `ARRIVAL=60s` se chamador fecha antes de `_ANB` | `da3fbc36` | Evitar vida ociosa de 60 s | Baixo/Médio | `git revert` | `neighbors::tests` |

**Lote entregue `0.22.16+155` (PATCH):** P0-A (`neighbors::permissions()` via `container::located`), P0-B (cache privado `apksig-v1` com modo `0600`/`0700`, `O_NOFOLLOW`, vínculo a `APKSIG` + `sha256` + `KIND=verified|storage-v1`, fora do sandbox do app), P0-C (reuso de digest SHA-256 em `signature`/`inspection`/`signing`/`doctor`/`admission_check`/`container`/`external`/`visual`, e `manifest_from_bytes` em `neighbors`), e P1-A (`angle::acquire()` em paralelo via `std::thread::scope`). Release `run-20261224-235758.i8ASaLh7` (`30/30` testes direcionados aprovados, zero novos avisos). Matriz frio/quente `run-20261224-235957.PcF5jl3x`.

**Lote entregue `0.22.17+156` (PATCH — intervenção de memória e mapa dinâmico):** `system_profile::platform_manifest()` em `OnceLock`, `platform_apk()` pré-alocado com `Vec::with_capacity(len)` (elimina dobramento `32→64 MiB`), `system_profile::resolve_optional_libraries_cached()` retendo apenas nomes de bibliotecas (`<1 KiB`) após validação única dos 13 APKs (~120 MiB descartados imediatamente), e `drop(bytes)` em `regime::quickcore` após `signing_info`. Release `run-20261225-001338.jiqNA94g`. Limpeza de armazenamento: `target/debug/incremental` (`~11 GiB`) + 4 diretórios `activity-*` não referenciados → **`13 GiB` livres** em `/System/Volumes/Data`.

## Resultados verificados — `0.22.15+154` → `0.22.16+155` → `0.22.17+156`

| App | `0.22.15+154` (`T0→T8` / pico / repouso) | `0.22.16+155` quente (`T0→T8` / CLI pico / repouso) | `0.22.17+156` uninst. (`T0→T8` / CLI pico→repouso / árvore pico→repouso) | `Malloc Large (empty)` CLI |
| --- | ---: | ---: | ---: | ---: |
| Counter | `1722–2136 ms` / `402` / `280 MiB` | `1777–2300 ms` / `45,6` / `6–45,6 MiB` | `2295 ms` (`Warning`) / `45,4→6,0 MiB` / `366,2→192,0 MiB` | **`0,0 MiB` (0)** |

### Revalidação `0.23.15+173` (`run-20261225-144457.CaZWsx2C` e `run-20261225-144828.xbWGu7ko`)

Coleta `--bench --json` sem instrumentação (`PressureLevel::Normal`) e `alloc-profile` (`target/profile/aet206-02315/bundle.json`) comparadas a `0.22.18+157` (`target/profile/aet206-02218b/bundle.json`):

| App | `T0→T8` `157 → 173` | Rust alloc total `157 → 173` | Pico vivo heap `157 → 173` | CLI `phys_footprint_peak` |
| --- | ---: | ---: | ---: | ---: |
| Counter | `2080,8 → 2214,8 ms` (`+6,4%`) | `33,56 → 28,13 MiB` (**`-16,2%`**) | `4,26 → 4,26 MiB` | `11,3 → 11,6 MiB` |
| Fossify Math | `2302,9 → 2086,0 ms` (**`-9,4%`**) | — | — | — |
| Fossify Notes | `2241,2 → 2075,3 ms` (**`-7,4%`**) | — | — | — |
| Material Files | `3962,9 → 3077,9 ms` (**`-22,3%`**) | — | — | — |
| Uptodown | `3680,2 → 3354,6 ms` (**`-8,8%`**) | `308,20 → 196,52 MiB` (**`-36,2%`**, `1,89M → 1,08M`) | `17,96 → 17,34 MiB` | `33,3 → 38,3 MiB` |
| VLC 3.7.2 | `5231,7 → 4956,7 ms` (**`-5,3%`**) | `229,49 → 89,20 MiB` (**`-61,1%`**, `573k → 294k`) | **`89,18 → 17,37 MiB` (`-80,5%`)** | **`139,6 → 41,4 MiB` (`-70,3%`)** |

`survivor_total_bytes=0` em VLC e Uptodown (`live_bytes=465 KiB` estáticos). Principal alocação remanescente: `ZipArchive::apk_sig_block_from_file` (`src/shared/codecs/zip/directory.rs:154`, `5,6–7,7 MiB` por APK vizinho lido).

### Otimização `0.23.16+174` — streaming `<= 64 KiB` em `ZipArchive::peek` (`run-20261225-154600.gAf1S51i`)

A causa real das alocações de `5,6–7,7 MiB` (mapeadas por ICF no closure de `apk_sig_block_from_file`) era `ZipArchive::peek` (`src/shared/codecs/zip/directory.rs:96`), que lia o diretório central inteiro para o heap em toda consulta de manifesto vizinho. Substituído por janela deslizante `<= 64 KiB` (+ teste `peek_streams_central_directory_across_64k_window`):

| App | Rust alloc total `173 → 174` | Pico vivo heap `173 → 174` | CLI `phys_footprint_peak` | CLI repouso |
| --- | ---: | ---: | ---: | ---: |
| **VLC 3.7.2** | `89,20 → 37,07 MiB` (**`-58,4%`**, `-97,1%` vs `156`) | `17,37 → 4,34 MiB` (**`-75,0%`**) | `41,4 → 10,4 MiB` (**`-74,9%`**) | `41,3 → 6,8 MiB` (**`-83,5%`**) |
| **Uptodown** | `196,52 → 121,10 MiB` (**`-38,4%`**, `-60,7%` vs `157`) | `17,34 → 16,96 MiB` (`-2,2%`) | `38,3 → 34,0 MiB` (`-11,2%`) | `38,3 → 10,5 MiB` (**`-72,6%`**) |

O próximo hotspot no Uptodown (`3,6–7,7 MiB` em `directory.rs:189`) é a leitura de `resources.arsc` em `inspection.rs:163`. `T0→T8` de `run-20261225-155000.Vbi4Uf7V` foi medido sob carga externa (`load avg 3,99–5,08`, jogo Steam/Firefox/Antigravity) e não é comparável a host ocioso.

### Otimização `0.23.17+175` — `resources.arsc` preguiçoso e `stored_mapped_with_digest` (`run-20261225-155920.BDKjZwnY`)

- `has_provider_references()` (`manifest.rs`), `unverified_manifest_for_providers()`/`resolve_manifest_components()` (`inspection.rs`) e `stored_mapped_with_digest()` (`container.rs`, aplicado em `neighbors.rs` `!has_runtime`).
- **Uptodown:** Rust alloc total **`121,10 → 113,63 MiB` (`-6,2%`, `-86,1%` vs `0.22.17+156`)**, eliminando completamente a pilha de `7,61 MiB` de `private_files::read_versioned_object` (`directory.rs:189` remanescente decorre de `<provider>` com referências `@` em vizinhos reais). `T0→T8` aguarda host ocioso.
| Calculator | `2204–3655 ms` / `360–380` / `207–212 MiB` | `1864–2260 ms` / `56,9–57,0` / `56,9 MiB` | `3069 ms` (`Warning`) / `53,8→6,2 MiB` / `387,7→201,7 MiB` | **`0,0 MiB` (0)** |
| Fossify Notes | `3129 ms` / `426` / `298 MiB` | `2043–2265 ms` / `68,4–68,5` / `68,4–68,5 MiB` | `3048 ms` (`Warning`) / `68,2→6,4 MiB` / `362,8→288,4 MiB` | **`0,0 MiB` (0)** |
| Material Files | `5049 ms` / `469` / `249 MiB` | `3341–3634 ms` / `222,7–222,9` / `222,7–222,9 MiB` | `4093 ms` (`Warning`) / `175,6→14,2 MiB` / `441,5→240,9 MiB` | **`0,0 MiB` (0)** |
| VLC | `7322 ms` / `918` / `359 MiB` | `6046–6334 ms` / `464,9–465,2` / `367,9–464,9 MiB` | `6223 ms` (`Warning`) / `409,4→8,9 MiB` / `696,3→298,7 MiB` | **`0,0 MiB` (0)** |
| Uptodown | `13493 ms` / `1842` / `313 MiB` | `5510–6357 ms` / `1560,7–1594,7` / `643,1–830,7 MiB` | **`4126 ms`** (`Warning`) / **`206,4→44,7 MiB` (`10,4` pós-vmmap)** / **`584,3→342,6 MiB`** | **`0,0 MiB` (0; era `1,9 GiB` / 153 reg.)** |
| microG (lab, 9 procs) | `13905–14040 ms` / `1047–1300` / `499–657 MiB` | `27781–30784 ms` (disco 325 MiB!) / `608` | `13192 ms` (`Warning`) / `429,8→10,9 MiB` / `695,9→465,8 MiB` (`sh=154,5`) | **`0,0 MiB` (0)** |

## Entrega `0.22.18+157` — QGK para dados, streaming ZIP e passe único ([ADR 111](../docs/decisions/decisoes.md#adr-111--qgk-para-dados-buffers-streaming-zip-e-metadados-verificados))

### Comparativo `0.22.17+156` → `0.22.18+157` (`run-20261225-005031.I7X5FYH9`, 7/7 apps `rc=0/0`, `drop=0/0`, pressão `Warning`)

| App | `T0→T8` antes → depois | `prep` antes → depois | Árvore pico → depois | Árvore repouso → depois | Heap Rust alocado (CLI) | Pico heap (CLI) | CLI pico / repouso |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Counter | `2295,1 → 2080,8 ms` (`-214 ms`) | `112 → 112 ms` | `366,2 → 355,6 MiB` | `192,0 → 192,3 MiB` | `73,2 → 33,6 MiB` (**-54,2%**) | `36,2 → 4,3 MiB` | `10,4 / 6,0 MiB` |
| Calculator | `3068,9 → 2302,9 ms` (`-766 ms`) | `278 → 260 ms` | `387,7 → 380,5 MiB` | `201,7 → 200,0 MiB` | `100,4 → 41,3 MiB` (**-58,8%**) | `36,2 → 7,0 MiB` | `17,1 / 6,1 MiB` |
| Fossify Notes | `3048,3 → 2241,2 ms` (`-807 ms`) | `429 → 266 ms` | `362,8 → 375,8 MiB` | `288,4 → 284,9 MiB` | `152,1 → 44,5 MiB` (**-70,8%**) | `36,2 → 9,5 MiB` | `19,4 / 6,1 MiB` |
| Material Files | `4093,2 → 3962,9 ms` (`-130 ms`) | `847 → 479 ms` | `441,5 → 408,2 MiB` | `240,9 → 234,6 MiB` | `487,5 → 113,3 MiB` (**-76,8%**) | `136,9 → 17,2 MiB` | `37,0 / 8,0 MiB` |
| VLC | `6222,9 → 5231,7 ms` (`-991 ms`) | `2116 → 1014 ms` | `696,3 → 575,3 MiB` | `298,7 → 293,5 MiB` | `1277,5 → 229,5 MiB` (**-82,0%**) | `171,5 → 89,2 MiB` | `110,1 / 7,9 MiB` |
| Uptodown | `4126,1 → 3680,2 ms` (`-446 ms`; era `13493 ms`) | `838 → 493 ms` | `584,3 → 480,7 MiB` | `342,6 → 304,0 MiB` | `817,5 → 308,2 MiB` (**-62,3%**) | `138,9 → 18,0 MiB` | `35,5 / 11,3 MiB` |
| microG (lab, 9p) | `13191,7 → 10933,5 ms` (**-2,26 s**) | `4695 → 1861 ms` | `695,9 → 684,3 MiB` | `465,8 → 383,3 MiB` (**-82,5 MiB**) | `2358,7 → 238,4 MiB` (**-89,9%**) | `227,8 → 126,4 MiB` | `148,3 / 9,9 MiB` |

### Detalhamento por componente (desperdício, causa, correção, economia, risco e controles)

| Componente / Arquivo | Desperdício observado em `0.22.17+156` | Princípio QGK / Correção | Economia / Custo | Controles negativos |
| --- | --- | --- | --- | --- |
| `checksum.rs` / `digest.rs` / `dex.rs` / `zip/extraction.rs` | `ZipArchive::read` descomprimia DEX e `.so` não-ARM64 inteiros em `Vec` com `finish_grow` (`microG` `309 MiB × 3` + `158 MiB × 2`, `VLC` `111 MiB × 3`) | Streaming 64 KiB fixo (`read_stream`, `Crc32`/`Adler32` incrementais, `DexStream`, `sha256_stream_hex`) + pré-alocação exata em `read()` | Elimina `>1,5 GiB` de alocações transitórias no microG; zero custo extra de retenção | `read_stream_matches_read_and_rejects_bad_crc_and_limits`, `validates_header_and_checksum` (múltiplos chunk sizes + Adler-32 corrompido) |
| `zip/directory.rs` / `settings/signing.rs` / `signature.rs` | Leitura integral de APKs só para `APK Sig Block 42` e `apksigner` | `apk_sig_block_from_file` (≤1 MiB), `verify_file_with_digest` (cache hit lê 0 B), `verified_signing_info_from_file` | Evita materializar até `103,6 MiB` em consultas de vizinhos | `apk_sig_block_from_file_bounds_and_rejects_invalid`, `signature_cache_fails_closed_on_tampering_and_loose_permissions`, `never_promotes_storage_v1_to_verified` |
| `system_profile.rs` / `inspection.rs` | `platform_apk` `34,1 MiB`, `visit_reviewed_packages` `110,3 MiB`, `settings_provider` `8,0 MiB (11×)` | `platform_manifest_from_file`, `provided_libraries_from_file`, `settings_provider` com `Vec::with_capacity` | `platform_manifest` caiu para `0,7+0,9 MiB`; `visit_reviewed_packages` zerado; `settings_provider` `3,0 MiB (1×)` | `auto_verify` continua recusado; bytes de `ImageApk` descartados |
| `visual.rs` / `environment.rs` / `container.rs` / `external.rs` / `catalog.rs` / `regime.rs` | `base.apk` lido `3×`, `doctor` `2×`, `package::inspect` `3×` e SHA-256 em `signing_info` (`4×`) | `has_selection` sem leitura, `selection_with_data` → `resolve_locked_with_preverified` (streaming SHA-256 em `runtime/<stem>.apk`), reuso de `Inventory` e `signing_info_with_digest` | `base_with_digest` `1×` em todos os apps; `microG` `prep` `4695 → 1861 ms`, `VLC` `prep` `2116 → 1014 ms` | `runtime/<stem>.apk` continua integralmente re-hasheado em streaming antes de executar |

### Auditoria honesta dos 8 processos residentes (9 no microG)

| Processo | Repouso | Papel | Decisão / Limite atual |
| --- | ---: | --- | --- |
| `installd` | — | Instalação/staging | **Já realiza Gate OUT** antes da sessão (`app_worker.rs:784`) |
| `aether (CLI)` | `6,0–11,3 MiB` | Autoridades QuickCore + supervisão | Obrigatório; `Malloc Large (empty)` `0,0 MiB` |
| `check-policy` | `4,6 MiB` (61k nós) | Validação de política | Candidato futuro a Gate OUT sob ociosidade após ativação |
| `vold` | `1,9 MiB` (8 FDs) | Volume/armazenamento | Candidato futuro a Gate OUT quando não há operações de volume |
| `servicemanager` | `11,4–13,6 MiB` (198 FDs) | Registro Binder | Obrigatório para IPC Android |
| `graphics-allocator` | `1,9 MiB` (6 FDs) | Alocador gráfico | Obrigatório para BufferQueue |
| `aether (app/ART)` | `79–173 MiB` | Processo Android convidado | Obrigatório (redução estrutural depende de Zygote/boot image no M08/M09) |
| `aether-window` | `39–75 MiB` | Janela nativa macOS | Obrigatório para sessão visual |
| `angle_display` | `49–99 MiB` (pico `141–166`) | Renderizador OpenGL ES → Metal | Lazy via `b'D'`, porém acionado por HWUI/Skia em todo app visual; compartilhamento/redução requer ADR próprio |

### Limites remanescentes e validação

- **Testes automatizados (`run-20261225-005459.EjZVwdNE`):** **1424 aprovados, 0 falhas, 23 ignorados** (1369 root `--features keystore` + 55 dashboard).
- **Mapa interativo offline atualizado:** `target/profile/aet206-map.html` (`9,7 MiB`, zero CDN, nova aba **QGK Dados & Caches** e comparação direta `--compare` contra `0.22.17+156`).
- **Nota de taxonomia de memória:** `footprint` agregado ≠ PSS; memória compartilhada estimada (`38–69 MiB`, `154,5 MiB` no microG) nunca é subtraída arbitrariamente. A meta histórica `PSS ≤ 100 MB` segue limitada por `angle_display` + `aether (app/ART)` + binário monolítico.
- **M00:** permanece pendente para o fechamento do marco ([ADR 075](../docs/decisions/decisoes.md)).
- **Pendências originais:** 3× avisos pré-existentes de `dead_code` (`publish`, `open_settings`, `resolve_absent_optional_libraries`); `resources.arsc` (`7,5 MiB`) em `neighbors::unverified_manifest` segue lido via `ZipArchive::peek` por app com referências de componentes; `lib/arm64-v8a/*.so` ainda materializadas em `inspect_internal` (`VLC` `52,8 MiB` `libvlc.so`, `microG` `39,5 MiB`).

## Instrumentação permanente (`alloc-profile` + mapa HTML interativo)

- Feature opcional `alloc-profile` em [alloc_profile.rs](../src/platforms/macos/alloc_profile.rs) (custo zero quando desligada; ativada via `AETHER_ALLOC_PROFILE=<jsonl>`).
- Coletor [collect.py](../tools/profile/collect.py): baseline sem instrumentação vs perfilado (`--target-dir target/profile-build`, `line-tables-only`), `sample` 1 ms (`CLI`, `ART`, `angle_display`), `vmmap -wide -summary`, `footprint -f bytes`, `heap -s`, resolução via `atos` + `c++filt`, e logs Binder/QGK.
- Explorador HTML offline zero-CDN [build_report.py](../tools/profile/build_report.py) → `target/profile/aet206-map.html` (`9,7 MiB`, 7 apps, `dropped=0/0`, comparando `0.22.18+157` vs `0.22.17+156`).
