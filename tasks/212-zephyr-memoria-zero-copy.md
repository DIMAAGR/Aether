# AET-212 — Zephyr Z04: memória gráfica compartilhada e zero-copy (`IOSurface` / fences)

**Estado:** Planejada (**próxima etapa imediata**, prioridade 2 no [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental)) · **Depende de:** [AET-209](209-zephyr-fundacao-core.md), [AET-210](210-zephyr-qgk-ciclo-vida.md).  
**Trilha:** Zephyr (`Z04`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Eliminar prioritariamente o caminho síncrono **`glReadPixels → _MTLCommandBuffer waitUntilCompleted → AGXG15GFamilyTexture getBytes → TiledMemory::convertTiles2D<true>`**, o flip vertical por `3× memcpy`/linha (`angle_display.c:858-864`), o tráfego de quadros no socket `REPLY_LIMIT = 64 MiB`, o loop CPU de opacidade alpha (`display.c:1452-1453`) e as fences síncronas (`glFinish` em `display.c:1616`), mantendo os dados na GPU sempre que possível via `IOSurface` + sincronização assíncrona.

## Descobertas prévias já verificadas

- [x] `libGLESv2.dylib` da ANGLE no host contém: `EGL_ANGLE_iosurface_client_buffer`, `EGL_ANGLE_metal_texture_client_buffer`, `EGL_ANGLE_surface_orientation`, `EGL_KHR_fence_sync`, `EGL_KHR_wait_sync`, `EGL_ANDROID_native_fence_sync` (verificar ativação em runtime via `eglQueryString`).
- [x] `SurfaceFlinger` já possui instrumentação individual de inicialização até o primeiro quadro em `0.23.28+186` (`startup_first_frame total_us=... wait_app_us=... sf_own_us=... wait_presenter_us=...`; baseline `Legacy` em `run-20261225-182629.PmQw2a9n`: `sf_own_us=0,92 ms` Notes / `1,35 ms` Math).
- [x] `OP_SWAP` (`wire.h:34`) exige `rows from top to bottom` para `display.c:1443`, `AHardwareBuffer`, `app_layers.rs`, `PixelCopy` e `gles_stream.c` — o caminho zero-copy deve negociar orientação própria (UV/transform Metal) preservando o contrato top-to-bottom para os demais consumidores.
- [x] `confine()` em `angle_display.c:157-176` usa `(allow default)` com negações explícitas (rede, fork, exec, escrita fora de cache, leitura de `$HOME`).

## Checklist de implementação

- [ ] Auditoria completa de todos os caminhos de `memcpy`, `glReadPixels`, readback GPU→CPU, upload CPU→GPU, conversões RGBA/BGRA, buffers intermediários, realocações por frame, cópias entre processos, esperas de GPU e reconstrução de texturas (incluindo `OP_IMAGE_READ` e `OP_IMAGE_TEXTURE`).
- [ ] Arquitetura de compartilhamento seguro entre processos (`IOSurface` / `MTLTexture` / `MTLBuffer` / shared storage) respeitando `confine()`/Seatbelt, isolamento entre aplicativos, ownership, lifetime e limpeza de recursos.
- [ ] Eliminação do flip vertical de CPU nos caminhos `IOSurface` usando transformação de coordenadas/orientação no apresentador Metal (preservando `OP_SWAP` top-to-bottom no fallback).
- [ ] Eliminação do loop CPU de alpha opaco (`display.c:1452-1453`) via formato/blend/mascara GPU no caminho elegível.
- [ ] Substituição de `EGL_KHR_fence_sync` sobre `glFinish()` (`display.c:1616`) e `acquire fence = -1` do `SurfaceFlinger` por sincronização assíncrona real (`MTLSharedEvent` / `EGLSync` / fences reais), protegendo contra reutilização prematura e race GPU↔CPU.
- [ ] Preservação integral de `PixelCopy`, screenshots autorizados, `TextureView`, `SurfaceView`, `AHardwareBuffer` (`RGBA`/`RGBX`/`RGB565`) e semântica Android.
- [ ] Fallback explícito para operações que realmente exigem leitura de pixels em CPU.
- [ ] Reutilização de `IOSurface`/buffers com política adaptativa QGK (`Z02`), sem realocação por frame em renderização contínua.

## Checklist de validação

- [ ] Comprovar zero-copy por instrumentação (não declarar zero-copy apenas por uso da API): ausência de `glReadPixels`/`convertTiles2D` nos quadros elegíveis e contagem de bytes copiados/transferidos por frame.
- [ ] Verificar sincronização e integridade visual sem tearing, corrupção ou frames antigos em `Counter`, `Math`, `Notes`, `Material Files`, `VLC`, `Uptodown` e `Flutter`.
- [ ] Controles negativos: isolamento entre apps, tamanho/dimensões inválidos, descritor/handle alheio ou inválido, encerramento abrupto do produtor e recuperação após falha.
- [ ] Confirmar preservação de `PixelCopy` (`render-probe`), `TextureView` (GIF Gallery) e `SurfaceView`.
- [ ] Benchmark `Z11` antes/depois: tempo de `eglSwapBuffers`, bytes copiados por frame, `T0→T8`, `frame_time p50/p95/p99`, `phys_footprint` de `angle_display` e `aether-window`, e `startup_first_frame` do `SurfaceFlinger`.
