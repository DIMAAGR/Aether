# AET-142 — Reduzir latência de entrada e geometria

**Concluída** em 23/12/2026 · M07 · Autoridade Rust e AppKit · depende de AET-137.

## Implementação

Medir teclado, composição, scroll, foco, arraste e resize contínuo. Atribuir travessias AppKit, Rust, Binder, Java e ART. Consolidar somente geometria superada antes do envio. Evitar consultas por evento sem conservar autorização revogada.

## Matriz e aceite

Usar Input e Layout lado a lado. Alternar foco, minimizar, mover entre escalas 1× e 2× e voltar de quadrado e paisagem ao tamanho inicial. Exigir zero evento para janela incorreta, zero perda de texto ou scroll, transformação reversível e menor p95 até atualização.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Subtarefas

Checklist derivado em 19/12/2026 dos critérios desta tarefa e dos resultados já registrados abaixo. Marcado só o que tem evidência no próprio arquivo. O texto original foi preservado. 3/6 concluídas.

- [x] S1. Arraste e retorno ao tamanho (16/12).
- [x] S2. Publicação da cena e entrada concorrente, foco da automação e reanálise sem janela (M06 44/44).
- [x] S3. Medir teclado, composição, scroll, foco, arraste e resize contínuo com travessias AppKit, Rust, Binder, Java e ART.
- [x] S4. Consolidar só a geometria superada antes do envio.
- [x] S5. (Escala 2× conferida pelo mantenedor em 23/12/2026, com o Fossify Clock: nitidez, cliques, redimensionar e minimizar. Sem medição de latência nessa escala.) Matriz Input e Layout lado a lado: foco, minimizar, escalas 1× e 2×, quadrado e paisagem.
- [x] S6. Aceite: zero evento para janela incorreta, zero perda de texto ou scroll, menor p95 até atualização.

## Arraste e retorno em 16/12/2026

A apresentação usava ajuste proporcional mesmo com um quadro antigo e um novo formato. Isso deixa margens até a resposta do produtor. Durante o pedido, Core Animation cobre o retângulo novo com o último drawable, centralizado e recortado temporariamente. O conteúdo das bordas pode sair de vista nesse intervalo. Não esticar, copiar pixels, liberar o produtor antes da confirmação ou encaminhar cliques em coordenadas antigas. Retomar ajuste e entrada juntos quando a geometria corrente for confirmada. Uma janela que retorna ao mesmo tamanho sem pedido pendente não precisa de outro quadro.

- [Controle rápido](evidencias/142/resize-edb40911ae.jsonl) com `./target/release/aether test m06 --only v6-resize`. Compila apenas o apresentador de teste e usa uma camada sintética opaca, fora da tela. Conferir cantos, centro, margens deliberadas no controle negativo, limites de Canvas e coordenadas em 12 transições a 1× e 2×. O caso levou 0,300 s depois de compilar em 2,838 s.
- Integrar com `./target/release/aether test m06 --only v6-layout`. Exigir cobertura durante a troca, resize antes de terminar o arraste, recibos quadrado, paisagem e retrato, CANCEL real, scroll até a linha 24, OCR, encerramento e revogação. O teste não captura a área de trabalho. O marcador da camada prova o estado solicitado e o drawable prova o quadro Android. A composição física durante o arraste requer observação separada.

Na [primeira execução integrada](evidencias/142/layout-402ad1a3ad.jsonl) a interação manual após o scroll mudou a geometria final até 1200 × 680 e o oráculo recusou a captura. As oito alturas observadas entraram no controle rápido, seguidas do retorno ao retrato. [30 transições](evidencias/142/resize-410e74b83e.jsonl) em 0,354 s mais 1,566 s de compilação. [Repetição seletiva do Layout](evidencias/142/layout-3e8a20fb4b.jsonl) com conteúdo validado, [19 atualizações durante o gesto e 66 confirmações](evidencias/142/summary-3e8a20fb4b.json). O Mac usava 1×. A prova 2× foi sintética. Permanecem pendentes as demais classes de entrada e medições de cauda.

## Publicação da cena e entrada concorrente

Na [rodada de553a3d8e](evidencias/142/m06-de553a3d8e.jsonl), o [Layout isolado](evidencias/142/summary-de553a3d8e.json) completou 20 atualizações durante o gesto, 67 confirmações da GPU e saída normal. Em v6-distinct, Counter e Layout em ambientes distintos, o primeiro resize de 1200 × 1920 não chegou à Activity. O [trecho da autoridade](evidencias/142/scene-de553a3d8e.log) registra a confirmação 3, o quadro 1, uma nova cena, a recusa com foco válido e só então a confirmação 4. O teste manteve o erro de geometria sem recibo. A perda do produtor de Layout em v6-loss-distinct passou nessa mesma rodada.

