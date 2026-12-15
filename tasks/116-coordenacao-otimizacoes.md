# AET-116 — Coordenar otimizações medidas nas trilhas existentes

**Prioridade vigente · [ADR 068](../docs/decisions/decisoes.md#adr-068--consolidação-operacional-antes-do-m06).** Antecipar o trabalho que já pode ser validado no Core e M00–M05. A [AET-130](130-consolidacao-qgk.md) registra a ordem e as evidências. A exigência de marcos posteriores só se aplica às capacidades ainda inexistentes.


**Estado** — Retomada para Core e M00–M05.

**Dependências** — [AET-043](043-bench-sessao.md) e, conforme a hipótese, [AET-071](071-reuso-analise-apk.md) ou [trilha AET-095 a AET-102](README.md#desempenho-do-runner-e-do-art).

## Sequência de trabalho

Antes do M06 só se preservam as evidências da execução e as regressões. Após o M06 e antes do M07, cruzar o caminho crítico da AET-043 com a AET-125. Manter AET-095 concluída. Retomar pendências de AET-096 e AET-097 e selecionar AET-071 ou AET-098 a AET-102 somente com custo atribuído ao runner, ART ou análise do APK. A coordenação não bloqueia o M05.

## Entrega do lote 13

Cada hipótese entra na tarefa existente abaixo. Usar o release do lote estrutural como candidato apenas se a mudança realmente atingiu o custo medido.

## Critérios de conclusão e validação

Executar o conjunto A e os conjuntos da operação. Registrar controle, dispersão, trabalho equivalente, RSS/footprint e critério de parada. Reverter a alteração de desempenho independentemente da organização de arquivos.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Reverter a otimização na tarefa que a implementou, preservando a organização.
