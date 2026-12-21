# AET-166 — Executar uma série de benchmark pela CLI

**Em andamento** · Interfaces administrativas · Relacionada às [AET-043](043-bench-sessao.md) e [AET-146](146-escala.md)

## Necessidade

Cada série tem roteiro próprio em `tools` ou `tests`, com preparo e ambiente diferentes. O Studio lista, compara e exporta resultados, mas não sabe repetir uma série com as mesmas condições.

## Critérios de aceite

- Plano em JSON com identificador, roteiro, amostras, pré-condições e escopo de cada série.
- Execução por identificador com progresso no diário do executor, cancelamento seguro e resultado no formato já lido.
- Recusa quando as condições diferem da base de comparação.

## Recorte de 20/12/2026

`aether run <app> --bench` mede a abertura e imprime o resultado, mas não o guarda. As interfaces passam a pedir a série pela CLI, com regime e repetições, e guardam a saída original em `target/dashboard/bench`. Um texto copiado do terminal pode ser importado. As séries dos laboratórios continuam sem plano comum.

- [x] S1. Pedido de `--bench` com confirmação, regime e repetições, sem execução automática.
- [x] S2. Saída original preservada com aplicativo, regime e condições.
- [x] S3. Importação de um log existente, sem alterar o original.
- [ ] S4. Plano comum para as séries dos laboratórios.

S1 a S3 têm teste sem tela com um `aether` falso, que registra os pedidos e confirma que nada roda antes da confirmação. Nenhuma medição real foi iniciada pelas interfaces até 21/12/2026. As capturas de Benchmarks com amostras usam dados sintéticos fora do checkout.
