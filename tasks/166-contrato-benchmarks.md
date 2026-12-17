# AET-166 — Executar uma série de benchmark pela CLI

**Planejada** · Interfaces administrativas · Relacionada às [AET-043](043-bench-sessao.md) e [AET-146](146-escala.md)

## Necessidade

Cada série tem roteiro próprio em `tools` ou `tests`, com preparo e ambiente diferentes. O Studio lista, compara e exporta resultados, mas não sabe repetir uma série com as mesmas condições.

## Critérios de aceite

- Plano em JSON com identificador, roteiro, amostras, pré-condições e escopo de cada série.
- Execução por identificador com progresso no diário do executor, cancelamento seguro e resultado no formato já lido.
- Recusa quando as condições diferem da base de comparação.
