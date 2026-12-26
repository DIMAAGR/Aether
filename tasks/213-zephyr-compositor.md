# AET-213 — Zephyr Z05: compositor dinâmico, gerenciamento de superfícies e damage tracking

**Estado:** Em andamento · camada única do app direto da GPU, sem o núcleo próprio ([evidências](evidencias/213/README.md)). O compositor segue planejado (etapa 2 da [ordem aprovada](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) em 26/12/2026. É o primeiro uso real do núcleo próprio) · **Depende de:** [AET-212](212-zephyr-memoria-zero-copy.md), [AET-221](221-zephyr-nucleo-metal.md).  
**Trilha:** Zephyr (`Z05`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Centralizar a composição dinâmica no Zephyr preservando os contratos do `SurfaceFlinger`, substituindo a varredura `cover()` e composição/escala em CPU (`surface_flinger/app_layers.rs:160-200`) e o kernel compute `present_rgbx` com `framebufferOnly = false` (`android_window.swift:1209-1250,1292`), além de implementar **damage tracking de ponta a ponta desde HWUI/EGL até Metal**.

## Achado prévio verificado (`0.23.28+186`)

- [x] `AETHER_TRACE_DAMAGE=1` implementado em `src/subsystems/android/display/scene_wire/drawing.rs:219-243`: em `run-20261225-182629.PmQw2a9n`, o `Notes` emitiu **`46× rect=[0,0,600,1334]`** (janela inteira, não o retângulo `4×48` do cursor!) e o `Math` `7× rect=[0,0,600,1334]`. Motivo confirmado: `tests/fixtures/egl_probe/display.c:1111-1113` ainda **não expõe** `EGL_KHR_partial_update` nem `EGL_KHR_swap_buffers_with_damage` (nem `EGL_EXT_buffer_age`).

- [x] Causa completa lida no HWUI do Android 15 em 26/12/2026: [por que o app redesenha tudo](../docs/research/caminho-grafico.md#3-por-que-o-app-redesenha-tudo). O pedido de superfície que preserva o conteúdo também falha, com zero configurações. Só a idade do buffer falta para o HWUI limitar o desenho. `EGL_KHR_swap_buffers_with_damage` já vem do libEGL do Android.

## Entrega antecipada: camada única do app direto da GPU

O caminho rápido não compõe nada, então não depende do [núcleo Metal](221-zephyr-nucleo-metal.md). Ele entrou antes porque o Flutter era o caso mais lento medido. Misturar camadas segue na CPU até o núcleo existir.

- [x] Imagem compartilhada para superfície com várias amostras, com as leituras e trocas de contexto do app preservadas.
- [x] Camada opaca que sozinha cobre a tela é mostrada sem leitura pela CPU. A mistura lê cada imagem uma vez.
- [x] O buffer volta ao app só depois que a janela confirma o quadro seguinte, e antes do aviso de conclusão.
- [x] Fechar o app durante a animação não trava mais.
- [x] Mais de um quadro a caminho com camadas de app. Cada imagem enviada guarda os próprios avisos e devoluções. [Medição](evidencias/213/README.md#vários-quadros-a-caminho-02336194).
- [x] Repetir o [Graphics Lab](220-graphics-lab.md) nos dois motores.
- [ ] Conferir na tela menu e diálogo sobre a camada, e medir o toque até a tela em um app Flutter.

## Checklist de implementação — Composição dinâmica

- [ ] Escrever a composição em Rust sobre o [núcleo Metal](221-zephyr-nucleo-metal.md), sem estender o shader da janela Swift.
- [ ] Composição GPU de múltiplas superfícies com controle de Z-order, transparência, transformações, clipping, rotação e escala.
- [ ] Occlusion culling (evitar renderizar camadas totalmente ocultas quando semanticamente seguro) e reutilização de frames.
- [ ] Fast path para aplicação com superfície única opaca compatível com o destino (evitar passagem intermediária de composição quando viável).
- [ ] Avaliação mensurada de `framebufferOnly = true` (render pass) vs compute shader (`present_rgbx`) no Metal.
- [ ] Eliminação de leituras CPU de quadros opacos (`cover()` em `app_layers.rs`).
- [ ] Preservar menus e diálogos Android (`AET-199`), overlays (`6+`), crops, alpha e vídeo sobreposto à interface.

## Checklist de implementação — Damage tracking de ponta a ponta (HWUI/EGL → Metal)

- [ ] **Driver EGL convidado (`tests/fixtures/egl_probe/display.c`) + protocolo (`wire.h` / `angle_display.c`):**
  - [ ] Expor e validar `EGL_EXT_buffer_age` (`EGL_BUFFER_AGE_EXT`).
  - [ ] Expor e validar `EGL_KHR_partial_update` (`eglSetDamageRegionKHR`).
  - [ ] Expor e validar `EGL_KHR_swap_buffers_with_damage` (`eglSwapBuffersWithDamageKHR`).
- [ ] **Histórico de regiões modificadas (ring buffer por slot de swapchain/buffer):**
  - [ ] Manter histórico de damage por buffer/frame e calcular a união exata das regiões modificadas desde a idade real (*buffer age*) retornada ao produtor.
  - [ ] Garantir invalidação de histórico em recriação de superfície, resize ou troca de formato.
- [ ] **Propagação pelo `SurfaceFlinger` (`scene_wire/drawing.rs` e `presentation.rs`):**
  - [ ] Deixar de descartar `damage` em `drawing.rs:219` e encaminhar lista validada de dirty rects ao compositor/apresentador (preservando verificação de limites/overflow).
- [ ] **Invalidação parcial no compositor/Metal:**
  - [ ] Compor/copiar/converter apenas as regiões danificadas (scissor / render pass parcial / dispatch compute limitado aos dirty rects), preservando intacto o conteúdo não modificado do buffer/superfície anterior.
  - [ ] Coordenar múltiplas camadas quando uma camada superior se move, altera opacidade ou adiciona sombra/overlay sobre região fora do dano da camada base.
- [ ] **Fallback seguro para invalidação integral (full damage) quando:**
  - [ ] `buffer age == 0` (buffer novo, reciclado após liberação QGK ou histórico descartado).
  - [ ] Resize, mudança de proporção, rotação, mudança de escala ou troca de monitor.
  - [ ] Perda de contexto/dispositivo, retângulos vazios incoerentes, fora dos limites, excedendo contagem máxima ou com overflow aritmético.
  - [ ] Mudança de opacidade/Z-order/transformação de camada sobreposta.
- [ ] **Instrumentação de métricas de damage tracking:**
  - [ ] `%` de área danificada por frame (dirty rects vs área total).
  - [ ] **Pixels efetivamente processados** (lidos, compostos e escritos) vs pixels totais da janela.
  - [ ] **Bytes efetivamente transferidos/lidos/escritos** por frame (inclusive no fallback CPU).
  - [ ] Distribuição de `buffer age` (`0`, `1`, `2`, `3+`) e taxa de fallbacks integrais (com motivo).
  - [ ] Custo próximo de zero quando a telemetria detalhada estiver desligada.

## Checklist de validação

- [ ] Casos visuais e de janela: faixas brancas durante redimensionamento, mudança de proporção, monitores externos 4K, alteração de escala em execução, transição fullscreen↔janela, menus/diálogos (`AET-199`) e vídeo sobreposto à interface.
- [ ] Testes diferenciais de damage tracking comparando **pixel-a-pixel** saída com invalidação parcial vs composição integral (múltiplos rects sobrepostos, transparência/sombra cruzando borda do rect, idade desatualizada, buffer novo após `Z02` release).
- [ ] Controles negativos: damage fora dos limites da superfície, coordenadas invertidas/negativas, contagem excessiva, overflow e `age` inválida → fallback integral seguro sem artefato nem crash.
- [ ] Medição em apps reais (`Z11`): `Notes` com cursor piscando (`Editor.Blink`), listas em scroll parcial, animações localizadas e vídeo sobreposto — comprovar redução real de pixels processados, bytes transferidos e CPU de composição.
