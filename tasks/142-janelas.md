# AET-142 — Reduzir latência de entrada e geometria

**Em andamento** · Pós-M06 · Autoridade Rust e AppKit · depende de AET-137.

## Implementação

Medir teclado, composição, scroll, foco, arraste e resize contínuo. Atribuir travessias AppKit, Rust, Binder, Java e ART. Consolidar somente geometria superada antes do envio. Evitar consultas por evento sem conservar autorização revogada.

## Matriz e aceite

Usar Input e Layout lado a lado. Alternar foco, minimizar, mover entre escalas 1× e 2× e voltar de quadrado e paisagem ao tamanho inicial. Exigir zero evento para janela incorreta, zero perda de texto ou scroll, transformação reversível e menor p95 até atualização.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Arraste e retorno em 16/12/2026

A apresentação usava ajuste proporcional mesmo com um quadro antigo e um novo formato. Isso deixa margens até a resposta do produtor. Durante o pedido, Core Animation cobre o retângulo novo com o último drawable, centralizado e recortado temporariamente. O conteúdo das bordas pode sair de vista nesse intervalo. Não esticar, copiar pixels, liberar o produtor antes da confirmação ou encaminhar cliques em coordenadas antigas. Retomar ajuste e entrada juntos quando a geometria corrente for confirmada. Uma janela que retorna ao mesmo tamanho sem pedido pendente não precisa de outro quadro.

- [Controle rápido](evidencias/142/resize-edb40911ae.jsonl) com `./target/release/aether test m06 --only v6-resize`. Compila apenas o apresentador de teste e usa uma camada sintética opaca, fora da tela. Conferir cantos, centro, margens deliberadas no controle negativo, limites de Canvas e coordenadas em 12 transições a 1× e 2×. O caso levou 0,300 s depois de compilar em 2,838 s.
- Integrar com `./target/release/aether test m06 --only v6-layout`. Exigir cobertura durante a troca, resize antes de terminar o arraste, recibos quadrado, paisagem e retrato, CANCEL real, scroll até a linha 24, OCR, encerramento e revogação. O teste não captura a área de trabalho. O marcador da camada prova o estado solicitado e o drawable prova o quadro Android. A composição física durante o arraste requer observação separada.

Na [primeira execução integrada](evidencias/142/layout-402ad1a3ad.jsonl) a interação manual após o scroll mudou a geometria final até 1200 × 680 e o oráculo recusou a captura. As oito alturas observadas entraram no controle rápido, seguidas do retorno ao retrato. [30 transições](evidencias/142/resize-410e74b83e.jsonl) em 0,354 s mais 1,566 s de compilação. [Repetição seletiva do Layout](evidencias/142/layout-3e8a20fb4b.jsonl) com conteúdo validado, [19 atualizações durante o gesto e 66 confirmações](evidencias/142/summary-3e8a20fb4b.json). O Mac usava 1×. A prova 2× foi sintética. Permanecem pendentes as demais classes de entrada e medições de cauda.
