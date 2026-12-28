# AET-213 — Zephyr Z05: compositor dinâmico, gerenciamento de superfícies e damage tracking

**Estado:** Em andamento · camada única do app direto da GPU e mistura de camadas na GPU, esta desligada por padrão ([evidências](evidencias/213/README.md)). O restante do compositor segue planejado (etapa 2 da [ordem aprovada](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) em 26/12/2026. É o primeiro uso real do núcleo próprio) · **Depende de:** [AET-212](212-zephyr-memoria-zero-copy.md), [AET-221](221-zephyr-nucleo-metal.md).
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
- [x] Medir o [toque até a tela](evidencias/213/README.md#toque-até-a-tela-no-flutter) em um app Flutter. Os quadros adiantados não pioram o toque durante a animação.
- [x] Investigar os cerca de 35 ms entre o fim do desenho do Flutter e a tela, com a tela parada. São da fila do macOS, com um pulso evitável em repouso curto ([AET-214](evidencias/214/README.md#do-fim-do-desenho-à-tela-02338196)).
- [ ] Conferir na tela menu e diálogo de um app real sobre a camada.

## Checklist de implementação — Composição dinâmica

**Primeira entrega: misturar na GPU o que já está nela.**

- **Hoje.** Quando a camada do app não é a única coisa vista, `AppLayers::compose` copia cada imagem da GPU para a memória e mistura pixel a pixel na CPU. A janela lê o resultado da memória.
- **Mudança.** Se todas as camadas são imagens da GPU, `app_layers/mixer.rs` usa o [núcleo Metal](221-zephyr-nucleo-metal.md) e desenha em uma IOSurface própria, que a janela já conhece. Se alguma camada está só na memória, vale o caminho atual.
- **Donos.** O `IosurfaceHub` cria e apresenta a imagem à janela. O nome dela não entra na lista de imagens dos apps, então nenhum buffer Android consegue citá-la. O núcleo abre só na primeira mistura.
- **Falha da GPU.** É registrada no log uma vez, e a sessão segue misturando na memória.
- **Limite conhecido.** O SurfaceFlinger espera a GPU terminar antes de entregar a imagem, porque a janela é outro processo. Trocar a espera por um evento compartilhado fica para depois da medição.
- **Reversão.** Feature `zephyr-core`, desligada por padrão.
- **Aceite.** Mesma imagem da CPU com diferença de até 2 por canal, tempo de mistura e envio até a tela medidos em pares alternados, memória do processo e Graphics Lab nos dois motores.

**Resultado.** [Entregue e desligada por padrão](evidencias/213/README.md#camadas-misturadas-na-gpu-02337195-feature-zephyr-core). O processador do Core cai de 14,4% para 5,5%, e a memória sobe de 14 para 63 MB.

- [x] Mistura das camadas na GPU, com a mesma imagem da CPU.
- [x] Descobrir a origem dos 42 MB de memória gráfica: [reserva do driver por processo](evidencias/213/README.md#de-onde-vêm-os-49-mb), que volta sozinha no repouso.
- [ ] Reduzi-los durante a animação, misturando no processo da janela.
- [x] Nenhum quadro espera a GPU abrir. Ela abre em outra thread, e só se a mistura durar.
- [ ] Trocar a espera pela GPU por um evento compartilhado.
- [ ] Ligar por padrão, depois dos itens acima.

**Segunda entrega: custo da mistura na GPU.** Planejada em 26/12/2026. A mistura segue desligada por padrão.

- **Perguntas.** De onde vêm os 49 MB, quem é o dono de cada parte, se o custo se repete por processo, app, janela ou superfície, e quando ele volta ao sistema. De que operações são feitos os 104 ms do primeiro quadro.
- **Instrumento.** `tests/differential/host/metal_cost.m`, com um passo por letra e as colunas de memória separadas: footprint, a parte gráfica dele, residente, virtual e o que o Metal diz ter alocado. A parte gráfica já está dentro do footprint e não é somada.
- **Hipótese A, primeiro quadro.** Abrir o dispositivo e compilar o shader em outra thread, só quando surgir a segunda camada. Enquanto isso a CPU mistura. Nenhum quadro espera, e a abertura do app não muda.
- **Hipótese B, memória.** A reserva do driver é do processo, e a janela já paga a dela. Misturar no processo da janela evitaria a segunda reserva, a imagem intermediária e a espera entre processos. Depende da [janela em Rust](211-zephyr-apresentador-rust.md) ou de ligar o núcleo à janela atual.
- **QGK.** O componente `Compositor` passa por `Dormant`, `Initializing`, `Active`, `Idle` e `Suspended`. Repouso conforme `RetentionPolicy`. Com pressão `Critical` ele não abre, e solta o que tem.
- **Donos.** Estados e regra em `src/subsystems/zephyr/`, Metal em `src/platforms/macos/metal/`, uso em `app_layers/mixer.rs`.
- **Negativos.** Preparação que falha, sessão que fecha durante a preparação, pressão que sobe no meio, tamanho que muda durante a troca de CPU para GPU.
- **Aceite.** Nenhum quadro atrasado pela preparação, mesma imagem nos dois caminhos, memória devolvida no repouso, e pares alternados com o consumo de todos os processos da sessão.
- **Reversão.** Feature `zephyr-core`, desligada por padrão.

**Resultado da segunda entrega (`0.23.38+196`).** [Causa, tabela e medidas](evidencias/213/README.md#custo-da-mistura-na-gpu). A hipótese A vale: a abertura saiu do caminho do quadro sem mudar a abertura do app. A hipótese B ganhou base: uma segunda fila no mesmo processo custa menos de 1 MB, e com 8 apps juntar mistura e janela economiza um terço da memória gráfica simulada. A mistura segue desligada por padrão.

**Configuração.** Automático e atrás de uma feature de compilação. Nada muda no Aether Settings enquanto ela não for ligada por padrão.

**Terceira entrega: mistura no processo da janela.** Planejada em 26/12/2026. Desligada por padrão.

- **Hoje.** O Core mistura as camadas em uma imagem e a janela copia essa imagem para a tela. São dois processos com reserva do driver, duas passadas e uma imagem intermediária.
- **Proposta.** O Core manda a cena, e não a imagem: até 8 camadas com posição, corte, recorte, opacidade e o nome de cada imagem já registrada. A janela mistura direto no drawable, no mesmo passe que já aplica diálogos e menus.
- **Por computação, e não por desenho.** Em um processo que já usa computação, como a janela, o primeiro desenho comum reserva mais 46 MB (`run-20261226-185910.7uVGnkm5`). Por isso o misturador do Core não é reaproveitado ali.
- **Autoridade.** O Core segue dono da ordem, das posições, do ciclo dos buffers e da validação. Nenhum direito novo chega à janela, que já recebe todas as imagens da sessão. O convidado não fala com ela.
- **Falha fechada.** O leitor do pacote recusa quantidade, posição, recorte, cor ou nome fora dos limites. O Core confere antes e, se a cena não couber, mistura na CPU.
- **Buffers.** Cada um volta ao app pela regra que já vale para uma imagem mostrada sem cópia: depois que a GPU termina o quadro seguinte.
- **Arquivos.** `app_layers.rs` e `app_layers/remote.rs` (cena), `presentation.rs` (envio), `frame_reader.h` (leitura e limites), `android_window.swift` (mistura).
- **Escolha.** Só com a feature `zephyr-core`. `AETHER_MIX=core` ou `memory` volta aos outros caminhos, para comparar na mesma build.
- **Compatibilidade com o motor próprio.** O pacote descreve uma cena e não cita Swift nem ANGLE. A janela em Rust da [AET-211](211-zephyr-apresentador-rust.md) lê o mesmo pacote. O shader é temporário.
- **Negativos.** Camada só na memória, mais de 8 camadas, pacote cortado, imagem que não chegou, valores fora dos limites, troca de tamanho durante a animação, fechar no meio.
- **Aceite.** Mesma imagem da CPU com diferença de até 2 por canal, memória da sessão perto da mistura na CPU, processador perto da mistura na GPU, e ritmo sem piora em pares alternados.

Estado em 26/12/2026: entregue na `0.23.39+197`, com a feature `zephyr-core`, desligada por padrão. [Medidas](evidencias/213/README.md#mistura-no-processo-da-janela-02339197).

- [x] Pacote da cena, com limites conferidos dos dois lados (leitor `run-20261226-190237.Kee7HLba`).
- [x] Shader da mistura contra uma conta independente, com erro de até 0,72 em 255 e a validação do Metal ligada (`-190241.AXMkLk5J`, caso a mais em `-192635.VCm4muBN`).
- [x] 22 de 22 defeitos postos de propósito no leitor e no shader reprovados, um deles só depois de acrescentar o caso que faltava (`-192309.Jd59AbJh` e `-192600.QKW2phWF`).
- [x] 234 testes na build padrão (`-192238.XI7uMPW9`) e 348 com a feature (`-191719.V6EvvW5u`).
- [x] `a_thread_changes_another_and_leaves_the_disk_policy_to_it` passou com o Mac livre. Antes falhava com um jogo aberto, porque o terminal já rodava na prioridade 4.
- [x] 3 de 3 defeitos de propósito em `app_layers.rs`, `remote.rs` e `presentation.rs` reprovados (`run-20261226-213442.XbQP8WC6`).
- [x] Mesma imagem em sessão real, também depois de trocar de tamanho, e fechamento durante a animação.
- [ ] Diálogo de um app sobre a cena.
- [x] Memória da sessão com `memory`, `core` e `window`, na mesma build e em ordem alternada: perto da CPU.
- [ ] Processador e ritmo. As duas séries não provaram ganho, porque a tela ficou em 20 a 30 quadros por segundo nos três caminhos. Descobrir a causa e repetir.
- [ ] 1, 2, 4 e 8 apps reais, dentro da memória segura.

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

## Mais de duas janelas de Activity na composição · 28/12/2026

A [tela translúcida](199-menu-em-tela-cheia.md#tela-translúcida-mostra-a-de-baixo-02367225) reaproveita o painel dos diálogos, que admite uma base e uma modal. O compositor próprio deve admitir a pilha inteira de Activities visíveis: uma translúcida sobre outra, e a de baixo de volta quando a terceira tela sai. Critério: a `see-through-probe` sem nenhuma área preta, com o ciclo de vida do r1 (a de baixo volta a ficar visível com `onRestart` e `onStart`, e é pausada).
