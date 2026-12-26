# AET-212 — Zephyr Z04: memória gráfica compartilhada e zero-copy (`IOSurface` / fences)

**Estado:** Em andamento · `0.23.29+187` a `0.23.33+191` (caminho IOSurface em uso no Zephyr, Legacy segue como padrão. Restam a fence assíncrona, que espera a sincronização própria da [AET-221](221-zephyr-nucleo-metal.md), e a Uptodown completa. O que falta fecha na etapa 4 da ordem do [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental)) · **Depende de:** [AET-209](209-zephyr-fundacao-core.md), [AET-210](210-zephyr-qgk-ciclo-vida.md).  
**Trilha:** Zephyr (`Z04`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Eliminar prioritariamente o caminho síncrono **`glReadPixels → _MTLCommandBuffer waitUntilCompleted → AGXG15GFamilyTexture getBytes → TiledMemory::convertTiles2D<true>`**, o flip vertical por `3× memcpy`/linha (`angle_display.c:858-864`), o tráfego de quadros no socket `REPLY_LIMIT = 64 MiB`, o loop CPU de opacidade alpha (`display.c:1452-1453`) e as fences síncronas (`glFinish` em `display.c:1616`), mantendo os dados na GPU sempre que possível via `IOSurface` + sincronização assíncrona.

## Descobertas prévias já verificadas

- [x] `libGLESv2.dylib` da ANGLE no host contém: `EGL_ANGLE_iosurface_client_buffer`, `EGL_ANGLE_metal_texture_client_buffer`, `EGL_ANGLE_surface_orientation`, `EGL_KHR_fence_sync`, `EGL_KHR_wait_sync`, `EGL_ANDROID_native_fence_sync` (verificar ativação em runtime via `eglQueryString`).
- [x] `SurfaceFlinger` já possui instrumentação individual de inicialização até o primeiro quadro em `0.23.28+186` (`startup_first_frame total_us=... wait_app_us=... sf_own_us=... wait_presenter_us=...`; baseline `Legacy` em `run-20261225-182629.PmQw2a9n`: `sf_own_us=0,92 ms` Notes / `1,35 ms` Math).
- [x] `OP_SWAP` (`wire.h:34`) exige `rows from top to bottom` para `display.c:1443`, `AHardwareBuffer`, `app_layers.rs`, `PixelCopy` e `gles_stream.c` — o caminho zero-copy deve negociar orientação própria (UV/transform Metal) preservando o contrato top-to-bottom para os demais consumidores.
- [x] `confine()` em `angle_display.c:157-176` usa `(allow default)` com negações explícitas (rede, fork, exec, escrita fora de cache, leitura de `$HOME`).

## Resultado de 25/12/2026

[Evidências](evidencias/212/README.md)

**Correção.** Os números de memória do lote `run-20261225-185314` não valem. O consumidor lia o nome com `pread`, que o Darwin recusa em memória compartilhada (ESPIPE), e tratava a recusa como quadro comum. O provedor contava `ios_swaps`, mas a janela nunca recebeu uma IOSurface e mostrava o buffer com o nome dentro.

**Contrato.**

1. O provedor desenha num anel de quatro IOSurfaces por janela. São os três buffers que o app tem mais o que está em desenho.
2. Uma `EGLSync` prova que a GPU terminou antes de o nome sair. `glFinish` não prova isso nesta ANGLE, porque só espera o que ainda não foi submetido.
3. O buffer Android leva um nome de 32 bytes: token, slot, geração e tamanho. Só o hub do Core o resolve. Nome desconhecido é recusado e nunca vira imagem.
4. O slot volta ao anel quando o app desenfileira de novo o buffer que o nomeia. O compositor devolve esse buffer no recibo do quadro seguinte. O slot também volta quando a janela confirma na tela um quadro posterior da mesma superfície.
5. Sem slot livre ou com a fence vencida, aquele quadro vai por pixels. Depois de oito quadros assim, o provedor troca os slots presos por outros, com geração nova.
6. Só a fila de uma janela recebe nomes. O teste é o uso do consumidor igual a `0x900`, o que o `BLASTBufferQueue` declara. Um `ImageReader` recebe pixels.
7. As portas Mach vão só para a janela e para o provedor. O processo do app não recebe nenhuma.

**Limites conhecidos.**

- A espera da fence é síncrona no provedor: cerca de 0,6 ms por quadro na Calculadora e 1,4 ms em Notes. [A versão assíncrona](evidencias/212/README.md#espera-assíncrona-pela-gpu) não é possível com esta ANGLE.
- Com o app desenhando sem parar, a memória sobe de 7 a 10 MB por sessão. São as quatro superfícies do anel. Reduzir o pbuffer foi testado e [não economiza nada](evidencias/212/README.md#onde-está-a-memória). Com o app parado, o provedor agora [retira as que não estão na tela](evidencias/212/README.md#repouso-02332190) e fica abaixo do Legacy na Calculadora. Um app que desenha devagar, como Notes com o cursor piscando, [vive com duas](evidencias/212/README.md#apps-que-desenham-devagar-02333191) e empata com o Legacy.
- Uma janela com `SurfaceView` ou outra camada filha é composta em memória. O ganho dessa composição pertence à AET-213.
- Um `ImageReader` do app que declare exatamente `0x900` recebe nomes. A leitura por GL funciona enquanto a superfície vive e depois devolve uma imagem limpa.
- `glDrawBuffers(NONE)` no framebuffer padrão não passa de um slot para o outro.

## Checklist de implementação

- [ ] Auditoria completa de todos os caminhos de `memcpy`, `glReadPixels`, readback GPU→CPU, upload CPU→GPU, conversões RGBA/BGRA, buffers intermediários, realocações por frame, cópias entre processos, esperas de GPU e reconstrução de texturas (incluindo `OP_IMAGE_READ` e `OP_IMAGE_TEXTURE`).
- [x] Arquitetura de compartilhamento seguro entre processos (`IOSurface` / `MTLTexture` / `MTLBuffer` / shared storage) respeitando `confine()`/Seatbelt, isolamento entre aplicativos, ownership, lifetime e limpeza de recursos.
- [x] Eliminação do flip vertical de CPU nos caminhos `IOSurface` usando transformação de coordenadas/orientação no apresentador Metal (preservando `OP_SWAP` top-to-bottom no fallback).
- [x] Eliminação do loop CPU de alpha opaco (`display.c:1452-1453`) via formato/blend/mascara GPU no caminho elegível.
- [ ] ([sem suporte nesta ANGLE, espera síncrona mantida](evidencias/212/README.md#espera-assíncrona-pela-gpu)) Substituição de `EGL_KHR_fence_sync` sobre `glFinish()` (`display.c:1616`) e `acquire fence = -1` do `SurfaceFlinger` por sincronização assíncrona real (`MTLSharedEvent` / `EGLSync` / fences reais), protegendo contra reutilização prematura e race GPU↔CPU.
- [ ] Preservação integral de `PixelCopy`, screenshots autorizados, `TextureView`, `SurfaceView`, `AHardwareBuffer` (`RGBA`/`RGBX`/`RGB565`) e semântica Android.
- [x] Fallback explícito para operações que realmente exigem leitura de pixels em CPU.
- [x] Reutilização de `IOSurface`/buffers com política adaptativa QGK (`Z02`), sem realocação por frame em renderização contínua.

## Checklist de validação

- [x] Comprovar zero-copy por instrumentação (não declarar zero-copy apenas por uso da API): ausência de `glReadPixels`/`convertTiles2D` nos quadros elegíveis e contagem de bytes copiados/transferidos por frame.
- [ ] (falta Uptodown depois do pedido de acesso) Verificar sincronização e integridade visual sem tearing, corrupção ou frames antigos em `Counter`, `Math`, `Notes`, `Material Files`, `VLC`, `Uptodown` e `Flutter`.
- [x] Controles negativos: isolamento entre apps, tamanho/dimensões inválidos, descritor/handle alheio ou inválido, encerramento abrupto do produtor e recuperação após falha.
- [x] Confirmar preservação de `PixelCopy`, `TextureView` e `SurfaceView` no `render-probe`.
- [ ] Repetir com a `TextureView` do GIF Gallery.
- [ ] Benchmark `Z11` antes/depois: tempo de `eglSwapBuffers`, bytes copiados por frame, `T0→T8`, `frame_time p50/p95/p99`, `phys_footprint` de `angle_display` e `aether-window`, e `startup_first_frame` do `SurfaceFlinger`.
