# AET-142 — Reduzir latência de entrada e geometria

**Em andamento** · Pós-M06 · Autoridade Rust e AppKit · depende de AET-137.

## Implementação

Medir teclado, composição, scroll, foco, arraste e resize contínuo. Atribuir travessias AppKit, Rust, Binder, Java e ART. Consolidar somente geometria superada antes do envio. Evitar consultas por evento sem conservar autorização revogada.

## Matriz e aceite

Usar Input e Layout lado a lado. Alternar foco, minimizar, mover entre escalas 1× e 2× e voltar de quadrado e paisagem ao tamanho inicial. Exigir zero evento para janela incorreta, zero perda de texto ou scroll, transformação reversível e menor p95 até atualização.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Subtarefas

Checklist derivado em 19/12/2026 dos critérios desta tarefa e dos resultados já registrados abaixo. Marcado só o que tem evidência no próprio arquivo. O texto original foi preservado. 2/6 concluídas.

- [x] S1. Arraste e retorno ao tamanho (16/12).
- [x] S2. Publicação da cena e entrada concorrente, foco da automação e reanálise sem janela (M06 44/44).
- [ ] S3. Medir teclado, composição, scroll, foco, arraste e resize contínuo com travessias AppKit, Rust, Binder, Java e ART.
- [ ] S4. Consolidar só a geometria superada antes do envio.
- [ ] S5. Matriz Input e Layout lado a lado: foco, minimizar, escalas 1× e 2×, quadrado e paisagem.
- [ ] S6. Aceite: zero evento para janela incorreta, zero perda de texto ou scroll, menor p95 até atualização.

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
