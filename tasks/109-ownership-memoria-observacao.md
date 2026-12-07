# AET-109 — Organizar posse, autorização e observação da memória

**Estado** — Planejada. Execução aguarda autorização própria.

**Dependências** — [AET-104](104-contratos-origem-worker.md)

## Entrega do lote 6

6a. `linux/memory` agrupa backing, imagem e pins em commits distintos, com `AddressSpace` único. 6b. Destacar syscalls mantendo validação e o lock existentes. 6c. Mover o produtor da descrição de faixas para `memory/observation`, com `procfs` consumidor. Após 1 e, para 6c, a definição de backing de 6a.

## Critérios de conclusão e validação

A, B, C, E e F no caminho RX. Comparar errno, falha fechada, divisão de mapas, pins de pilha/TLS, selamento, offsets, pico de RSS e bytes de `maps`, `stat`, `status` e `smaps_rollup`. Medir custo e alocações da observação para evitar um novo vetor por página. Reverter o último grupo, mantendo um único dono para dados e guarda.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Reverter cada grupo do mapa ou a observação junto de seu consumidor ProcFS.
