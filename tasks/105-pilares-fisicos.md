# AET-105 — Materializar interfaces e platforms

**Estado** — Planejada. Autorizada.

**Dependências** — [AET-104](104-contratos-origem-worker.md)

## Entrega do lote 2

2a. `src/cli` → `src/interfaces/cli`, `main.rs` → `interfaces::cli`. 2b. `src/platform` → `src/platforms`, ajustar `lib.rs`, imports internos, consumidores de caminho e taxonomia no passo que os move. Dependem do inventário de 1.

## Critérios de conclusão e validação

A, B, compilar driver e variantes, verificar AET-094 e os dois consumidores físicos conforme a tabela seguinte. Comprovar antes/depois a igualdade de argumentos, ajuda, stdout, stderr, status e caminho `__runner`. No backend, comparar também D e a identidade dos inputs de E/F. Reverter cada rename junto com sua declaração Rust, scripts e links.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Um commit para CLI e outro para backend. Reverter o movimento com a declaração Rust, documentação e consumidores físicos correspondentes.
