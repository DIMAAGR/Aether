# AET-110 — Organizar handlers e recursos Linux

**Estado** — Autorizada na sequência AET-109 a AET-114, após aceite de AET-108 em `de3b2a4`.

**Dependências** — [AET-104](104-contratos-origem-worker.md), [AET-109](109-ownership-memoria-observacao.md)

## Entrega do lote 7

Após 1, separar por commits `dispatch/file_syscalls/clock`, `descriptors/exports` e `runtime/identity`. `threads/futex` separa fila, wake e requeue, `threads/clone` mantém entrada/saída da thread e destinos C. Coordenar a pinagem com 6a.

## Critérios de conclusão e validação

A–E conforme handler. Comparar flags, fd fechado/reutilizado, estado/cursor ProcFS, TID, clear/wake, filas, códigos de relógio e ordem dos locks. Para chamada SVC, D mede transição além da rotina chamada. Reverter o grupo afetado em seu commit. O padrão de trace continua o anterior.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Reverter por grupo de handlers, catálogo, identidade, futex ou clone.