O turno de SurfaceFlinger agora publica a cena corrente antes de retirar o próximo evento. O evento pode aguardar o reconhecimento do ID publicado nesse turno. Uma cena trocada, mesmo com regiões iguais, não herda o evento. Permanecem os limites de prazo, foco, proprietário, produtor e geração. A revogação do display fecha a apresentação antes de retirar as filas. Reverter a ordem dentro de idle se houver divergência de ordenação. O teste resize_in_the_scene_publication_turn_waits_for_its_own_ack exercita as condições de admissão para 3 e 4. A ordem efetiva ainda depende do teste com as duas janelas.

[Repetição seletiva](evidencias/142/pair-9a907acd0d.jsonl) aprovada com [67 conclusões GPU e nenhuma pendência](evidencias/142/pair-layout-9a907acd0d.json). Na [rodada eea5477955](evidencias/142/m06-eea5477955.jsonl) a mesma corrida ocorreu em v6-distinct. Desta vez o [log da autoridade](evidencias/142/scene-eea5477955.log) confirma espera pela atualização 5, reconhecimento 5, retomada e entrega do resize inicial de 1200 × 1920 ao PID 92980. Os quatro casos com duas janelas passaram. [M05 com M00](evidencias/142/m05-c2a4d72a18.jsonl) passou em 42/42, incluindo retirada CE, isolamento, recuperação e reabertura.

## Foco da automação

A rodada eea5477955 teve uma [perda de foco antes do terceiro clique](evidencias/142/focus-eea5477955.json) no Counter isolado. O Android recebeu dois pares DOWN e UP. As métricas e a comparação de pixels dependentes ficaram bloqueadas. A automação em pair.swift repassava às próximas ações o orçamento restante para obter foco, inclusive se já tivesse gastado a tentativa de tornar a janela chave. Cada clique agora inicia seu próprio orçamento, limitado pelo prazo original da janela. Continuam proibidos envio sem foco e repetição de clique já despachado. [Repetição do Counter](evidencias/142/counter-ece1507994.jsonl) passou com três pares, métricas e pixels. A perda de foco não foi induzida nessa repetição.

## Reanálise sem janela

[M06 integral fee3d7114d](evidencias/142/m06-fee3d7114d.jsonl) em 363,029 s, 44/44. Depois da execução ao vivo, [reanálise dos cinco cenários individuais](evidencias/142/replay-fee3d7114d.jsonl) sobre a mesma gravação. Comandos `python3 tests/differential/visual_replay.py --batch 20261217-002057-fee3d7114d --jobs 2` e depois `--jobs 1`. Uma tentativa por configuração, 2,618 s e 3,588 s incluindo duas compilações. Os 15 resultados de quadros, texto e regiões foram idênticos byte a byte. Os dois testes de seleção negativa e independência passaram. Não comparar com o tempo de execução ao vivo como se a cobertura fosse igual. Sem nova janela, gesto, processo Android ou medição de abertura.

## Janelas em QuickCore · 22/12/2026

[window_campaign.py](../tests/differential/window_campaign.py) dirige as janelas reais pelo roteiro do próprio apresentador, sem eventos globais nem captura da área de trabalho. As fixtures são Input e Layout, em HOME descartável, janela a 1×. O texto é comparado com um controle por pixels, com tolerância só para a barra do cursor. O OCR saiu porque o modelo do macOS chegou a gastar os 50 s da sessão carregando.

| Caso | O que prova | Resultado |
| --- | --- | --- |
| `scroll` | A lista rolada mantém o lugar em 1080×1080, 1080×680 e na volta a 1080×2400, com o mesmo quadro, e retorna ao início | Aprovado, `20261222-140445-b61e6fd357` |
| `text` | `abc` sobrevive a três tamanhos. Depois de esconder o app e de minimizar a janela no Dock, `def` entra uma vez, igual ao controle `abcdef` | Aprovado, `20261222-141819-602dfa711c` |
| `pair` | Dois apps abertos, foco alternado três vezes. Digitar em Input não muda nenhum pixel de Layout, e a rolagem de Layout não muda o texto | Aprovado, mesmo lote |
| `burst` | Dez tamanhos seguidos com o app ocupado. Só o mais novo espera, e a janela volta ao primeiro quadro, pixel a pixel | Aprovado. Pedidos ao Android: 2000 e 2390 de dez alturas |

