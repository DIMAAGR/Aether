# AET-107 — Separar responsabilidades do loader e do runner

**Estado** — Planejada. Execução autorizada após os subpassos anteriores.

**Dependências** — [AET-104](104-contratos-origem-worker.md)

## Entrega do lote 4

4a. `loader.rs` → fachada do dono + `segments` e `binding`. 4b. `runner.rs` → fachada de execução + `input` e `report`. Podem seguir independentemente após 1.

## Critérios de conclusão e validação

A–D. Testar importação, RELA, RELRO, init/fini e liberação nas mesmas ordens. Conferir relatório parcial antes de falha do convidado, tamanho máximo de entrada/provedor e limite de 16 relocações listadas. Reverter o submódulo com suas chamadas. Medir preparo e chamada quando o release do caminho mudar.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Um commit por extração de segmentos, binding, entrada e relatório.
