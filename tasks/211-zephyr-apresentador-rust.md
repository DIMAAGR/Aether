# AET-211 — Zephyr Z03: apresentador nativo macOS em Rust (A/B com Swift)

**Estado:** Em andamento. Lógica pura concluída em 27/12/2026. Próxima: F2, processo e build, sem janela e sem uso no produto (etapa 3 da [ordem aprovada](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) em 26/12/2026) · **Depende de:** [AET-209](209-zephyr-fundacao-core.md), [AET-210](210-zephyr-qgk-ciclo-vida.md), [AET-212](212-zephyr-memoria-zero-copy.md), [AET-213](213-zephyr-compositor.md), [AET-221](221-zephyr-nucleo-metal.md).
**Trilha:** Zephyr (`Z03`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Implementar o apresentador nativo do Zephyr em Rust (`src/platforms/macos/`), sobre o fluxo zero-copy da `Z04`, mantendo seleção A/B entre Swift e Rust até comprovar paridade total, estabilidade e vantagem mensurável.

## Investigação e plano

Contrato completo, comparação das bibliotecas e detalhes de cada fatia: [Janela do Aether em Rust](../docs/research/janela-rust.md).

- **Biblioteca recomendada:** família `objc2`, já usada no núcleo Metal e no Aether Settings. FFI manual só para o layout do teclado. Tamanho e tempo de build ainda não foram medidos.
- **Convivência:** o Core escolhe Swift ou Rust antes de abrir a janela. O padrão é Swift, e não há troca silenciosa.
- **Maior risco:** o binário das campanhas não é o do produto, e o estado interno da janela não tem teste isolado.
- **Remoção do Swift:** fora deste plano. Exige ADR própria e aprovação do mantenedor.

| Fatia | Entrega | Linhas estimadas | Lotes reais |
| --- | --- | ---: | ---: |
| F0 | Vetores e testes que faltam no Swift | 500–900 | 0–1 |
| F1 | Lógica pura em Rust | 1.500–2.500 | 0 |
| F2 | Processo, build e chave | 400–800 | 1 |
| F3 | Quadros e recibos | 900–1.600 | 1–3 |
| F4 | Entrada, tamanho e monitores | 600–1.100 | 1–3 |
| F5 | Painéis, camadas e quadros adiantados | 700–1.200 | 1–3 |
| F6 | Folhas, permissões e Dock | 800–1.300 | 1–2 |
| F7 | Roteiros e fotos | 600–1.200 | 2–4 |
| F8 | Comparação A/B | 200–500 | 3–6 |

A base das faixas, o aceite, os testes negativos e a volta de cada fatia estão no [plano](../docs/research/janela-rust.md#6-fatias). As [questões abertas](../docs/research/janela-rust.md#7-questões-abertas) incluem a versão mínima do macOS e a forma do binário.

## Fatias F0 e F1 · primeira parte · 27/12/2026

A lógica sem janela tem ritmo, geometria e entrada, em `src/platforms/macos/window/`, atrás de `zephyr-core`. Ninguém a chama ainda.

- [x] `pacing.rs`: recibo do quadro, quadro descartado e repouso da janela.
- [x] `geometry.rs`: lugar da imagem, ponto do toque, pixels da janela, densidade e forma do vídeo.
- [x] `input.rs`: teclas, acentos, atalhos do Command, toque e rolagem. Tudo que foi apertado é solto uma vez.
- [x] Contrato congelado em [1.092 vetores](../tests/fixtures/graphics-buffer/window_vectors.txt), escritos pela janela Swift. O Rust responde igual, bit a bit. Inclui `NaN`, infinito, recibo repetido, tamanho vazio e texto inválido.
- [x] Controle negativo: oito mudanças pequenas no Rust, uma por vez. Sete reprovaram de primeira. A oitava, na letra Z, passou, ganhou um caso próprio e agora reprova.
- [x] `packet.rs`: os seis pacotes do Core, com descritores e prazo. Responde como o `frame_reader.h` em [5.230 perguntas](../tests/fixtures/graphics-buffer/packet_vectors.txt), que trocam cada campo, a marca, os descritores e o tamanho. Inclui a marca 5, que não tinha teste de leitura.
- [x] Diferença proposital: o quadro sem tamanho, de remetentes antigos, é recusado. Nenhum remetente atual da janela o envia.
- [x] Oito mutações do leitor. Uma, na folga da linha, passou de primeira, ganhou casos nos dois limites e agora reprova. A do prazo trava o teste em vez de reprovar.
- [x] `state.rs`: o que a janela faz com cada evento. 15 testes. Um deles sorteia 20 mil sequências de quadros, descartes, bloqueios e fechamentos contra um Core que segue o contrato. Catorze alterações propositais: onze pegas de primeira, três ganharam caso próprio e agora são pegas.
- [x] `actions.rs`: decide cada pedido do Core (folhas, avisos, arquivos, páginas, Ajustes e Dock), sem chamar o macOS. Cinco testes e 13 alterações propositais, todas pegas. Endereços da web e a regra do clique são comparados com o Swift em 678 vetores.
  - Os vetores acharam uma diferença: o Swift recusa nomes internacionais (`xn--`). O Rust faz igual. Aceitar esses nomes é decisão futura, porque eles permitem imitar outro endereço.
  - Diferenças propositais: o Rust recusa um pacote com caracteres fora do nome e um tipo de resposta desconhecido na folha de permissão. O Swift os deixava passar.
- [ ] Ler o que a tecla escreve no teclado do Mac, com acentos mortos. Isso chama o macOS e entra com a janela.
- [x] **Fechar sem ter mostrado nada** (`0.23.52+210`). Mensagem 12, no Core, na janela Swift e no `state.rs`. Com o Mac bloqueado, a Calculadora fecha em menos de 1 s. Antes, esperava 16 s e falhava com `timed out`. A sessão continua saindo com erro, com a razão "o app fechou antes de mostrar a primeira imagem", porque nada provou que o app mostra algo.

### Estado da janela (plano de 27/12/2026). Concluído

**Desenho.** `state.rs` recebe um evento e o que a janela sabe naquele momento (hora, visível, tela apagada, bloqueada, foco). Devolve ações: enviar, desenhar, mostrar, terminar. Não chama o macOS e não tem relógio próprio. A janela pergunta a ele quando precisa de um aviso da tela e de um prazo.

**Mantém do Swift:** até três quadros em ordem, recibo só depois de GPU e tela, quadro ultrapassado respondido antes do seguinte, oito tentativas só com a janela visível, 60 s para o primeiro quadro, 12 s para fechar, repouso, tamanho pedido por último.

**Muda de propósito:**

1. Fechar sem ter mostrado nada. A mensagem nova 12 leva o número do quadro que ninguém viu. O Core devolve o quadro e encerra a Activity. Só vale se nada foi mostrado, e só para o quadro que a janela segura. Vale também na janela Swift, para resolver o limite da [AET-200](200-servicos-entre-apps.md).
2. Drawable que não veio conta como quadro descartado, com as mesmas tentativas. No Swift, encerra o app.
3. Tela apagada ao fechar vale como janela coberta. No Swift, espera os 12 s e falha.

**Negativos.** Recibo repetido ou de quadro desconhecido, número repetido, quarto quadro, painel fora de ordem, canal que acaba com quadro em voo, mensagem 12 depois de algo mostrado, com número errado ou repetida.

**Reversão.** Quem não envia a mensagem 12 continua igual. `state.rs` não é chamado pelo produto.

Para refazer os vetores: compilar `android_window.swift` com `window_checks.swift` e `-D AETHER_WINDOW_CHECKS`, como no caso `v6-metal-build` de `m06_suite.py`, e rodar com `--vectors`. Evidência: `-071735.cIe9qYDy`, 1.388 testes aprovados e 23 ignorados.

## Checklist de implementação

- [ ] Usar o [núcleo Metal](221-zephyr-nucleo-metal.md) e o [compositor](213-zephyr-compositor.md). A janela não tem código gráfico próprio.
- [ ] Testar a imagem direto na camada (`CALayer.contents` com IOSurface) contra o passe de render. Só vale se houver recibo de quadro mostrado.
- [ ] Misturar e apresentar no mesmo processo, com um só dispositivo, fila e conjunto de pipelines ([topologia](221-zephyr-nucleo-metal.md#topologia-dos-processos-gráficos)). A mistura desenha direto no drawable, sem imagem intermediária.
- [ ] Tirar da thread principal as esperas por drawable e por imagem nova.
- [ ] Redimensionar mantendo a última imagem válida, sem distorção nem quadro vazio.
- [ ] Avaliar e escolher crates nativas (`objc2`, `objc2-app-kit`, `objc2-foundation`, `objc2-metal`, `objc2-quartz-core`, `objc2-io-surface`) e impacto em binário/build/memória.
- [ ] Rust seguro por padrão: `unsafe` restrito às fronteiras inevitáveis de FFI, invariantes documentadas, encapsulamento seguro das APIs Objective-C e RAII para recursos.
- [ ] Respeito estrito à main thread do AppKit, autorelease pools corretos e integração com o event loop nativo.
- [ ] Seleção A/B funcional via `PresenterBackend` (`src/core/app/graphics.rs`, CLI e Settings).
- [ ] Paridade de recursos existentes:
  - [ ] Janela nativa e Dock / integração macOS.
  - [ ] Teclado, mouse, scroll, gestos e área de transferência. A janela Swift não tem gestos, IME nem área de transferência ligada ao Mac. Esses três seriam capacidade nova, a decidir.
  - [ ] Redimensionamento, tela cheia, mudanças de monitor, Retina/HiDPI e escala configurável.
  - [ ] Fluxos de permissões e comunicação com o Aether Settings.
  - [ ] Encerramento limpo, tratamento de falhas e apresentação Metal (`IOSurface`/zero-copy da `Z04`).

## Checklist de validação

- [ ] Decomposição de memória separando AppKit, frameworks do sistema, runtime e recursos gráficos (não atribuir automaticamente ao Swift toda a memória do processo `aether-window`, baseline Uptodown `41,64 MiB` repouso / `76,03 MiB` pico).
- [ ] Ausência de vazamentos e ciclos de retenção (`leaks` / `footprint` / encerramento repetido).
- [ ] Benchmark A/B Swift vs Rust (`Z11`) em `phys_footprint`, `T0→T8`, `frame_time p50/p95/p99` e latência de interação (preservando `AET-152` C11).
- [ ] Regressão de compatibilidade nos apps `Perfect` antes de qualquer decisão posterior de remoção do apresentador Swift.
