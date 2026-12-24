# AET-194 — Renderizador original do Android em todas as janelas

**Marco:** M07 · **Estado:** Concluída em 23/12/2026 · **Depende de:** AET-183 · **Destrava:** AET-154 (Fossify Gallery, Fossify Notes)

## Problema

O worker visual desligava o renderizador acelerado do Android, e os apps desenhavam com Canvas por software. Três coisas não existem nesse modo:

- `TextureView`. O GIF animado do Fossify Gallery abria com a tela preta.
- `PixelCopy` da janela. A lupa do Fossify Notes aparecia sem o texto ampliado.
- Sombras de elevação.

## Mudança

| Parte | O que muda | Onde |
| --- | --- | --- |
| Worker visual | Não altera mais `sRendererEnabled`. O `ViewRootImpl` decide pelo manifesto, como no Android | `framework-probe/visual/FrameworkProbe.java` |
| Driver EGL do convidado | `eglCreateImageKHR` e `glEGLImageTargetTexture2DOES` a partir de um `AHardwareBuffer` | `egl_probe/display.c` |
| Provedor ANGLE | `GL_TEXTURE_EXTERNAL_OES`, que a ANGLE no Metal não tem. O shader passa a usar `sampler2D`, e a textura externa ocupa a unidade só durante o desenho | `host/angle_display.c` |
| Escrita de volta | O que a GPU escreve em uma textura ligada a um buffer do Android volta para ele no próximo `glFlush`, cerca, troca de quadro ou remoção da textura | `egl_probe/display.c`, `host/angle_display.c` |
| Cercas | `EGL_KHR_fence_sync`. Criar a cerca espera o trabalho terminar, então ela nasce sinalizada | `egl_probe/display.c` |
| Alocador e mapeador | Buffer lido ou desenhado pela GPU, formato RGB 565, até 64 MiB por buffer, 512 buffers e 512 MiB por sessão | `graphics_allocator.rs`, `mapper.cpp` |
| Compositor | Janela RGBA declarada opaca, faixa de brilho sem HDR, transações vazias juntadas, dica de região transparente, quadros RGB 565 no `SurfaceView`, novo desenho quando a última camada filha some | `display/` |
| Linux | `eventfd` bloqueante, usado pela biblioteca de GIF | `linux/eventfd.rs` |

Os insumos ficam em `essentials/graphics` e `essentials/framework/visual-worker-v6`. Refazer com `egl_probe/build.sh`, `angle_display.sh build`, `build-mapper.sh` e `build-direct.sh visual`.