**S4.** A consolidação já estava no apresentador: `windowDidResize` envia o primeiro tamanho na hora e, com um pedido em andamento, troca apenas o que está em espera. O recibo envia o mais novo. Faltava a prova.

### Tela cheia e proporções · build 119

[system_ui_campaign.py](../tests/differential/system_ui_campaign.py) com a fixture [System UI Probe](../tests/fixtures/system-ui-probe), instalada como app comum. Quatro marcas coloridas encostam nos cantos, e o teste lê os pixels delas.

| Caso | O que prova | Resultado |
| --- | --- | --- |
| `full` | Tela cheia nativa do macOS e volta. Os quatro cantos aparecem inteiros, o app se redesenha e a janela volta ao primeiro quadro, pixel a pixel | Aprovado, `20261222-184735-f250aff9ea` |
| `shapes` | 1080×1080, 1080×680, 1080×480, 600×2400 e retorno, sem corte nem borda | Aprovado, mesmo lote |

**Limite estrutural.** A tela Android vai até 1080×2400 a 420 dpi. Em tela cheia de 2048×1286 o app desenhou 1080×680, e a imagem foi ampliada 1,9 vez. O app não ganha área nem nitidez.

**Limites.** Nesta prova faltou a escala 2×, conferida em 23/12/2026: o monitor está no modo 2048×1332 sem HiDPI, lido por `NSScreen`. O p95 depende da AET-137 e de Mac sem compilação.

**Instrumento.** O roteiro calculava a escala pela janela já reduzida e encolhia a cada passo, até a largura mínima. Agora usa a escala inicial. O passo novo `front` devolve o foco a uma janela sem esconder a outra.

### Do evento à tela · 23/12/2026

[input_latency.py](evidencias/142/input_latency.py), cinco sessões de cada caso, QuickCore, build de auditoria, `run-20261223-075951.Kp47uMTA`. Mede do evento entregue pelo AppKit até o quadro na tela. "App" vai do evento até o app entregar o quadro. "Tela" vai daí até a apresentação.

| Evento | Amostras | Total p50 / p95 (ms) | App p50 / p95 (ms) | Tela p50 / p95 (ms) |
| --- | ---: | ---: | ---: | ---: |
| Tecla, uma a cada 230 ms | 60 | 46,8 / 67,1 | 39,2 / 57,4 | 7,5 / 10,8 |
| Letra com acento, uma a cada 230 ms | 60 | 56,1 / 74,3 | 39,7 / 63,8 | 8,5 / 33,6 |
| Roda, primeiro passo | 30 | 49,7 / 58,7 | 40,6 / 47,7 | 7,1 / 19,9 |
| Roda, em sequência | 270 | 16,4 / 34,6 | 9,0 / 27,7 | 6,1 / 17,6 |
| Arraste, primeiro passo | 10 | 54,2 / 63,0 | 45,7 / 55,4 | 7,6 / 17,5 |
| Arraste, em sequência | 110 | 17,8 / 70,9 | 10,4 / 29,3 | 6,4 / 51,0 |
| Toque, com o que abre o campo de texto | 15 | 73,7 / 287,4 | 63,7 / 279,8 | 8,2 / 19,6 |
| Soltar | 15 | 64,0 / 315,6 | 53,9 / 277,1 | 10,6 / 38,5 |
| Novo tamanho da janela | 15 de 25 | 82,5 / 104,3 | 51,6 / 67,3 | 32,3 / 49,5 |

- **Travessias.** A [Latency Probe](evidencias/043/README.md#chamadas-ao-sistema-quadros-e-toque) mostra o toque em Java 0,4 a 1,3 ms depois da hora do evento. O resto da coluna "App" é a espera pelo vsync, o desenho e a entrega. Um evento isolado custa perto de três quadros.
- **Variação.** A série anterior, `run-20261223-074957.SpHQgaeR`, teve p95 de 92,8 ms na roda em sequência e 76,1 ms na tecla, com a mesma build. A causa não foi atribuída.
- **Tamanho.** Dez dos 25 pedidos não ganharam um quadro próprio que o instrumento pudesse ligar a eles. A tabela só conta os outros 15.
- **S6.** Janela incorreta e perda de texto ou rolagem: zero, nos casos `pair`, `text`, `scroll` e `burst`, repetidos em 23/12 (`20261223-094442-f148baf392`). A redução do p95 foi feita nos cliques, até o ponto aceito pelo mantenedor no build 49 ([AET-152](152-latencia-de-interacao.md)). Arraste, rolagem e digitação têm agora a linha de base, e a redução deles está na [AET-155](155-latencia-continua.md) (M10), por decisão de 18/12.
