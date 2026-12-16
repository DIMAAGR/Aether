# AET-142 — Reduzir latência de entrada e geometria

**Planejada** · Pós-M06 · Autoridade Rust e AppKit · depende de AET-137.

## Implementação

Medir teclado, composição, scroll, foco, arraste e resize contínuo. Atribuir travessias AppKit, Rust, Binder, Java e ART. Consolidar somente geometria superada antes do envio. Evitar consultas por evento sem conservar autorização revogada.

## Matriz e aceite

Usar Input e Layout lado a lado. Alternar foco, minimizar, mover entre escalas 1× e 2× e voltar de quadrado e paisagem ao tamanho inicial. Exigir zero evento para janela incorreta, zero perda de texto ou scroll, transformação reversível e menor p95 até atualização.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.