A decisão e as alternativas estão no [ADR 099](../docs/decisions/decisoes.md#adr-099--renderizador-original-em-vez-do-canvas-por-software).

## Comparação com o Android

O [Render Probe](../tests/fixtures/render-probe/src/org/example/render/RenderActivity.java) é uma fixture própria com 18 resultados: bitmap `HARDWARE` por cópia, `ImageDecoder`, `BitmapFactory` e `Picture`, `HardwareBuffer`, `TextureView`, `SurfaceView.lockCanvas`, `PixelCopy` da janela e do `SurfaceView`, desfoque, sombra, camada translúcida e `RuntimeShader`. Compilar com `tests/fixtures/render-probe/build.sh PASTA` e ler `RenderProbe` no log.

Em 23/12/2026 os 18 resultados foram iguais no Android 15 de referência (API 35, 16 KiB) e no Aether, inclusive a mensagem de erro do Canvas por software com bitmap `HARDWARE` e o arredondamento do RGB 565. Antes da escrita de volta e do 565, nove eram diferentes.

## Medidas

CalcYou, build de auditoria, mesmos roteiros. A abertura tem cinco execuções por rodada e o toque, 40.

| Medida | Canvas por software | Renderizador original |
| --- | ---: | ---: |
| Toque até a imagem, p50 | 18,5 e 19,5 ms | 12,0 e 13,7 ms |
| Toque até a imagem, p95 | 65,9 e 53,5 ms | 37,9 e 37,7 ms |
| Primeiro uso de um programa novo | não há | 180 a 292 ms, uma vez por instalação |
| Abertura, mediana de 5 | 3450 e 3769 ms | 3494 ms (3277 a 3726) |
| Memória em repouso | 182 e 178 MiB | 204 MiB |

## O que a comparação dos 57 roteiros achou

- **Redimensionar com a janela parada fechava a sessão** (`mx-cv-1`, `cv-text`, `h3`). O HWUI solta a superfície ao trocar de tamanho e manda `eProducerDisconnect`. A r1 só reinicia os tempos de quadro nesse caso, então o Aether aceita a mudança.
- **Destaque de foco preso na busca do Calendar.** Uma tela coberta recebia os avisos de modo de toque. Na r1 a tela parada não tem superfície e não recebe nada. Conferido com os mesmos passos no Android de referência.
- As outras diferenças vêm da hora, da pergunta de notificação ou da cor dinâmica do Unitto.

## Limites

- A textura recebe uma cópia do buffer a cada `glEGLImageTargetTexture2DOES`. Um app que muda o buffer sem repetir a chamada continua vendo o conteúdo anterior.
- Uma textura com imagem usada como alvo de desenho é copiada de volta em todo `glFlush` até ser apagada. Um renderbuffer não recebe imagem.
- A escrita de volta vale no contexto que ligou a imagem à textura.
- Uma janela principal em RGB 565 desenhada por software continua recusada. O `SurfaceView` é aceito.
- Vetores de `samplerExternalOES` usam só o primeiro elemento, e não há textura externa em GLES 1.1.

## Controles negativos

Imagem com alvo ou contexto errado, imagem sem textura vinculada, cerca de tipo desconhecido, formato e uso recusados pelo alocador, dica junto de outra mudança, faixa HDR e janela translúcida sem o contrato de papel de parede.

## Critérios de conclusão

- [x] Textura externa em GLES 2 e 3 contra o provedor real, sem Android (`angle_display.sh stream`).
- [x] GIF do Gallery animando.
- [x] Lupa do Notes com o texto ampliado, e sem resto dela na janela ao soltar.
- [x] Roteiros já aprovados dos outros apps repetidos e comparados com as imagens anteriores. 57 roteiros de 11 apps em 23/12/2026.
- [x] Bitmaps `Config.HARDWARE`, desfoque, sombra e `PixelCopy` iguais ao Android no Render Probe.
- [x] Custo de abertura e de memória reduzido ou aceito. A abertura ficou na mesma faixa. O aumento de cerca de 22 MiB em repouso foi aceito em troca do toque mais rápido.
- [x] M00 no encerramento do marco. Aprovada em 23/12/2026 ([matriz de encerramento](149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026)).

## Regressão nos regimes com `system_server` · 23/12/2026

A primeira entrega só foi conferida no QuickCore. Híbrido e SystemServer passaram a sair com 3 antes da primeira imagem. Eram três causas em sequência, cada uma escondida pela anterior.

| Causa | Sintoma | Correção |
| --- | --- | --- |
| A sessão usava o provedor ANGLE antigo de `target/m05-gles` | `SIGABRT` na HWUI, provedor com saída 7 | `session.py` usa `essentials/graphics/angle_display`, o mesmo do QuickCore |
| A transação que declara a janela opaca só era aceita pelo gerente do QuickCore | O quadro RGBA virava base inválida, "closing presentation" | Aceita também na apresentação interativa dos outros regimes, com a mesma conferência de dono |
| Buffers RGBA só ficavam guardados em menus | "drawing refused at offset 760" no segundo uso | A fila guarda RGBX e RGBA, como o `ClientCache` do Android |

- **Prova.** Counter com saída 0 nos três regimes, e 180 cliques em ordem com imagem na tela em cada um ([AET-137](137-gestos.md#três-regimes-no-mesmo-dia--23122026)).
- **Sem regressão nos apps.** 57 roteiros de 11 apps e 12 de janela com saída 0, sem linha fatal nem recusa. Seis roteiros antigos de Clock e Calendar param no pedido de permissão de notificação, que hoje aparece de verdade.
- **Lição.** Mudança no caminho gráfico repete os três regimes antes do commit.
